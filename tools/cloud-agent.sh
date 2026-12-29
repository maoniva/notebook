#!/bin/sh
# Runs commands for an agent whose session has a virtual machine of its own, such as Claude Code's cloud, in the image
# of tools/cloud-agent-image/Dockerfile, with this checkout at /notebook and the image's compiled crates as its target.
#
# Usage: tools/cloud-agent.sh pull
#        tools/cloud-agent.sh run <command> [arguments]
#
# `pull` fetches the image, for the cloud environment's setup script, and needs no checkout. `run` starts the container
# the first time and keeps it, so later commands build on earlier ones. CLOUD_AGENT_IMAGE names another image.
set -eu

image=${CLOUD_AGENT_IMAGE:-ghcr.io/maoniva/notebook/checks:cloud-agent}
container=notebook-cloud-agent
scratch_folder=/var/tmp/notebook-rust
docker_start_seconds=30

usage() {
    echo "usage: tools/cloud-agent.sh pull | run <command> [arguments]" >&2
    exit 2
}

start_docker() {
    docker info >/dev/null 2>&1 && return
    nohup dockerd >/tmp/dockerd.log 2>&1 &
    waited=0
    until docker info >/dev/null 2>&1; do
        if [ "$waited" -ge "$docker_start_seconds" ]; then
            echo "cloud-agent: docker did not start; its log is /tmp/dockerd.log" >&2
            exit 1
        fi
        sleep 1
        waited=$((waited + 1))
    done
}

start_container() {
    [ "$(docker inspect -f '{{.State.Running}}' "$container" 2>/dev/null)" = true ] && return
    if docker inspect "$container" >/dev/null 2>&1; then
        docker start "$container" >/dev/null
        return
    fi
    checkout=$(cd "$(dirname "$0")/.." && pwd)
    mkdir -p "$scratch_folder"
    docker run --detach --init --name "$container" --network host \
        --volume "$checkout:/notebook" --volume "$container-target:/notebook/target" \
        --volume "$scratch_folder:$scratch_folder" \
        --env HTTP_PROXY --env HTTPS_PROXY --env NO_PROXY --env http_proxy --env https_proxy --env no_proxy \
        "$image" sleep infinity >/dev/null
}

[ $# -ge 1 ] || usage
action=$1
shift
case "$action" in
pull)
    start_docker
    docker pull --quiet "$image"
    ;;
run)
    [ $# -ge 1 ] || usage
    start_docker
    start_container
    exec docker exec "$container" "$@"
    ;;
*) usage ;;
esac
