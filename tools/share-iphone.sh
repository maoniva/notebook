#!/bin/sh
# Shares an iPhone build of the current checkout by a link that only the tailnet can reach, for a phone that is not
# connected to the Mac. It runs on Linux, after tools/setup-apple-linux.sh ios, or on the Mac, from a checkout made by
# tools/sync-mac.sh, after `. tools/mac-env.sh`.
#
# It builds notebook-ios for a device (or takes the binary --binary names) and signs it with a build number of
# minutes since the Unix epoch: on Linux with tools/build-apple-linux.sh and tools/bundle-ios-linux.sh, on the Mac in
# the owner's login session with tools/bundle-ios.sh --device. It packages it, and serves the install page, the
# manifest and the package under a new random token, through one Tailscale Serve entry of its own on HTTPS port 47443
# that proxies to tools/share-iphone-server.py on 127.0.0.1:47480. It then fetches the three files through the link,
# compares each with the one it built, byte for byte, and prints the install page's link, to open in Safari on the iPhone. What it keeps, the token among it, is in
# /var/tmp/notebook-rust/share-iphone, readable only by its owner.
#
# One build is shared at a time: a run replaces the earlier build, whose link then stops working. The link expires
# after --expires (7d unless given; whole days with d or hours with h, at most 30d, never past the provisioning
# profile), when the server takes it down itself. --stop takes it down at once and --status says what is shared.
# Every Serve entry but its own is left as it was: the command compares them before and after each change, and
# fails, changing nothing more, when they differ. Funnel is never used: the command refuses to start while Funnel is
# on for its port, and takes the share down if Funnel is on for it after serving. NOTEBOOK_TAILSCALE names another
# tailscale command, for trying these checks against a stand-in.
#
# With --library, the build carries a starter library, which the app copies into its data folder and opens when it
# starts with no library there: the library file named, or with `large` the large generated library, made by this
# checkout's generate-library. Either must be a library of the version the build reads. The install page then says
# to delete the app first, since a phone with the app installed keeps its library.
#
# With `--measuring <listener host:port>` first, on Linux, it shares the measuring build in place of the app
# (tools/iphone-measuring.sh): notebook-ios built with the feature `measuring` and told that listener, as
# com.maoniva.notebook.measuring, which installs beside the app, with the large generated library unless --library
# names another. That share has a folder, a Serve port (47444 to 127.0.0.1:47481) and a unit of its own, so it
# leaves the app's shared build alone; `--measuring - --stop` and `--measuring - --status` act on it.
#
# With `--measuring-gpui <listener host:port>` first and `--binary`, on Linux, it shares the GPUI measuring app
# (tools/gpui-measuring.sh) as com.maoniva.notebook.measuring.gpui, with a folder, a Serve port (47445 to
# 127.0.0.1:47482) and a unit of its own; `--measuring-gpui - --stop` and `--measuring-gpui - --status` act on it.
#
# Usage: tools/share-iphone.sh [--measuring <listener host:port>] [--expires <n>d|<n>h]
#            [--binary <notebook-ios binary>] [--library <file>|large]
#        tools/share-iphone.sh [--measuring -] --stop
#        tools/share-iphone.sh [--measuring -] --status
set -eu

app_identifier=com.maoniva.notebook
share_folder=/var/tmp/notebook-rust/share-iphone
serve_port=47443
local_port=47480
server_unit=notebook-rust-share-iphone
machine=$(uname -s)
case "$machine" in
    Darwin) tailscale=/Applications/Tailscale.app/Contents/MacOS/Tailscale ;;
    *) tailscale=$(command -v tailscale || echo /usr/bin/tailscale) ;;
esac
tailscale=${NOTEBOOK_TAILSCALE:-$tailscale}
repository_root=$(cd "$(dirname "$0")/.." && pwd)
usage="usage: $0 [--measuring <listener host:port>] [--expires <n>d|<n>h] [--binary <notebook-ios binary>] [--library <file>|large] | --stop | --status"
umask 077
measuring_listener=""
gpui_listener=""
app_title=Notebook
if [ "${1:-}" = --measuring ]; then
    [ $# -ge 2 ] || { echo "$usage" >&2; exit 2; }
    [ "$machine" = Linux ] || { echo "The measuring build is shared from Linux" >&2; exit 1; }
    measuring_listener=$2
    shift 2
    app_identifier=com.maoniva.notebook.measuring
    app_title="Notebook measuring"
    share_folder=/var/tmp/notebook-rust/share-iphone-measuring
    serve_port=47444
    local_port=47481
    server_unit=notebook-rust-share-iphone-measuring
elif [ "${1:-}" = --measuring-gpui ]; then
    [ $# -ge 2 ] || { echo "$usage" >&2; exit 2; }
    [ "$machine" = Linux ] || { echo "The GPUI measuring app is shared from Linux" >&2; exit 1; }
    gpui_listener=$2
    shift 2
    app_identifier=com.maoniva.notebook.measuring.gpui
    app_title="GPUI measuring"
    share_folder=/var/tmp/notebook-rust/share-iphone-measuring-gpui
    serve_port=47445
    local_port=47482
    server_unit=notebook-rust-share-iphone-measuring-gpui
fi

serve_status() {
    status_json=$("$tailscale" serve status --json) || {
        echo "Could not read the Tailscale Serve configuration; nothing is changed" >&2
        exit 1
    }
    printf '%s\n' "$status_json"
}

# Prints the Serve configuration without this command's own entry, to compare before and after a change.
serve_entries_but_ours() {
    serve_json=$(serve_status) || exit 1
    printf '%s\n' "$serve_json" | python3 -c '
import json, sys
port = sys.argv[1]
status = json.loads(sys.stdin.read() or "{}") or {}
status.get("TCP", {}).pop(port, None)
for key in [key for key in status.get("Web", {}) if key.rsplit(":", 1)[-1] == port]:
    status["Web"].pop(key)
print(json.dumps(status, indent=2, sort_keys=True))
' "$serve_port"
}

# Says "ours" when the Serve entry on the share port is this command's, "none" when there is none, and "other"
# when something else holds the port.
serve_port_holder() {
    serve_json=$(serve_status) || exit 1
    printf '%s\n' "$serve_json" | python3 -c '
import json, sys
port, target = sys.argv[1], sys.argv[2]
status = json.loads(sys.stdin.read() or "{}") or {}
taken = port in status.get("TCP", {}) or any(
    port in session.get("TCP", {}) for session in status.get("Foreground", {}).values())
handlers = [web.get("Handlers", {}) for key, web in status.get("Web", {}).items() if key.rsplit(":", 1)[-1] == port]
if not taken:
    print("none")
elif handlers and all(h == {"/": {"Proxy": target}} for h in handlers):
    print("ours")
else:
    print("other")
' "$serve_port" "http://127.0.0.1:$local_port"
}

# Says "on" when Tailscale Funnel publishes the share port to the internet, and "off" otherwise.
funnel_on_share_port() {
    serve_json=$(serve_status) || exit 1
    printf '%s\n' "$serve_json" | python3 -c '
import json, sys
port = sys.argv[1]
status = json.loads(sys.stdin.read() or "{}") or {}
funnels = [key for key, on in (status.get("AllowFunnel") or {}).items() if on and key.rsplit(":", 1)[-1] == port]
print("on" if funnels else "off")
' "$serve_port"
}

refuse_funnel() {
    funnel=$(funnel_on_share_port) || exit 1
    if [ "$funnel" != off ]; then
        echo "Tailscale Funnel is on for port $serve_port, which publishes what is served there to the internet." >&2
        echo "This command never uses Funnel and shares only to the tailnet; turn it off with" >&2
        echo "  tailscale funnel --https=$serve_port off" >&2
        echo "and run it again. $1" >&2
        exit 1
    fi
}

check_serve_entries_kept() {
    serve_entries_but_ours > "$share_folder/serve-after.json" || exit 1
    if ! cmp -s "$share_folder/serve-before.json" "$share_folder/serve-after.json"; then
        echo "The Tailscale Serve entries other than this command's changed; nothing more is changed:" >&2
        diff "$share_folder/serve-before.json" "$share_folder/serve-after.json" >&2 || true
        exit 1
    fi
}

sha256() {
    if [ "$machine" = Darwin ]; then
        shasum -a 256 | cut -d ' ' -f 1
    else
        sha256sum | cut -d ' ' -f 1
    fi
}

stop_server() {
    if [ "$machine" = Linux ] && [ "${1:-}" != --expired ]; then
        systemctl --user stop "$server_unit" 2>/dev/null || true
    fi
    if [ -f "$share_folder/server.pid" ]; then
        server_pid=$(cat "$share_folder/server.pid")
        if [ "${1:-}" != --expired ] && kill "$server_pid" 2>/dev/null; then
            while kill -0 "$server_pid" 2>/dev/null; do
                sleep 1
            done
        fi
        rm -f "$share_folder/server.pid"
    fi
}

take_down() {
    mkdir -p "$share_folder"
    chmod 700 "$share_folder"
    serve_entries_but_ours > "$share_folder/serve-before.json" || exit 1
    stop_server "${1:-}"
    port_holder=$(serve_port_holder) || exit 1
    case "$port_holder" in
        ours) "$tailscale" serve --https="$serve_port" off >/dev/null ;;
        other) echo "Left the Serve entry on port $serve_port alone: it is not this command's" >&2 ;;
        none) ;;
    esac
    check_serve_entries_kept
    rm -rf "$share_folder/build" "$share_folder/token" "$share_folder/published"
}

link() {
    printf 'https://%s:%s/%s/\n' "$(cat "$share_folder/host")" "$serve_port" "$(cat "$share_folder/token")"
}

case "${1:-}" in
    --stop)
        take_down "${2:-}"
        echo "Took the shared iPhone build down; its link no longer works."
        exit 0
        ;;
    --status)
        if [ -f "$share_folder/published" ] && [ -f "$share_folder/server.pid" ] \
            && kill -0 "$(cat "$share_folder/server.pid")" 2>/dev/null; then
            cat "$share_folder/published"
            echo "The link: $(link)"
        else
            echo "No iPhone build is shared."
        fi
        exit 0
        ;;
esac

expires=7d
binary=""
library=""
if [ -n "$measuring_listener" ]; then
    library=large
    case "$measuring_listener" in
        *:*[0-9]) ;;
        *) echo "--measuring takes the listener as host:port" >&2; exit 2 ;;
    esac
fi
while [ $# -gt 0 ]; do
    case "$1" in
        --library) [ $# -ge 2 ] || { echo "$usage" >&2; exit 2; }; library=$2; shift 2 ;;
        --expires) [ $# -ge 2 ] || { echo "$usage" >&2; exit 2; }; expires=$2; shift 2 ;;
        --binary) [ $# -ge 2 ] || { echo "$usage" >&2; exit 2; }; binary=$2; shift 2 ;;
        *) echo "$usage" >&2; exit 2 ;;
    esac
done
case "$expires" in
    *[!0-9]*d | *[!0-9]*h | d | h) echo "$usage" >&2; exit 2 ;;
    *d) expires_seconds=$(( ${expires%d} * 86400 )) ;;
    *h) expires_seconds=$(( ${expires%h} * 3600 )) ;;
    *) echo "$usage" >&2; exit 2 ;;
esac
if [ "$expires_seconds" -lt 3600 ] || [ "$expires_seconds" -gt $((30 * 86400)) ]; then
    echo "--expires must be from 1h to 30d" >&2
    exit 2
fi

case "$machine" in
    Darwin | Linux) ;;
    *) echo "Run this on Linux or on the Mac" >&2; exit 1 ;;
esac
[ -x "$tailscale" ] || { echo "Tailscale is not at $tailscale" >&2; exit 1; }
host=$("$tailscale" status --json | python3 -c 'import json, sys; print(json.load(sys.stdin)["CertDomains"][0])')
port_holder=$(serve_port_holder) || exit 1
if [ "$port_holder" = other ]; then
    echo "Something other than this command serves HTTPS port $serve_port on the tailnet; it is left alone." >&2
    exit 1
fi
refuse_funnel "Nothing is changed."

cd "$repository_root"
branch=$(git symbolic-ref --quiet --short HEAD || echo "(no branch)")
commit=$(git rev-parse HEAD)
short_commit=$(printf %.7s "$commit")
commit_subject=$(git log -1 --format=%s)
uncommitted=$(git status --porcelain | cut -c4- | tr '\n' ' ')
library_file_version=$(sed -n 's/^pub const LIBRARY_FILE_VERSION: i64 = \([0-9]*\);$/\1/p' \
    crates/notebook-store/src/library_file.rs)
build_number=$(( $(date +%s) / 60 ))

if [ -z "$binary" ]; then
    echo "Building notebook-ios for an iPhone from $branch at $(git rev-parse --short HEAD)"
    if [ "$machine" = Darwin ]; then
        IPHONEOS_DEPLOYMENT_TARGET=17.0 livetree task --medium -- \
            cargo build --locked --release -j 2 -p notebook-ios --target aarch64-apple-ios
    elif [ -n "$measuring_listener" ]; then
        NOTEBOOK_BUILD_FEATURES=measuring NOTEBOOK_MEASURING_LISTENER=$measuring_listener \
            NOTEBOOK_MEASURING_BUILD="branch $branch, commit $short_commit, build $build_number" \
            livetree task --heavy -- tools/build-apple-linux.sh ios
    else
        livetree task --heavy -- tools/build-apple-linux.sh ios
    fi
    binary=target/aarch64-apple-ios/release/notebook-ios
fi
[ -f "$binary" ] || { echo "$binary is not a file" >&2; exit 1; }

next=$share_folder/next
rm -rf "$next"
mkdir -p "$next/Payload" "$next/build"
bundle=$next/Payload/NotebookRust.app
set --
starter_description=""
if [ -n "$library" ]; then
    starter_library=$next/starter-library.sqlite
    if [ "$library" = large ]; then
        echo "Making the large generated library with generate-library from $branch at $short_commit"
        if [ "$machine" = Darwin ]; then
            livetree task --medium -- cargo build --locked --release -j 2 -p notebook-test-support \
                --bin generate-library
        else
            livetree task --heavy -- cargo build --locked --release -p notebook-test-support --bin generate-library
        fi
        target/release/generate-library large --path "$next/generated.sqlite" >/dev/null
        library_source=$next/generated.sqlite
        library_name="the large generated library"
    else
        [ -f "$library" ] || { echo "$library is not a file" >&2; exit 1; }
        library_source=$library
        library_name=$(basename "$library")
    fi
    starter_description=$(python3 -I - "$library_source" "$starter_library" "$library_file_version" \
        "$library_name" <<'PYTHON'
import sqlite3, sys
source, starter, version, name = sys.argv[1], sys.argv[2], int(sys.argv[3]), sys.argv[4]
library_application_id = 0x4E625273
reading = sqlite3.connect(f"file:{source}?mode=ro", uri=True)
writing = sqlite3.connect(starter)
reading.backup(writing)
reading.close()
writing.execute("PRAGMA journal_mode = DELETE")
application_id = writing.execute("PRAGMA application_id").fetchone()[0]
file_version = writing.execute("PRAGMA user_version").fetchone()[0]
if application_id != library_application_id:
    sys.exit(f"{source} is not a library file")
if file_version != version:
    sys.exit(f"{source} is a library file of version {file_version}, and this build reads only version {version}")
notes = writing.execute("SELECT count(*) FROM notes").fetchone()[0]
blocks = writing.execute("SELECT count(*) FROM blocks").fetchone()[0]
writing.close()
print(f"{name}: {notes:,} notes, {blocks:,} blocks")
PYTHON
) || exit 1
    rm -f "$next/generated.sqlite" "$next/generated.sqlite-wal" "$next/generated.sqlite-shm"
    set -- --starter-library "$starter_library"
fi
if [ "$machine" = Darwin ]; then
    tools/in-login-session.sh tools/bundle-ios.sh --device --build-number "$build_number" "$@" "$binary" "$bundle"
    codesign --verify --strict "$bundle"
    security cms -D -i "$bundle/embedded.mobileprovision" > "$next/profile.plist"
else
    if [ -n "$measuring_listener" ]; then
        set -- --measuring --build-number "$build_number" "$@"
    elif [ -n "$gpui_listener" ]; then
        set -- --measuring-gpui --build-number "$build_number" "$@"
    else
        set -- --build-number "$build_number" "$@"
    fi
    tools/bundle-ios-linux.sh "$@" "$binary" "$bundle"
    openssl smime -verify -noverify -inform der -in "$bundle/embedded.mobileprovision" -out "$next/profile.plist" \
        2>/dev/null
fi
[ "$(python3 -c 'import plistlib, sys; print(plistlib.load(open(sys.argv[1], "rb"))["CFBundleIdentifier"])' \
    "$bundle/Info.plist")" = "$app_identifier" ] || {
    echo "The bundle's identifier is not $app_identifier" >&2
    exit 1
}
profile_answer=$(python3 - "$next/profile.plist" <<'PYTHON'
import plistlib, sys
profile = plistlib.load(open(sys.argv[1], "rb"))
print(int(profile["ExpirationDate"].timestamp()), len(profile.get("ProvisionedDevices", [])))
PYTHON
)
rm -f "$next/profile.plist"
profile_expiry=${profile_answer% *}
provisioned_devices=${profile_answer#* }
[ "$provisioned_devices" -gt 0 ] || { echo "The provisioning profile lists no device" >&2; exit 1; }
expiry=$(( $(date +%s) + expires_seconds ))
[ "$expiry" -le "$profile_expiry" ] || expiry=$profile_expiry
if [ "$machine" = Darwin ]; then
    (cd "$next" && ditto -c -k --sequesterRsrc --keepParent Payload build/app.ipa)
else
    (cd "$next" && zip -qry build/app.ipa Payload)
fi

token=$(python3 -c 'import secrets; print(secrets.token_hex(32))')
python3 - "$next/build" "$host:$serve_port" "$token" "$app_identifier" "$build_number" "$branch" "$commit" \
    "$commit_subject" "$uncommitted" "$library_file_version" "$expiry" "$starter_description" "$app_title" \
    "$measuring_listener" "$gpui_listener" <<'PYTHON'
import html, pathlib, sys, time, urllib.parse
(folder, address, token, identifier, build_number, branch, commit, subject, uncommitted, library_version,
    expiry, starter, title, measuring_listener, gpui_listener) = sys.argv[1:]
folder = pathlib.Path(folder)
base = f"https://{address}/{token}/"
(folder / "manifest.plist").write_text(f"""<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>items</key>
    <array>
        <dict>
            <key>assets</key>
            <array>
                <dict>
                    <key>kind</key>
                    <string>software-package</string>
                    <key>url</key>
                    <string>{base}app.ipa</string>
                </dict>
            </array>
            <key>metadata</key>
            <dict>
                <key>bundle-identifier</key>
                <string>{identifier}</string>
                <key>bundle-version</key>
                <string>{build_number}</string>
                <key>kind</key>
                <string>software</string>
                <key>title</key>
                <string>{title}</string>
            </dict>
        </dict>
    </array>
</dict>
</plist>
""")
install = "itms-services://?action=download-manifest&url=" + urllib.parse.quote(base + "manifest.plist", safe="")
changes = (f"<p>Built with changes not committed in: <code>{html.escape(uncommitted.strip())}</code>.</p>"
           if uncommitted.strip() else "")
expires = time.strftime("%d %B %Y at %H:%M", time.localtime(int(expiry)))
if starter:
    library_text = f"""<p>This build carries a starter library, {html.escape(starter)}. The phone gets it only when
this app is not installed yet: the app copies it into place when it starts and finds no library of its own.</p>
<p><strong>If this app is already on this phone, delete it first:</strong> touch and hold the app on the Home
Screen, choose Remove App, then Delete App, which deletes its library. Then install from this page.</p>
<ul>
<li>This app not on this phone yet: it opens the starter library.</li>
<li>This app already installed: it keeps its own library and the starter is never used.</li>
</ul>"""
else:
    library_text = f"""<p>The library on this phone stays as it is: an install from a link cannot put one there.</p>
<ul>
<li>This app not on this phone yet: it opens a new library with one empty note to write in.</li>
<li>This app installed with a library of version {library_version}: it opens that library as it was.</li>
<li>This app installed with a library of an older version, from version 4 on: it keeps a copy of that library
beside it, upgrades it to version {library_version} and opens it.</li>
<li>This app installed with a library of version 3 or older, or newer than {library_version}: it shows a blank page,
refuses that library and leaves it untouched. To start again, touch and hold the app on the Home Screen, choose
Remove App, then Delete App, which deletes its library, and install from this page again.</li>
</ul>"""
measuring_text = ""
if measuring_listener:
    measuring_text = f"""<p><strong>This is the measuring build.</strong> It installs beside Notebook as
"Measuring", opens only the generated library it carries, and posts frame timings, numbers and labels only, to
<code>{html.escape(measuring_listener)}</code> on the tailnet. Keep Tailscale connected on this phone. Open it,
choose Run by itself and leave the phone still for about two minutes; then choose Run by hand and follow what the
screen says.</p>"""
if gpui_listener:
    measuring_text = f"""<p><strong>This is the GPUI measuring app.</strong> It installs beside Notebook as "GPUI",
holds no library, and posts frame timings, numbers and labels only, to <code>{html.escape(gpui_listener)}</code> on
the tailnet. Keep Tailscale connected on this phone and turn Low Power Mode off. Open it, choose Run by itself and
leave the phone still for about 45 seconds; then choose Type by hand and follow what the screen says.</p>"""
    library_text = ""
(folder / "index.html").write_text(f"""<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{html.escape(title)}</title>
<style>
body {{ font: 17px -apple-system, sans-serif; margin: 32px 20px; line-height: 1.4; }}
a.install {{ display: block; text-align: center; background: #0a84ff; color: #fff; padding: 14px;
            border-radius: 12px; text-decoration: none; font-weight: 600; margin: 24px 0; }}
small {{ color: #666; }}
</style>
</head>
<body>
<h2>{html.escape(title)}</h2>
{measuring_text}
<p>Branch <code>{html.escape(branch)}</code>, commit <code>{commit[:7]}</code>: {html.escape(subject)}</p>
{changes}
<p>Build {build_number}. It reads library files of version {library_version}.</p>
<a class="install" href="{html.escape(install)}">Install on iPhone</a>
<p>After tapping, confirm Install, then go to the Home Screen and wait for it to finish.</p>
{library_text}
<small>Reachable only on the tailnet, until {expires}.</small>
</body>
</html>
""")
PYTHON

take_down
mv "$next/build" "$share_folder/build"
rm -rf "$next"
printf '%s\n' "$host" > "$share_folder/host"
(umask 077 && printf '%s\n' "$token" > "$share_folder/token")
mkdir -p "$share_folder/bin"
cp tools/share-iphone.sh tools/share-iphone-server.py "$share_folder/bin/"
touch "$share_folder/server.log"
if [ "$machine" = Darwin ]; then
    nohup python3 "$share_folder/bin/share-iphone-server.py" "$share_folder" "$local_port" "$expiry" \
        < /dev/null >> "$share_folder/server.log" 2>&1 &
    printf '%s\n' "$!" > "$share_folder/server.pid"
else
    systemctl --user reset-failed "$server_unit" 2>/dev/null || true
    systemd-run --user --quiet --collect --unit="$server_unit" --setenv=PATH="$PATH" \
        -p StandardInput=null -p StandardOutput="append:$share_folder/server.log" \
        -p StandardError="append:$share_folder/server.log" \
        python3 "$share_folder/bin/share-iphone-server.py" "$share_folder" "$local_port" "$expiry"
    server_pid=$(systemctl --user show -p MainPID --value "$server_unit")
    [ "$server_pid" -gt 0 ] || { echo "The server did not start; see $share_folder/server.log" >&2; exit 1; }
    printf '%s\n' "$server_pid" > "$share_folder/server.pid"
fi
"$tailscale" serve --bg --https="$serve_port" "http://127.0.0.1:$local_port" >/dev/null
check_serve_entries_kept
if [ "$(funnel_on_share_port)" != off ]; then
    take_down
    echo "Tailscale Funnel came on for port $serve_port while sharing, which would publish the build to the" >&2
    echo "internet; the share is taken down. Turn Funnel off with: tailscale funnel --https=$serve_port off" >&2
    exit 1
fi
expiry_text=$(python3 -c '
import sys, time
print(time.strftime("%d %B %Y at %H:%M", time.localtime(int(sys.argv[1]))))' "$expiry")
cat > "$share_folder/published" <<PUBLISHED
Shared: $app_title build $build_number, branch $branch, commit $commit
Starter library: ${starter_description:-none}
Expires: $expiry_text
PUBLISHED

checked=no
for attempt in 1 2 3 4 5 6; do
    if curl -fsS "$(link)" -o "$share_folder/check-page.html" \
        && cmp -s "$share_folder/check-page.html" "$share_folder/build/index.html"; then
        if curl -fsS "$(link)manifest.plist" | cmp -s - "$share_folder/build/manifest.plist" \
            && [ "$(curl -fsS "$(link)app.ipa" | sha256)" = "$(sha256 < "$share_folder/build/app.ipa")" ] \
            && [ "$(curl -s -o /dev/null -w '%{http_code}' "https://$host:$serve_port/")" = 404 ]; then
            checked=yes
            break
        fi
    fi
    echo "The link does not answer as it should yet (try $attempt of 6)" >&2
    sleep 2
done
rm -f "$share_folder/check-page.html"
if [ "$checked" != yes ]; then
    echo "The link did not give back the page, the manifest and the package; take it down with $0 --stop" >&2
    exit 1
fi
cat "$share_folder/published"
echo "Checked through the tailnet: the page, the manifest and the package come back as stored."
echo "Open this link in Safari on the iPhone; it is a secret, so keep it out of files, issues and commits:"
link
