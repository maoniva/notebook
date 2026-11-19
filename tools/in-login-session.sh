#!/bin/sh
# Runs a command on the Mac inside the logged-in owner's session, as a launchd job in the gui domain, and waits for
# it. Signing with the owner's Apple Development certificate needs the login keychain, which a shell over ssh cannot
# use (codesign fails with errSecInternalComponent), even inside a livetree task. The command runs from the current
# folder, with the current PATH; its output is printed and its exit status returned.
#
# Usage: tools/in-login-session.sh <command> [argument ...]
set -eu

if [ $# -eq 0 ]; then
    echo "usage: $0 <command> [argument ...]" >&2
    exit 2
fi

label="notebook-rust.in-login-session.$$"
domain="gui/$(id -u)"
scratch=$(mktemp -d)
trap 'launchctl bootout "$domain/$label" 2>/dev/null || true; rm -rf "$scratch"' EXIT

: > "$scratch/command"
for argument in "$@"; do
    printf "'%s' " "$(printf '%s' "$argument" | sed "s/'/'\\\\''/g")" >> "$scratch/command"
done
cat > "$scratch/job.sh" <<JOB
cd '$(pwd | sed "s/'/'\\\\''/g")'
export PATH='$(printf '%s' "$PATH" | sed "s/'/'\\\\''/g")'
$(cat "$scratch/command")
echo \$? > '$scratch/status'
JOB
cat > "$scratch/job.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>$label</string>
    <key>ProgramArguments</key>
    <array>
        <string>/bin/sh</string>
        <string>$scratch/job.sh</string>
    </array>
    <key>RunAtLoad</key>
    <true/>
    <key>StandardOutPath</key>
    <string>$scratch/output</string>
    <key>StandardErrorPath</key>
    <string>$scratch/output</string>
</dict>
</plist>
PLIST
: > "$scratch/output"
launchctl bootstrap "$domain" "$scratch/job.plist"
tail -f "$scratch/output" &
tail_pid=$!
until [ -s "$scratch/status" ]; do
    sleep 1
done
sleep 1
kill "$tail_pid" 2>/dev/null || true
exit "$(cat "$scratch/status")"
