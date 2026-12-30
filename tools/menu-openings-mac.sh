#!/bin/sh
# Measures on the Mac how fast the platform's menus are beside the kit's. The release build of the script driver runs
# the program on a fresh copy of the large generated library, opens the note list filter's menu with a click and
# dismisses it with Escape eleven times (`notebook-script-driver trace menu-openings`), with the platform's menus and
# with the kit's in turn, in the same window on the same host. For each of the two it prints, over every launch, the
# time from the click to the menu's first sight and from Escape until it had gone, with the refreshes of the display
# missed meanwhile, and before and after the runs the Mac's load and what builds, tests or keeps a
# simulator booted there.
#
# A menu of the platform's is seen when the window server lists its window, which a thread asks for about every
# millisecond, and a menu of the kit's when Core Animation has committed the first frame that draws it. A click that
# opens no menu of the platform's is still followed by Escape, which the app then takes.
#
# A menu of the platform's takes the keyboard of the whole Mac while it is open, so the run starts only once nobody
# has used the Mac for 10 minutes, and gives up when that has not come within 30. Each launch with the platform's menus
# waits for it again, up to 15 minutes with the display held. When one of these waits runs out, the platform's launches
# left are left out, the kit's still run, what was measured is printed and the exit status is 1. Once a launch has
# begun, nothing stops it when the owner comes back.
#
# The windows open on the display marked for agents, leased alone, as tools/mac-agent-display.sh does. The traces stay
# in /var/tmp/notebook-rust/menu-openings. Run it at the top level, not inside another livetree task.
#
# Usage: tools/menu-openings-mac.sh [launches-of-each]
set -eu

repository_root=$(cd "$(dirname "$0")/.." && pwd)
output_root=/var/tmp/notebook-rust/menu-openings
tools_folder=$repository_root/tools
. "$tools_folder/protected-data-folders.sh"
refuse_protected_data_folder "$output_root"
launches=${1:-5}
case "$launches" in
'' | *[!0-9]* | 0*)
    echo "usage: tools/menu-openings-mac.sh [launches-of-each], a number from 1" >&2
    exit 2
    ;;
esac

cd "$repository_root"
. tools/mac-agent-display.sh
if [ -z "${NOTEBOOK_AGENT_DISPLAY_ASKED:-}" ]; then
    livetree task --medium -- cargo build --locked --release -j 2 -p notebook-script-driver \
        --bin notebook-script-driver -p notebook-test-support --bin generate-library
    wait_until_the_mac_is_unused
fi
on_agent_display --exclusive "$0" "$@"

large_library=$(target/release/generate-library large --if-missing | tail -n 1)
rm -rf "$output_root"
mkdir -p "$output_root"
remove_libraries() {
    rm -f "$output_root"/*.sqlite "$output_root"/*.sqlite-wal "$output_root"/*.sqlite-shm
}
trap remove_libraries EXIT

print_other_work() {
    uptime
    pgrep -fl 'cargo|nextest|rustc|xcodebuild|launchd_sim|simctl|idb' | cut -c 1-150 || true
}
print_other_work
platform_menus_may_open=yes
launch=1
while [ "$launch" -le "$launches" ]; do
    for menus in platform kit; do
        if [ "$menus" = platform ]; then
            [ "$platform_menus_may_open" = yes ] || continue
            wait_until_the_mac_is_unused 15 || {
                platform_menus_may_open=no
                continue
            }
        fi
        library=$output_root/$menus-$launch.sqlite
        cp "$large_library" "$library"
        sleep 1.5
        NOTEBOOK_TRACED_MENUS=$menus run_on_agent_display target/release/notebook-script-driver trace menu-openings \
            app "$library" "$output_root/$menus-$launch.txt" >/dev/null
        remove_libraries
    done
    launch=$((launch + 1))
done
print_other_work
for menus in platform kit; do
    echo "== the $menus's menus"
    [ -e "$output_root/$menus-1.txt" ] || {
        echo "not tried"
        continue
    }
    target/release/notebook-script-driver menus "$output_root/$menus"-*.txt
done
[ "$platform_menus_may_open" = yes ]
