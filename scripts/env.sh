export PATH="$HOME/.nvm/versions/node/v24.14.0/bin:$HOME/.rustup/toolchains/stable-aarch64-apple-darwin/bin:$HOME/.cargo/bin:/opt/homebrew/bin:/usr/local/bin:$HOME/.local/bin:/usr/bin:/bin:/usr/sbin:/sbin"
export NB_ROOT=/var/tmp/notebook-rust/ticket-10
export NB_UDID="BE2F4C8B-D57E-49E3-9409-CCDF0ACFE36E"
export NB_BUNDLE=com.avinoam.notebook-rust.ios-host-experiment
export NB_APP=/var/tmp/notebook-rust/ticket-10/build/NotebookRustHost.app

nb_lock() {
  local lock="$1" waited=0
  until mkdir "$lock" 2>/dev/null; do
    sleep 30
    waited=$((waited + 30))
    if [ "$waited" -ge 1800 ]; then
      echo "taking stale $lock after 30 minutes" >&2
      break
    fi
  done
}

nb_build_lock() {
  nb_lock /tmp/nb-ticket10-build.lock
  trap 'rmdir /tmp/nb-ticket10-build.lock 2>/dev/null' EXIT
}

nb_sim_lock() {
  nb_lock /tmp/nb-ticket10-sim.lock
  trap 'rmdir /tmp/nb-ticket10-sim.lock 2>/dev/null' EXIT
}

nb_boot() {
  xcrun simctl boot "$NB_UDID" 2>/dev/null || true
  xcrun simctl bootstatus "$NB_UDID" >/dev/null
}
