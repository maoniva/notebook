# Installing on the owner's Mac and iPhone

How the walking skeleton is installed as "Notebook" (`com.maoniva.notebook`) on the Mac and on the paired
iPhone, each showing the large generated library. Everything runs on the Mac, from a checkout under
`/var/tmp/notebook-rust/` made by `tools/sync-mac.sh`, with the `PATH` that `. tools/mac-env.sh` sets.

The old apps, `com.avinoam.notebook` and `com.avinoam.notebook2`, hold the owner's real notes, and so does
`com.avinoam.notebook-rust`, this app's identifier until 23 November 2026 (`docs/architecture.md`). The scripts refuse a
bundle with any other identifier than `com.maoniva.notebook`, print it before installing, and touch no other
app, data folder or container.

## Steps

```sh
livetree task --medium -- cargo build --locked --release -j 2 -p notebook-desktop -p notebook-test-support \
    --bin notebook-desktop --bin generate-library
IPHONEOS_DEPLOYMENT_TARGET=17.0 livetree task --medium -- cargo build --locked --release -j 2 -p notebook-ios \
    --target aarch64-apple-ios
target/release/generate-library large --path /var/tmp/notebook-rust/generated-libraries/large.sqlite

tools/bundle-mac.sh target/release/notebook-desktop "/var/tmp/notebook-rust/bundles/Notebook.app"
tools/install-mac.sh "/var/tmp/notebook-rust/bundles/Notebook.app" \
    /var/tmp/notebook-rust/generated-libraries/large.sqlite

tools/in-login-session.sh tools/bundle-ios.sh --device target/aarch64-apple-ios/release/notebook-ios \
    /var/tmp/notebook-rust/bundles/NotebookRust-device.app
tools/install-iphone.sh /var/tmp/notebook-rust/bundles/NotebookRust-device.app \
    /var/tmp/notebook-rust/generated-libraries/large.sqlite
```

- The Mac's heavy jobs wait without end while the owner's apps hold its memory, so the builds run as `--medium`
  with `-j 2`.
- Signing for the iPhone needs the login keychain, which a shell over `ssh` cannot use, even inside a `livetree
  task`: `codesign` fails with `errSecInternalComponent`. `tools/in-login-session.sh` runs the bundling as a
  launchd job in the owner's session, where it signs without a prompt. Run over `ssh`, it needs the owner logged in
  at the Mac.
- The generator refuses a path inside an app's data folder, so the library is made under `/var/tmp` and the install
  scripts copy it in.

## Where things go

| | macOS | iPhone |
|---|---|---|
| The app | `/Applications/Notebook.app`, or `~/Applications` when `/Applications` is not writable; a `Notebook Rust.app` there, the name before #214, is removed when it holds `com.maoniva.notebook` | installed by `xcrun devicectl device install app` |
| The library | `~/Library/Application Support/com.maoniva.notebook/library.sqlite` | `Library/Application Support/com.maoniva.notebook/library.sqlite` in the app's own data container, copied by `xcrun devicectl device copy to --domain-type appDataContainer --domain-identifier com.maoniva.notebook` |
| Signing | on Linux, Apple Development with the owner's Mac development profile for `com.maoniva.notebook` in the signing folder, which lets the app reach iCloud Keychain, or ad hoc when there is none; ad hoc by `codesign` on the Mac | Apple Development, with the Xcode-managed profile in `~/Library/Developer/Xcode/UserData/Provisioning Profiles` that covers `com.maoniva.notebook` (the team's wildcard profile if there is no exact one) and lists the phone |
| The icon | `assets/icon/AppIcon.icon`, compiled by `actool` | the same |

Each script keeps a library already in place, so a later install keeps what the app wrote there. `--replace-library`
copies the library in again; on the iPhone it does so by removing `com.maoniva.notebook` and its container
first, since `devicectl` cannot delete a file in a container.

## The Mac app, built on Linux

Linux builds the Mac app and installs it on the Mac over `ssh`; the Mac builds nothing for it. On Linux, from the
checkout of the branch to install:

```sh
tools/mac-app-linux.sh build
tools/mac-app-linux.sh install /var/tmp/notebook-rust/generated-libraries/version-<n>-<tables>/large.sqlite
```

- **`build`** needs no connection to the Mac. It builds `notebook-desktop` for `aarch64-apple-darwin` with
  `tools/build-apple-linux.sh macos`, as a heavy `livetree` task, into this checkout's `target` folder, recording the
  SDK's version in the binary as a build on the Mac does. `tools/bundle-mac-linux.sh` then makes
  `target/aarch64-apple-darwin/release/Notebook.app` as `tools/bundle-mac.sh` does, with the same `Info.plist`
  (both write it with `tools/mac-info-plist.py`) and the icon compiled on the Mac, and signs it with `rcodesign`.
  With a Mac profile in the signing folder (below) it embeds it as `Contents/embedded.provisionprofile` and signs
  with `signing.p12`, claiming `com.apple.application-identifier`, the team and the keychain access group of
  `com.maoniva.notebook`; Linux checks that the signature names the team and claims them, and that
  `rcodesign verify` accepts it. With none it signs ad hoc, and the app keeps no secrets and cannot sync; Linux
  checks that the signature is ad hoc. Either way Linux checks that it names `com.maoniva.notebook` and seals
  the `Info.plist` and the resources, and the full check is the Mac's. A first build takes a few minutes, and one
  after a small change a few seconds.
- **`install <library>`** copies the bundle, with the library file and the tools it runs there, into
  `/var/tmp/notebook-rust/mac-app-from-linux/` on the Mac, replacing an earlier copy, and runs `tools/install-mac.sh`
  on it. That refuses while the installed app is running and keeps a library already in place; `--replace-library`
  replaces it. Then the Mac's `codesign --verify --strict` must accept the installed bundle, and its binary's
  checksum must be the one Linux built.
- **`copy`** only copies the bundle into that folder and checks it there, and **`first-frame <library>`** copies it
  and opens its program once on a copy of the library on the display marked for agents, queueing for the lease. It
  fails unless the window is on that display and the frame log, kept in that folder, says a frame was presented.
- **`key-store-check`** copies a bundle signed with the profile and runs its program once in the owner's login
  session with `NOTEBOOK_KEY_STORE_CHECK` set: it writes a throwaway key in the test store
  `com.maoniva.notebook.test-library-key`, reads it back and deletes it, as the iPhone's check below does, and
  fails unless each answer was right.
- **The Mac profile, once, by the owner:** `tools/mac-signing-profile-wizard.sh`, on Linux with the Mac reachable,
  walks through choosing the paid team in a throwaway Xcode project for `com.maoniva.notebook`, which makes either
  the team's wildcard, "Mac Team Provisioning Profile: \*", or one named for the identifier,
  "Mac Team Provisioning Profile: com.maoniva.notebook", and either is right; copies it into the signing folder as
  `mac-development.provisionprofile`, refusing one that lasts under 30 days, which is a personal team's; then
  builds and runs `key-store-check`. The profile lasts a year and runs only on the Macs it lists; running the
  wizard again replaces it.
- **Once, and again when Xcode's SDK or the icon changes:** `tools/setup-apple-linux.sh macos` copies the macOS SDK
  (673 MB) and the icon as `actool` compiles it for the Mac, as for the iPhone below.
- Tests that run on the Mac are still built there, in a checkout made by `tools/sync-mac.sh`.

## From a link, when the iPhone is not connected

`tools/install-iphone.sh` needs the phone reachable by `devicectl`. When it is not, `tools/share-iphone.sh` puts a
build on it from a link that only the tailnet reaches. It runs on Linux, which needs the Mac only for a setup done
once, or on the Mac. On Linux, from the checkout of the branch to share:

```sh
tools/share-iphone.sh
```

On the Mac, from a checkout of the branch made from Linux:

```sh
tools/sync-mac.sh /var/tmp/notebook-rust/share-iphone-checkout
ssh avinoam.local 'cd /var/tmp/notebook-rust/share-iphone-checkout && . tools/mac-env.sh && tools/share-iphone.sh'
```

It builds `notebook-ios` for a device (`--binary <file>` takes one already built) and signs it with the build number
set to the minutes since the Unix epoch: on Linux with `tools/build-apple-linux.sh` and `tools/bundle-ios-linux.sh`,
on the Mac in the owner's session as `tools/bundle-ios.sh --device` does. It packages it, and serves the install
page, the manifest and the package under a new random token of 256 bits. It then fetches all
three through the link and prints the link: open it in Safari on the iPhone and tap Install on iPhone. The page names
the branch, the commit, any files with changes not committed, the build number and the library file version the
build reads.

- **One build at a time.** A run replaces the build shared before it, and the earlier link stops working at once.
  A phone that installed from it keeps the app.
- **The link expires** after 7 days, or after `--expires <n>d` or `<n>h` (1 hour to 30 days), never past the
  provisioning profile. `tools/share-iphone.sh --stop` takes it down at once, and `--status` says what is shared and
  prints the link again.
- **The link is a secret.** Anyone on the tailnet who has it can install the build. Keep it out of the repository,
  issues, commits and notes. The server's log writes `<token>` in its place.
- **Only the tailnet.** The command adds one Tailscale Serve entry of its own, HTTPS port 47443 to
  `127.0.0.1:47480`, never Funnel. It compares every other Serve entry before and after each change and stops when
  one differs. It refuses to start when something else holds port 47443, or when Funnel is on for that port, and
  takes the share down if Funnel is on for it after serving. It fetches the page, the manifest and the package back
  through the link and compares each with the one it built, byte for byte.
- **The machine must be awake** and on the tailnet while the phone downloads. The server does not come back after
  the machine restarts; run the command again, or `--stop` to remove the Serve entry left behind. On Linux the
  server runs as the systemd user unit `notebook-rust-share-iphone`, which outlives the shell and a logout, since
  linger is on; on the Mac it runs under `nohup`.
- **Each machine shares its own build**, under its own name on the tailnet: a share from Linux leaves the Mac's
  alone, and the other way round.
- **An update.** Each build has a higher build number than the one before and is signed by the same team for
  `com.maoniva.notebook`, so iOS installs it over the app already there and keeps the app's data container.
- What it keeps is in `/var/tmp/notebook-rust/share-iphone/` on the machine that shares, readable only by its owner:
  the package, the token, the server's log and its process id. Both machines run the same server,
  `tools/share-iphone-server.py`.

### Building and signing on Linux

Linux builds, bundles and signs the same app as the Mac. The owner allowed Apple's SDK and the signing key on the
Linux machine, outside the repository (`docs/research/iphone-builds-without-the-mac.md`).

- **`key-store-check`** copies a bundle signed with the profile and runs its program once in the owner's login
  session with `NOTEBOOK_KEY_STORE_CHECK` set: it writes a throwaway key in the test store
  `com.maoniva.notebook.test-library-key`, reads it back and deletes it, as the iPhone's check below does, and
  fails unless each answer was right.
- **The Mac profile, once, by the owner:** `tools/mac-signing-profile-wizard.sh`, on Linux with the Mac reachable,
  walks through choosing the paid team in a throwaway Xcode project for `com.maoniva.notebook`, which makes either
  the team's wildcard, "Mac Team Provisioning Profile: \*", or one named for the identifier,
  "Mac Team Provisioning Profile: com.maoniva.notebook", and either is right; copies it into the signing folder as
  `mac-development.provisionprofile`, refusing one that lasts under 30 days, which is a personal team's; then
  builds and runs `key-store-check`. The profile lasts a year and runs only on the Macs it lists; running the
  wizard again replaces it.
- **Once, and again when Xcode's SDK or the icon changes:** `tools/setup-linux.sh` installs `clang`, `llvm`, `zip`
  and `rcodesign`, and `tools/setup-apple-linux.sh ios` copies the iOS SDK and the icon compiled by `actool` from the
  Mac into `~/.local/share/notebook-rust-apple/`. Nothing on Linux compiles the icon, so it is kept for each hash of
  `assets/icon`; a bundle made with a changed icon fails and names the setup to run again.
- **The signing folder** is `~/.config/notebook-rust-signing/`, at mode 700: the key and certificate exported from
  the Mac's keychain as `signing.p12`, its password in `p12-password`, and the team's provisioning profiles as
  `*.mobileprovision`. The profile is chosen by `tools/bundle-ios.sh`'s rules: for iOS, in date, listing the
  certificate in `signing.p12`, and covering `com.maoniva.notebook` exactly, or else by the team's wildcard.
  When the profile expires, Xcode on the Mac makes a new one (below): copy it from
  `~/Library/Developer/Xcode/UserData/Provisioning Profiles` into the signing folder.
- **Nothing secret leaves it.** `rcodesign` names the certificate in its output, so its output goes only to
  `signing.log` in the signing folder. The password is read only from its file.
- **Each checkout builds into its own `target` folder**: two source trees sharing one can give a binary of the wrong
  tree.

### Why the command serves the package itself

`livetree ios share` builds, checks, packages and serves an app the same way, but it builds with Xcode from a
workspace or project and scheme named in `.ltconf`. This app is built by cargo and bundled by `tools/bundle-ios.sh`.
Handing it to LiveTree would mean keeping an Xcode project whose only job is to call cargo and the bundling script,
a second build description that must follow every change to the first, and LiveTree's build runs as a heavy job,
which on the Mac waits without end while the owner's apps hold its memory (`docs/machines.md`). Serving the package
needs one small server and one Serve entry, and the signing and the profile stay where `tools/install-iphone.sh`
already has them.

### A starter library, such as the large generated library

`--library <file>` puts that library file in the bundle as `starter-library.sqlite`, and `--library large` puts the
large generated library there (240 notes, 20,152 blocks, one note of 8,200), made by this checkout's
`generate-library`, so it is always of the version the build reads:

```sh
tools/share-iphone.sh --library large
```

It takes the option on Linux and on the Mac alike; on the Mac, `generate-library` is built there for the Mac.

When the app starts and its data folder holds no library, it copies the starter library there and opens it. A
library already in place is never touched, so **the phone gets the starter only when this app is not installed
yet**: to try it on a phone that has the app, touch and hold the app on the Home Screen, Remove App, Delete App
(which deletes its library), and then install from the link. The install page says so, and names the starter library
with its counts of notes and blocks. The command refuses a file that is not a library or is of another version than
the build reads. A build made without `--library` carries no starter, and a fresh install opens a new library with a
first note. `tools/bundle-ios.sh` and `tools/bundle-ios-linux.sh` take the same file as `--starter-library <file>`.

### What the phone shows, by the library on it

An install from a link cannot copy a library file into the app's container, as `tools/install-iphone.sh` does, but
it can carry a starter library (above). What the app opens is the file already in its own data folder,
`Library/Application Support/com.maoniva.notebook/library.sqlite`, which `NotebookApp` opens through storage while the window opens (`docs/design/storage.md`, the
version table). The four cases, as the code behaves on every host and as tried with the Linux program:

| On the phone before installing | What the app shows | What the owner does |
|---|---|---|
| This app not installed | The build's starter library, copied into the app's data folder; without one, a new library is made there, with a notebook and one empty note to write in | Nothing: read and write |
| This app with a library of the version the build reads | That library, as it was | Nothing: read and write |
| This app with a library of an older version, from version 4 on | That library, upgraded in place after a copy named with its old version is kept beside it (`docs/design/storage.md`, "Upgrading a file") | Nothing: read and write |
| This app with a library of version 3 or older, or newer than the build reads, such as the large generated library of Phase 0 | A blank page. Storage refuses the file, the app shows no notebook and says nothing, and the file is left untouched | Touch and hold the app on the Home Screen, Remove App, Delete App (which deletes its library), and install from the link again; or, with the phone connected, `tools/install-iphone.sh --replace-library` with a library of the right version |

The install page says this, with the library file version the build reads. Telling the person why a library was
refused is not built (`docs/not-yet.md`).

## The measuring build

The measuring build is a tool that is kept: the program `notebook-ios-measuring`, the app with the measuring screen
of the test-only crate `notebook-measuring-build` over it, which measures its own frames on the phone or in the simulator,
through the iOS host's frame watcher, and posts the numbers to a listener. The app that ships holds none of it
(ADR 0016). It installs as
`com.maoniva.notebook.measuring`, beside the app and never over it, named "Measuring" on the Home Screen, and it
carries the large generated library as its starter library. Its data folder is in its own container, and it takes no library file named, so
it opens only that library and never the app's. It syncs nothing.

It opens on a screen with two buttons. **Run by itself** pans the strip of sidebars each way with two display links,
scrolls the notebook view and the note list, types a line in the middle of the notebook view and deletes it, and then
shows Skia's test draw: a full redraw of three kept frames, drawn by the host in place of the app's frames. **Run by hand** asks for five steps, each named at the top of the
screen. Each part is posted as it ends and the whole pass at the end, with the phone, its system version, low power
mode and thermal state, the arrangement for a first use and the time from the program starting to its first frame.
When the post fails, the screen says so and offers Send again and Copy the numbers.

On the iPhone, on Linux:

```sh
tools/iphone-measuring.sh listen   # the listener, on this machine's tailnet address, port 47490
tools/iphone-measuring.sh share    # the link to install the measuring build from
tools/iphone-measuring.sh status   # what it has stored, in /var/tmp/notebook-rust/iphone-measuring/
```

The phone asks once for access to the local network, which the post needs. In the simulator, on the Mac,
`tools/measuring-simulator.sh` runs it three times by itself and holds each run to the simulator's frame budgets
(`docs/tasks.md`).

The measuring build shared to the phone and `tools/layer-scenarios-simulator.sh`'s have the feature `layer-switches`
(`docs/architecture.md`, rule 31): their program takes the switches of frame layers as its arguments, such as
`--layers-on panes`, and with `NOTEBOOK_MEASURING_LAYER_SCENARIOS` set the pass that drives itself is over the scenarios
of frame layers in place of the pass above.

## By hand

- The iPhone must be paired with the Mac, with Developer Mode on, and unlocked for `devicectl` to launch the app.
  The first time an app signed by this developer is launched, iOS may ask to trust the developer: Settings, General,
  VPN & Device Management, the developer's name, Trust.
- An install from a link needs the same: the phone in the profile, and Developer Mode on, since the build is signed
  for development.
- A development profile lasts a year. When Xcode's team profile has expired, opening any iOS project in Xcode with
  the team signed in makes a new one.

## Checking the key store on the iPhone

With the phone connected to the Mac and the app installed by `tools/install-iphone.sh`, this launches the app's key
store check instead of the notebook (`docs/design/sync.md`, "The host's key store"):

```
xcrun devicectl device process launch --device <device> --terminate-existing --console \
  --environment-variables '{"NOTEBOOK_KEY_STORE_CHECK": "1"}' com.maoniva.notebook
```

It writes a throwaway key of 17 bytes as the account `key-store-check` of the test store
`com.maoniva.notebook.test-library-key`, which no library uses, so the owner's library key is never touched;
writes it again with other bytes; reads it back; deletes it; and reads again. Each call and its answer goes to the
console, without the key's bytes, and the last line says `key store check passed` or `failed`. The item syncs while
it lives, so another device may see it for a moment; the delete removes it from every device.

## Deploying the sync Worker

The sync Worker in `services/sync` runs on the owner's Cloudflare account, on the free plan
(`docs/research/cloudflare-free-plan.md`). On Linux, from the checkout that builds the apps:

```sh
tools/deploy-sync-worker.sh
```

It is a wizard of seven stages, and the first three are the owner's alone, since they need the owner's email and
browser. The account, the subdomain and the token were made on 22 November 2026, so a run now skips them.

1. **Owner: a Cloudflare account**, with its email confirmed. Workers Free is the default; choose nothing paid.
2. **Owner: the `workers.dev` subdomain**, in Workers & Pages, "Your subdomain". The Worker's address is
   `notebook-sync.<subdomain>.workers.dev`, from `name` in `services/sync/wrangler.toml`.
3. **Owner: an API token**: Account API tokens, Create Token, the "Edit Cloudflare Workers" policy, scoped to the one
   account; and the account id. The wizard keeps both in `~/.config/notebook-rust-cloudflare/.env`, at mode 0600 in a
   folder at mode 0700, as `CLOUDFLARE_API_TOKEN` and `CLOUDFLARE_ACCOUNT_ID`, the names wrangler reads. When that
   file is there it asks for nothing, and when it lacks either line it stops and leaves the file alone. The token is
   never in the repository, a commit or a log, and the wizard never prints it.
4. `wrangler whoami`, after installing the Worker's locked packages. A refused token stops the wizard.
5. `wrangler deploy` from `services/sync`, after a yes. The first deploy applies migration `v1`; a later one
   replaces the code and keeps every library. The address is the one the deploy names.
6. `GET <address>/health`, sent as `NotebookRust/setup (sync)` because `workers.dev` refuses some default agents
   with error 1010, until it answers `{"ok":true}` (up to a minute).
7. The address is written to `config/sync-server` in this checkout. Git ignores it.

The Worker has no secrets, so nothing is put with `wrangler secret put`. Running the wizard again deploys again.

### How a build gets the address

Each program is built with no server address and syncs nothing, so the shipped program has none until the owner
runs the wizard and asks for a build with it (`docs/design/sync.md`, the protocol):

- A build asked for the address builds in the one in `config/sync-server`, with `--with-sync-server`:
  `tools/mac-app-linux.sh build --with-sync-server` for the Mac, `tools/share-iphone.sh --with-sync-server` for the
  iPhone, and `tools/build-apple-linux.sh --with-sync-server ios|macos` beneath both. Without it a build has no
  address, whatever the environment holds, so the owner's real library on the Mac is first synced only when the
  owner says so. The bundle and install scripts build nothing: they take a binary already built, with or without
  the address.
- A developer build reads `NOTEBOOK_SYNC_SERVER` first, such as `http://127.0.0.1:8787` for the Worker that
  `livetree task sync-worker-dev` starts, and syncs with it through the test key stores
  (`com.maoniva.notebook.test-library-key` and `…test-device-key`), never the app's, so a developer's run never
  touches the person's real library key (`docs/design/sync.md`, "The host's key store").
- The option reads the file's first line in `tools/built-in-sync-server.sh` and hands it to the build as
  `NOTEBOOK_BUILT_IN_SYNC_SERVER`, which `notebook-sync-net` builds in. It refuses a missing file or one with no
  `http://` or `https://` address, and never prints the address. `NOTEBOOK_SYNC_SERVER` is read at launch, and only
  by a debug build.
- A program with an address joins on its own: it reads the library keys in its key store, joins the oldest, or
  starts a library at once when there is none and writes its key there. On the Mac and the iPhone that is iCloud
  Keychain, so a program with the address built in syncs the library it opens with the person's real library key. On
  Linux the key is a file in the data folder, `library-keys/` with the address built in and `test-library-keys/`
  with one from `NOTEBOOK_SYNC_SERVER`; `tools/sync-library-key.py` copies one to another data folder under
  `/var/tmp`, so a second program there joins the first one's library.

`livetree task deploy-sync-worker-test` runs the wizard end to end with no account, against a stand-in wrangler that
starts the real Worker locally, and checks every step but the three that are the owner's.

## Checking sync on the Mac and the iPhone

Sync is checked on the two devices with test programs beside the apps, never with the app the owner uses or the
owner's library: each is bundled as `com.maoniva.notebook.scenarios`, syncs through the test key stores, which
iCloud Keychain carries between the two in the keychain access group of `com.maoniva.notebook.test`, and opens a
generated library, on the Mac under `/var/tmp/notebook-rust/` and on the iPhone in its own container. On Linux, from
the checkout of the branch, with the address in `config/sync-server`:

```sh
livetree task --heavy -- tools/build-apple-linux.sh --debug macos
tools/bundle-mac-linux.sh --identifier com.maoniva.notebook.scenarios \
    target/aarch64-apple-darwin/debug/notebook-desktop "/var/tmp/notebook-rust/sync-check-mac/Notebook Rust Scenarios.app"
livetree task --heavy -- tools/build-apple-linux.sh macos notebook-test-support/read-sync-library
livetree task --heavy -- tools/build-apple-linux.sh ios notebook-ios-scenarios
tools/bundle-ios-linux.sh --build-number $(( $(date +%s) / 60 )) --identifier com.maoniva.notebook.scenarios \
    target/aarch64-apple-ios/release/notebook-ios-scenarios /var/tmp/notebook-rust/iphone-bundle/NotebookRustScenarios.app
target/release/generate-library small --path /var/tmp/notebook-rust/sync-check-mac/library.sqlite
target/release/generate-library notebooks --path /var/tmp/notebook-rust/sync-check-mac/iphone-library.sqlite
```

Then copy that folder, `target/aarch64-apple-darwin/release/read-sync-library`, `tools/sync-check-mac.sh`,
`tools/sync-check-iphone.sh`, `tools/mac-agent-display.sh`,
`tools/in-login-session.sh`, `tools/mac-env.sh`, `tools/protected-data-folders.sh` and
`tools/protected-data-folders.txt` to `/var/tmp/notebook-rust/sync-check-mac/` on the Mac, side by
side, so the folder runs on its own from an `ssh` shell (`mac-env.sh` finds `livetree`, with no checkout beside it), install the iPhone bundle with
`xcrun devicectl device install app`, which puts it beside the app, copy the large generated library with its
viewport anchor at block 4,100 of note 121 into its container as
`Library/Application Support/com.maoniva.notebook/slice-writing.sqlite`, and on the Mac:

- `NOTEBOOK_SYNC_SERVER=<address> ./sync-check-mac.sh "$PWD/Notebook Rust Scenarios.app" "$PWD/library.sqlite" 60
  "$PWD/frames.log"` runs the Mac's test program for 60 seconds in the owner's login session, on the display marked
  for agents, and says what its library file holds of sync. Its frame log writes each sync status the engine tells.
- `NOTEBOOK_SYNC_SERVER=<address> nohup ./sync-check-iphone.sh "$PWD" 180 90 > sync-check-iphone.log 2>&1 &` waits
  up to 180 minutes for the phone to be unlocked, measures slice writing on it three times, then syncs the two test
  programs for 90 seconds and says how long the phone's notebooks took to reach the Mac's library file and whether the
  phone holds the Mac's notebook, read from the phone's library file copied back with its `-wal` and `-shm` files.
  It fails with a line of its own when the Mac's test program does not start or ends early (see `mac-run.log`), and
  when the scenarios app is not installed on the phone.

The iPhone's figures from #164, six runs of writing a remote change on an iPhone 13 mini, are
recorded in issue #266, not in the repository.

What only a hand can check, which the owner does with both test programs open on the same test library: an agent
cannot type on the iPhone, and the Mac's test program, opened from an agent's session, takes no key from it.

1. On the Mac, open `/var/tmp/notebook-rust/sync-check-mac/Notebook Rust Scenarios.app` from a Terminal with
   `NOTEBOOK_SYNC_SERVER=$(cat <address file>) "/var/tmp/notebook-rust/sync-check-mac/Notebook Rust
   Scenarios.app/Contents/MacOS/notebook-desktop" /var/tmp/notebook-rust/sync-check-mac/library.sqlite`, and on the
   iPhone the app named Notebook Rust whose identifier is `com.maoniva.notebook.scenarios`, launched from the Mac
   with `xcrun devicectl device process launch --device <device> --environment-variables
   '{"NOTEBOOK_SYNC_SERVER": "<address>"}' com.maoniva.notebook.scenarios`, since its icon opens it without an address.
2. Type a word into a note on the iPhone: within a few seconds the Mac shows it in the same note. Type a word on the
   Mac: within a few seconds the iPhone shows it.
3. Type into the same block on both at once, a few words each: a few seconds after the last word, both show the block
   the same, with both texts kept.
4. Put the iPhone in the background for a minute, type on the Mac, and bring the iPhone back: the word is there
   within a few seconds of its return.
5. Turn on Airplane Mode on the iPhone and type there; turn it off: the word reaches the Mac within a few seconds.
6. Scroll and type on the iPhone while the Mac pushes a large change, such as a pasted note of a few thousand lines:
   typing and scrolling stay as smooth as without it.

Afterwards, delete the test bundle from the iPhone (touch and hold, Remove App, Delete App), which deletes its
library, and remove `/var/tmp/notebook-rust/sync-check-mac/` on the Mac.
