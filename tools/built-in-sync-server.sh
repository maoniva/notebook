# Sourced by the scripts that build an app's program, after they set repository_root. `use_built_in_sync_server`
# exports NOTEBOOK_BUILT_IN_SYNC_SERVER from the first line of config/sync-server (NOTEBOOK_SYNC_SERVER_FILE names
# another file), the address tools/deploy-sync-worker.sh wrote, so that the build has it built in; it refuses a file
# that is missing or holds no http:// or https:// address, and never prints the address.
# `use_no_built_in_sync_server` unsets it, so that a build not asked for the address never takes one from the
# environment by chance.

use_built_in_sync_server() {
    built_in_server_file=${NOTEBOOK_SYNC_SERVER_FILE:-$repository_root/config/sync-server}
    [ -f "$built_in_server_file" ] || {
        echo "No $built_in_server_file: the owner writes it with tools/deploy-sync-worker.sh" >&2
        exit 1
    }
    built_in_server_address=$(head -n 1 "$built_in_server_file")
    case "$built_in_server_address" in
        http://?* | https://?*) ;;
        *) echo "$built_in_server_file holds no http:// or https:// address" >&2; exit 1 ;;
    esac
    NOTEBOOK_BUILT_IN_SYNC_SERVER=$built_in_server_address
    export NOTEBOOK_BUILT_IN_SYNC_SERVER
    echo "Building with the sync server's address from $built_in_server_file built in"
}

use_no_built_in_sync_server() {
    unset NOTEBOOK_BUILT_IN_SYNC_SERVER
}
