# Sourced by the scenario scripts. The simulator is the one booted (livetree simulator holds one), unless
# SCENARIO_UDID names another; the app is the bundle tools/bundle-ios.sh made from notebook-ios-scenarios with the
# scenarios' identifier. With SCENARIO_STDERR set, each launch writes the program's standard error to <SCENARIO_STDERR>-<mode>.txt, which must lie
# under ~/Library/Caches.
scenarios_folder="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
export SCENARIO_BUNDLE=com.maoniva.notebook.scenarios
export SCENARIO_RESULTS="${SCENARIO_RESULTS:-/var/tmp/notebook-rust/ios-scenarios}"
tools_folder="$(dirname "$scenarios_folder")"
. "$tools_folder/protected-data-folders.sh"
refuse_protected_data_folder "$SCENARIO_RESULTS"
export SCENARIO_NOTE="${SCENARIO_NOTE:-$scenarios_folder/note.txt}"
SCENARIO_UDID="${SCENARIO_UDID:-${LIVETREE_SIMULATOR_UDID:-}}"
if [ -z "$SCENARIO_UDID" ]; then
  SCENARIO_UDID="$(xcrun simctl list devices booted -j | python3 -I -c 'import json, sys; print(next(d["udid"] for ds in json.load(sys.stdin)["devices"].values() for d in ds if d["state"] == "Booted"))')"
fi
export SCENARIO_UDID
