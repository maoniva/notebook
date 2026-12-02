# The guard of the protected data folders, which hold the owner's real notes (docs/architecture.md, rule 19). Every
# tool that takes or derives a data folder, a library file, a key store folder or a config path sources it, after
# setting tools_folder to the folder that holds it and protected-data-folders.txt, the one list of those folders,
# which it reads here; a copy elsewhere, as on the Mac, takes both files.
#
# `refuse_protected_data_folder <path>` exits with failure, naming the folder, when the path lies in a protected data
# folder by its text or once its symbolic links are followed as far as they exist, and refuses a path with `..` in
# it, since after a folder not yet made a `..` can hide a link into one.
# `use_scratch_data_home <folder>` refuses a folder that is not under /var/tmp or lies in a protected data folder,
# makes it, checks the folder made the same way again, and exports it as XDG_DATA_HOME, so that a program started
# after it on Linux finds its data folder, library keys among it, there and never in the home folder.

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
    awk -v prefixes="$(printf '%s ' $protected_data_folder_prefixes)" '
        BEGIN { prefix_count = split(tolower(prefixes), lowered_prefixes, " ") }
        {
            name_count = split($0, names, "/")
            for (name = 1; name <= name_count; name++)
                for (prefix = 1; prefix <= prefix_count; prefix++)
                    if (index(tolower(names[name]), lowered_prefixes[prefix])) print names[name]
        }'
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
    case /$1/ in
        */../*)
            echo "Refused: $1 has .. in it, which can hide where it leads; name the folder without it" >&2
            exit 1
            ;;
    esac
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

refuse_outside_var_tmp() {
    case $2 in
        /var/tmp/?* | /private/var/tmp/?*) ;;
        *) echo "Refused: $1 is not under /var/tmp, so it is no scratch data home" >&2; exit 1 ;;
    esac
}

use_scratch_data_home() {
    refuse_protected_data_folder "$1"
    refuse_outside_var_tmp "$1" "$(path_with_links_followed "$1")"
    mkdir -p "$1"
    made_data_home=$(CDPATH='' cd -P "$1" && pwd -P)
    refuse_protected_data_folder "$made_data_home"
    refuse_outside_var_tmp "$1" "$made_data_home"
    XDG_DATA_HOME=$made_data_home
    export XDG_DATA_HOME
}
