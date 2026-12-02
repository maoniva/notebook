# Sourced by the scripts that build an app's program, after they set repository_root. `use_built_in_sync_server
# --with-sync-server`, given the flag the person passed to the build, exports NOTEBOOK_BUILT_IN_SYNC_SERVER from the
# first line of config/sync-server (NOTEBOOK_SYNC_SERVER_FILE names another file, as a test's own), the owner's
# address that tools/deploy-sync-worker.sh wrote, so that the build has it built in. It refuses without that flag,
# so that nothing but a build asked for the address reads the owner's file; and it refuses a file in a protected data
# folder (tools/protected-data-folders.sh), one that is missing and one that holds no http:// or https:// address. It
# never prints the address.
# `use_no_built_in_sync_server` unsets it, so that a build not asked for the address never takes one from the
# environment by chance.

tools_folder=$repository_root/tools
. "$tools_folder/protected-data-folders.sh"

use_built_in_sync_server() {
    [ "${1:-}" = --with-sync-server ] || {
        echo "Refused: the sync server's address is read only for a build given --with-sync-server; a test names" \
            "its own address file in NOTEBOOK_SYNC_SERVER_FILE and passes the flag" >&2
        exit 1
    }
    built_in_server_file=${NOTEBOOK_SYNC_SERVER_FILE:-$repository_root/config/sync-server}
    refuse_protected_data_folder "$built_in_server_file"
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
