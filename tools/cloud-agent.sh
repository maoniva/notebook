#!/bin/sh
# Runs commands for an agent whose session has a virtual machine of its own, such as Claude Code's cloud, in the image
# of tools/cloud-agent-image/Dockerfile, with this checkout at /notebook and the image's compiled crates as its target.
#
# Usage: tools/cloud-agent.sh pull
#        tools/cloud-agent.sh run <command> [arguments]
#
# `pull` fetches the image, for the cloud environment's setup script, and needs no checkout. `run` starts the container
# the first time and keeps it, so later commands build on earlier ones. CLOUD_AGENT_IMAGE names another image; when the
# image or the file of SSL_CERT_FILE differs from the container's, `run` makes the container and its target anew. Where
# the machine's connections go through a proxy with certificates of its own, SSL_CERT_FILE names the file that holds
# them, and curl, cargo and git in the container trust it too.
set -eu

image=${CLOUD_AGENT_IMAGE:-ghcr.io/maoniva/notebook/checks:cloud-agent}
container=notebook-cloud-agent
scratch_folder=/var/tmp/notebook-rust
docker_start_seconds=30
lock_file=/tmp/notebook-cloud-agent.lock

usage() {
    echo "usage: tools/cloud-agent.sh pull | run <command> [arguments]" >&2
    exit 2
}

start_docker() {
    docker info >/dev/null 2>&1 && return
    nohup dockerd >/tmp/dockerd.log 2>&1 9>&- &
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
    docker image inspect "$image" >/dev/null 2>&1 || docker pull --quiet "$image" >/dev/null
    made_from="$(docker image inspect -f '{{.Id}}' "$image") ${SSL_CERT_FILE:-}"
    if [ "$(docker inspect -f '{{index .Config.Labels "made-from"}}' "$container" 2>/dev/null)" = "$made_from" ]; then
        docker start "$container" >/dev/null
        return
    fi
    docker rm --force "$container" >/dev/null 2>&1 || true
    docker volume rm --force "$container-target" >/dev/null
    checkout=$(cd "$(dirname "$0")/.." && pwd)
    mkdir -p "$scratch_folder"
    set --
    [ -z "${SSL_CERT_FILE:-}" ] || set -- --volume "$SSL_CERT_FILE:$SSL_CERT_FILE:ro"
    docker run --detach --init --name "$container" --label "made-from=$made_from" --network host \
        --volume "$checkout:/notebook" --volume "$container-target:/notebook/target" \
        --volume "$scratch_folder:$scratch_folder" "$@" \
        "$image" sleep infinity >/dev/null
}

[ $# -ge 1 ] || usage
action=$1
shift
case "$action" in
pull)
    exec 9>"$lock_file"
    flock 9
    start_docker
    docker pull --quiet "$image"
    ;;
run)
    [ $# -ge 1 ] || usage
    exec 9>"$lock_file"
    flock 9
    start_docker
    start_container
    exec 9>&-
    set -- "$container" "$@"
    [ -z "${SSL_CERT_FILE:-}" ] || set -- --env SSL_CERT_FILE --env "GIT_SSL_CAINFO=$SSL_CERT_FILE" "$@"
    exec docker exec --interactive \
        --env HTTP_PROXY --env HTTPS_PROXY --env NO_PROXY --env http_proxy --env https_proxy --env no_proxy \
        "$@"
    ;;
*) usage ;;
esac
