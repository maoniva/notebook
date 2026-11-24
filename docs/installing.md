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
| Signing | ad hoc, by `codesign` on the Mac or `rcodesign` on Linux | Apple Development, with the Xcode-managed profile in `~/Library/Developer/Xcode/UserData/Provisioning Profiles` that covers `com.maoniva.notebook` (the team's wildcard profile if there is no exact one) and lists the phone |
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
  (both write it with `tools/mac-info-plist.py`) and the icon compiled on the Mac, and signs it ad hoc with
  `rcodesign`. Linux checks that the signature is ad hoc, names `com.maoniva.notebook` and seals the
  `Info.plist` and the resources; `rcodesign verify` itself fails on any ad hoc signature, so the full check is the
  Mac's. A first build takes a few minutes, and one after a small change a few seconds.
- **`install <library>`** copies the bundle, with the library file and the tools it runs there, into
  `/var/tmp/notebook-rust/mac-app-from-linux/` on the Mac, replacing an earlier copy, and runs `tools/install-mac.sh`
  on it. That refuses while the installed app is running and keeps a library already in place; `--replace-library`
  replaces it. Then the Mac's `codesign --verify --strict` must accept the installed bundle, and its binary's
  checksum must be the one Linux built.
- **`copy`** only copies the bundle into that folder and checks it there, and **`first-frame <library>`** copies it
  and opens its program once on a copy of the library on the display marked for agents, queueing for the lease. It
  fails unless the window is on that display and the frame log, kept in that folder, says a frame was presented.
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

A build of the iPhone app that measures its own drawing on the phone and posts the numbers to Linux, for the frame
layers map (#279). It is `notebook-ios` built with the cargo feature `measuring`, bundled as
`com.maoniva.notebook.measuring` and named "Measuring", so it installs beside the app, in a container of its own, and
opens only the large generated library it carries. The app built without the feature holds none of it. The branch
`measure/iphone-drawing` holds it and is not merged.

```sh
tools/iphone-measuring.sh listen
tools/iphone-measuring.sh share
```

- **`listen`** starts `tools/iphone-measuring-listener.py` as the systemd user unit `notebook-rust-iphone-measuring`,
  on this machine's tailnet address, port 47490, over plain HTTP. Each post is written to
  `/var/tmp/notebook-rust/iphone-measuring/<UTC time>-<run>-<pass>-<part>.json`. `stop` stops it, `status` lists what
  it stored. It does not come back after a restart.
- **`share`** runs `tools/share-iphone.sh --measuring <listener>`: the build is told the listener's address as it is
  compiled, and is shared from a folder (`/var/tmp/notebook-rust/share-iphone-measuring/`), a Serve port (47444 to
  `127.0.0.1:47481`) and a unit (`notebook-rust-share-iphone-measuring`) of its own, so the app's shared build stays
  shared. `share --stop` takes it down and `share --status` prints its link again.
- **On the phone**, with Tailscale connected: open the link in Safari, Install, open Measuring. The first screen
  says when Low Power Mode is on and asks for it to be turned off; a pass runs either way and records which it was.
  **Run by itself** feeds the app the strip's pans and scrolls from a display link, then shows its test modes, each
  named at the top of the screen while it runs, posts each part as it ends and the whole at the end, in about three
  minutes. **Run by hand** has four steps, named at the top of the screen, each its own section: the strip's pans to
  the notes sidebar, its pans to the info sidebar, scrolling the notebook view and scrolling the note list. Next ends
  a step and Done the last. The screen then says whether the numbers were sent, and Copy the numbers puts the whole
  post on the pasteboard.
- **The test modes**, 300 frames each, and each again waiting for the graphics card before presenting. A full redraw
  shows the notes sidebar, the notebook view and the info sidebar for 100 frames each; a composing mode slides the
  three side by side, as the strip does.
  - *Full redraw of the app area with nothing kept*: the renderer draws a kept frame's display lists whole.
  - *Composing 3 kept full-screen textures at moving offsets*: the renderer draws the textures as images of its scene.
  - *Plain pass of our own*: the same textures as one textured rectangle each, in one render pass of a pipeline of
    ours, with none of the renderer's scene.
  - *Platform layers*: three `CAMetalLayer`s, each drawn once, then only their frames set at each refresh, inside a
    transaction with its actions off, in the layout pass. Nothing is drawn or presented. The time recorded is the
    main thread's; the graphics card's time is the system's compositor's and is not ours to read.
  - *Skia*: the same full redraw and the same composing with Skia's Ganesh engine on Metal, onto the same
    `CAMetalLayer`. Skia is given the Metal device and queue the graphics library draws with, takes the layer's next
    drawable itself, and presents it as the graphics library does with the transaction. The layer's textures are let
    be read as well as drawn onto while Skia draws, as Skia's own example sets a layer up. Glyphs are drawn by their
    ids at their places from the font's own bytes, by Core Text's rasteriser, so they are close to vello's and not
    equal; the post holds how many glyphs each kept frame has and how many Skia drew.
- **What a post holds**: the device's model, system version, screen and highest refresh rate; whether Low Power Mode
  was on and the thermal state as the pass began; footprints; and for each section every frame's parts in
  milliseconds (the app's events, the display list, the wait for the layer's texture, the scene, `render`, submitting
  and presenting, the whole layout pass, the graphics card), what asked for the frame, each touch's time, and a
  summary. Numbers and labels only.
- **Every refresh**: a section holds each call of the pass's display link, in the pass by hand too, with its time,
  the refresh's length, whether a layout pass wanted a frame that differs from the one on screen, and whether a frame
  was presented. The summary counts the ticks at which a frame was wanted and none was presented, the ticks at which
  none was wanted, and the refreshes between two ticks at which the link was not called at all, which is the main
  thread too busy to take the call. A frame presented late by the graphics card is not seen by either count.
- **The graphics card's time**, in every section (`graphics_card_finished_after_submit_ms`): straight after a frame's
  commands are submitted, an empty command buffer of our own is committed on the same Metal queue, and Metal calls
  its completed handler once the commands before it have finished. The time between is how long the graphics card
  took to finish the frame, with its wait in the queue, and with nothing on the main thread waiting for it. It is not
  Metal's `GPUStartTime` and `GPUEndTime`: the graphics library gives no command buffer of a frame it encoded. The
  sections that wait for the graphics card record both this and the wait, so one run shows whether they agree.

## By hand

- The iPhone must be paired with the Mac, with Developer Mode on, and unlocked for `devicectl` to launch the app.
  The first time an app signed by this developer is launched, iOS may ask to trust the developer: Settings, General,
  VPN & Device Management, the developer's name, Trust.
- An install from a link needs the same: the phone in the profile, and Developer Mode on, since the build is signed
  for development.
- A development profile lasts a year. When Xcode's team profile has expired, opening any iOS project in Xcode with
  the team signed in makes a new one.
