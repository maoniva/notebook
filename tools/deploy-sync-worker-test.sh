#!/usr/bin/env bash
# Runs tools/deploy-sync-worker.sh end to end against a local stand-in, with no Cloudflare account: a stand-in
# wrangler whose `whoami` accepts only the stand-in token and whose `deploy` starts the real Worker under
# `wrangler dev` on 127.0.0.1 and names its address, as `wrangler deploy` names the workers.dev one. Each case runs
# in a folder of its own under <worktree scratch folder>/deploy-sync-worker-test/<run>/ (tools/worktree-scratch-folder.sh),
# removed when the cases pass.
# What only the owner can do, the account, the subdomain and the token, is typed in by the cases as the owner would.
#
# Usage: tools/deploy-sync-worker-test.sh
set -euo pipefail

repository_folder="$(cd "$(dirname "$0")/.." && pwd)"
wizard="$repository_folder/tools/deploy-sync-worker.sh"
worker_folder="$repository_folder/services/sync"
repository_root=$repository_folder
. "$repository_root/tools/worktree-scratch-folder.sh"
run_folder="$worktree_scratch_folder/deploy-sync-worker-test/$(date -u +%Y%m%dT%H%M%SZ)-$$"
tools_folder="$repository_folder/tools"
. "$tools_folder/protected-data-folders.sh"
refuse_protected_data_folder "$run_folder"
stand_in_token="stand-in-token-0123456789"
stand_in_account="0123456789abcdef0123456789abcdef"
failures=0

mkdir -p "$run_folder"
command -v pnpm >/dev/null 2>&1 || { echo "deploy-sync-worker-test: pnpm is not on PATH" >&2; exit 1; }
pnpm --dir "$worker_folder" install --frozen-lockfile --reporter=silent

stand_in_wrangler="$run_folder/wrangler"
cat > "$stand_in_wrangler" <<STAND_IN
#!/usr/bin/env bash
set -eu
case "\$1" in
    whoami)
        [ "\${CLOUDFLARE_API_TOKEN:-}" = "$stand_in_token" ] || { echo "Invalid API token" >&2; exit 1; }
        [ "\${CLOUDFLARE_ACCOUNT_ID:-}" = "$stand_in_account" ] || { echo "Unknown account" >&2; exit 1; }
        echo "You are logged in with an API Token."
        ;;
    deploy)
        [ "\$(pwd)" = "$worker_folder" ] || { echo "deploy ran outside services/sync" >&2; exit 1; }
        port=\$(python3 -c 'import socket; s = socket.socket(); s.bind(("127.0.0.1", 0)); print(s.getsockname()[1])')
        nohup pnpm exec wrangler dev --local --ip 127.0.0.1 --port "\$port" \\
            --persist-to "\$NOTEBOOK_STAND_IN_FOLDER/worker-state" --show-interactive-dev-session=false \\
            > "\$NOTEBOOK_STAND_IN_FOLDER/worker.log" 2>&1 < /dev/null &
        echo \$! > "\$NOTEBOOK_STAND_IN_FOLDER/worker.pid"
        echo "Uploaded notebook-sync"
        echo "Deployed notebook-sync triggers"
        echo "  http://127.0.0.1:\$port"
        echo "Current Version ID: 00000000-0000-0000-0000-000000000000"
        ;;
    *) echo "stand-in wrangler: unexpected \$*" >&2; exit 1 ;;
esac
STAND_IN
chmod +x "$stand_in_wrangler"

stop_worker() {
    local case_folder=$1
    [[ -f "$case_folder/worker.pid" ]] || return 0
    pkill -TERM -P "$(cat "$case_folder/worker.pid")" 2>/dev/null || true
    kill "$(cat "$case_folder/worker.pid")" 2>/dev/null || true
    rm -f "$case_folder/worker.pid"
}

cleanup() {
    for case_folder in "$run_folder"/*/; do stop_worker "$case_folder"; done
}
trap cleanup EXIT

case_folder=""
case_output=""
case_status=0

# run_case NAME ENV_FILE_CONTENTS INPUT runs the wizard with that input on its standard input. An empty
# ENV_FILE_CONTENTS leaves the file of the token missing.
run_case() {
    local name=$1 env_contents=$2 input=$3
    case_folder="$run_folder/$name"
    mkdir -p "$case_folder/cloudflare"
    if [[ -n "$env_contents" ]]; then
        (umask 077 && printf '%s' "$env_contents" > "$case_folder/cloudflare/.env")
    fi
    case_status=0
    case_output=$(printf '%b' "$input" |
        NOTEBOOK_CLOUDFLARE_ENV="$case_folder/cloudflare/.env" \
        NOTEBOOK_DEPLOY_WRANGLER="$stand_in_wrangler" \
        NOTEBOOK_SYNC_SERVER_FILE="$case_folder/config/sync-server" \
        NOTEBOOK_STAND_IN_FOLDER="$case_folder" \
        NOTEBOOK_HEALTH_ATTEMPTS=60 \
        "$wizard" 2>&1) || case_status=$?
    stop_worker "$case_folder"
    printf '%s\n' "$case_output" > "$case_folder/output.log"
}

expect() {
    local description=$1
    shift
    if "$@"; then
        echo "ok: $description"
    else
        echo "FAILED: $description (output in $case_folder/output.log)" >&2
        failures=$((failures + 1))
    fi
}

output_has() { grep -qF -- "$1" <<< "$case_output"; }
output_lacks() { ! grep -qF -- "$1" <<< "$case_output"; }
server_file_is_local() { grep -qxE 'http://127\.0\.0\.1:[0-9]+' "$case_folder/config/sync-server"; }
no_server_file() { [[ ! -e "$case_folder/config/sync-server" ]]; }
file_mode_is() { [[ "$(stat -c %a "$1")" == "$2" ]]; }
env_file_is() { [[ "$(cat "$case_folder/cloudflare/.env")" == "$1" ]]; }

saved_env="CLOUDFLARE_API_TOKEN=$stand_in_token
CLOUDFLARE_ACCOUNT_ID=\"$stand_in_account\"
"

echo "case: the owner has saved the token and the account id"
run_case saved "$saved_env" '\ny\n'
expect "the wizard succeeds" test "$case_status" -eq 0
expect "it asks for no token" output_lacks "Paste the token"
expect "it says the owner's stages are done" output_has "Only you can do this, and it is done"
expect "it checks /health" output_has "/health, as NotebookRust/setup (sync)"
expect "it writes the stand-in's address" server_file_is_local
expect "it leaves the saved file as it was" env_file_is "${saved_env%$'\n'}"
expect "it lists what only the owner could do" output_has "choosing the account's workers.dev subdomain"
expect "it never prints the token" output_lacks "$stand_in_token"

echo "case: no file of the token yet, so the owner types the token and the account id in"
run_case typed "" "\n\n\n$stand_in_token\n$stand_in_account\ny\n"
expect "the wizard succeeds" test "$case_status" -eq 0
expect "it asks for the token" output_has "Paste the token"
expect "it writes the stand-in's address" server_file_is_local
expect "it saves the token at mode 0600" file_mode_is "$case_folder/cloudflare/.env" 600
expect "it saves the folder at mode 0700" file_mode_is "$case_folder/cloudflare" 700
expect "it saves both values" env_file_is "CLOUDFLARE_API_TOKEN='$stand_in_token'
CLOUDFLARE_ACCOUNT_ID='$stand_in_account'"
expect "it never prints the token" output_lacks "$stand_in_token"

echo "case: wrangler whoami refuses the token"
run_case refused "CLOUDFLARE_API_TOKEN=not-the-token
CLOUDFLARE_ACCOUNT_ID=$stand_in_account
" '\ny\n'
expect "the wizard fails" test "$case_status" -ne 0
expect "it says the token was refused" output_has "wrangler whoami refused the token"
expect "it deploys nothing" test ! -e "$case_folder/worker-state"
expect "it writes no address" no_server_file

echo "case: the owner declines the deploy"
run_case declined "$saved_env" '\nn\n'
expect "the wizard fails" test "$case_status" -ne 0
expect "it says nothing was deployed" output_has "Nothing was deployed"
expect "it deploys nothing" test ! -e "$case_folder/worker-state"
expect "it writes no address" no_server_file

echo "case: the file of the token lacks the account id"
run_case incomplete "CLOUDFLARE_API_TOKEN=$stand_in_token
" '\n'
expect "the wizard fails" test "$case_status" -ne 0
expect "it names the lines it needs" output_has "needs the lines CLOUDFLARE_API_TOKEN"
expect "it leaves the file as it was" env_file_is "CLOUDFLARE_API_TOKEN=$stand_in_token"
expect "it writes no address" no_server_file

if [[ $failures -gt 0 ]]; then
    echo "deploy-sync-worker-test: $failures failed; the cases' folders are in $run_folder" >&2
    exit 1
fi
rm -rf "$run_folder"
echo "deploy-sync-worker-test: all passed"
