# The guard of the protected data folders, which hold the owner's real notes (docs/architecture.md, rule 19). Every
# tool that takes or derives a data folder, a library file, a key store folder or a config path sources it, after
# setting tools_folder to the folder that holds it and protected-data-folders.txt, the one list of those folders,
# which it reads here; a copy elsewhere, as on the Mac, takes both files.
#
# `refuse_protected_data_folder <path>` exits with failure, naming the folder, when the path lies in a protected data
# folder by its text or once its symbolic links are followed as far as they exist.
# `use_scratch_data_home <folder>` refuses a folder that is not under /var/tmp or lies in a protected data folder,
# makes it, and exports it as XDG_DATA_HOME, so that a program started after it on Linux finds its data folder,
# library keys among it, there and never in the home folder.

: "${tools_folder:?set tools_folder to the folder that holds protected-data-folders.sh before sourcing it}"
protected_data_folders_list=$tools_folder/protected-data-folders.txt
[ -r "$protected_data_folders_list" ] || {
    echo "Refused: $protected_data_folders_list cannot be read, so no path can be checked" >&2
    exit 1
}
protected_data_folder_prefixes=$(sed 's/#.*//' "$protected_data_folders_list" | awk 'NF { print $1 }')
[ -n "$protected_data_folder_prefixes" ] || {
    echo "Refused: $protected_data_folders_list names no protected data folder" >&2
    exit 1
}

protected_data_folders_named() {
    tr '/' '\n' | while IFS= read -r protected_name; do
        for protected_prefix in $protected_data_folder_prefixes; do
            case $protected_name in
                "$protected_prefix"*) printf '%s\n' "$protected_name" ;;
            esac
        done
    done
}

path_with_links_followed() {
    followed_path=$1
    case $followed_path in
        /*) ;;
        *) followed_path=$(pwd -P)/$followed_path ;;
    esac
    followed_links=0
    while [ "$followed_links" -lt 40 ]; do
        followed_existing=$followed_path
        followed_rest=
        while [ "$followed_existing" != / ] && [ ! -e "$followed_existing" ] && [ ! -L "$followed_existing" ]; do
            followed_rest=/${followed_existing##*/}$followed_rest
            followed_existing=${followed_existing%/*}
            [ -n "$followed_existing" ] || followed_existing=/
        done
        if [ -L "$followed_existing" ]; then
            followed_target=$(readlink "$followed_existing")
            case $followed_target in
                /*) ;;
                *) followed_target=${followed_existing%/*}/$followed_target ;;
            esac
            followed_path=$followed_target$followed_rest
            followed_links=$((followed_links + 1))
            continue
        fi
        if [ -d "$followed_existing" ]; then
            followed_existing=$(CDPATH='' cd -P "$followed_existing" && pwd -P)
        else
            followed_existing=$(CDPATH='' cd -P "${followed_existing%/*}/" && pwd -P)/${followed_existing##*/}
        fi
        printf '%s%s\n' "${followed_existing%/}" "$followed_rest"
        return
    done
    printf '%s\n' "$followed_path"
}

refuse_protected_data_folder() {
    case $1 in
        /*) refused_absolute=$1 ;;
        *) refused_absolute=$(pwd)/$1 ;;
    esac
    refused_names=$({
        printf '%s\n' "$refused_absolute"
        path_with_links_followed "$1"
    } | protected_data_folders_named)
    refused_name=$(printf '%s\n' "$refused_names" | sed -n 1p)
    if [ -n "$refused_name" ]; then
        echo "Refused: $1 lies in $refused_name, a protected data folder (tools/protected-data-folders.txt)" >&2
        exit 1
    fi
}

use_scratch_data_home() {
    refuse_protected_data_folder "$1"
    case $(path_with_links_followed "$1") in
        /var/tmp/?* | /private/var/tmp/?*) ;;
        *) echo "Refused: $1 is not under /var/tmp, so it is no scratch data home" >&2; exit 1 ;;
    esac
    mkdir -p "$1"
    XDG_DATA_HOME=$(CDPATH='' cd -P "$1" && pwd -P)
    export XDG_DATA_HOME
}
