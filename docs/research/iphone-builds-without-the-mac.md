# iPhone builds without the Mac building them

Research for ticket #81, done on 19 November 2026 on the Linux machine. The owner asked: "is there some way to
have rust code be updated but leave the native code as is so we don't need to rebuild on Mac?" They then asked
whether it could work the way React Native updates its JavaScript, and whether a cloud build like EAS Build is the
only way. After the first draft, the owner chose to try building and signing on Linux, for personal use, and agreed
to the iOS SDK and the signing key being copied to the Linux machine.

## The answer

**Linux can build the iPhone app itself.** With the iOS SDK copied from the Mac, the Linux machine built and linked
the real `notebook-ios`, bundled SQLite included. It took 40 s, and 5 s after a one-line change. The Mac was not
used for any of it. What is left is signing with the owner's key and serving an install link over Tailscale. The
key has to be exported from the Mac's keychain, which needs the owner at the Mac once. Once that is done, an agent
on Linux can take a change to the phone in about a minute.
Until then, a binary built on Linux can reach the phone through ticket #80's `tools/share-iphone.sh --binary`,
which signs it on the Mac in seconds, with no build there.

**Tried:** the build and the link on Linux. **Not tried:** signing, installing on the phone, and anything about
Xcode Cloud. Those wait until the owner exports the key or runs a workflow.

**React Native's trick does not carry over to native code.** An iPhone that is not jailbroken runs only machine code
signed with an Apple-issued certificate. Every Rust build is new machine code, so it has to be signed and installed
again. React Native avoids this because its JavaScript is interpreted. That route is described under "Other routes".

**If the SDK should not live on Linux,** the alternative is to compile on Linux and finish in Xcode Cloud. Linux
compiles all the Rust, which needs nothing from Apple. The cloud only links, bundles, signs and hands the build to
TestFlight. It is free for 25 hours a month, and the key never leaves Apple.

## The main route: build, sign and serve on Linux

### What was tried

All of it ran on the Linux machine through `livetree task`, in a scratch copy outside the repository with its own
`CARGO_TARGET_DIR`. No file in the repository changed.

| Step | What it took | Result |
|---|---|---|
| The iOS SDK | `iPhoneOS.sdk` from Xcode 26.6 on the Mac, streamed over `ssh` with `tar` (nothing written on the Mac) into a scratch folder outside the repository | 191 MB in 14 s |
| A C compiler for SQLite | `clang` 21 and `llvm-ar-21` from Ubuntu's archive | compiles the bundled `sqlite3.c` against the SDK's headers |
| The linker | `rust-lld`, which ships with the pinned Rust 1.99.0 | links against the SDK's stub (`.tbd`) files |
| The build | the script below | **an 8.2 MB arm64 iPhone executable in 40 s; 4.9 s after a one-line change in `notebook-app`** |
| The signing tool | [`rcodesign`][rcodesign] 0.29.0, which signs on Linux in pure Rust; the release binary from `indygreg/apple-platform-rs`, checked against its published SHA-256 | ready |
| The provisioning profile | the team's wildcard development profile, copied from the Mac to a folder in the owner's home that only the owner can read | covers `com.avinoam.notebook-rust`, names the signing certificate and the owner's iPhone, and runs to 22 August 2027 |
| The signing key | `security export` of the login keychain's identities, run in the owner's session on the Mac | **not done.** It waited 5 minutes on what was almost certainly the keychain's password prompt, with nobody at the Mac. macOS asks a person to approve exporting a private key, and an agent cannot answer that prompt |

The build, as run:

```sh
export SDKROOT=<the copied iPhoneOS SDK folder> IPHONEOS_DEPLOYMENT_TARGET=17.0
export CC_aarch64_apple_ios=clang AR_aarch64_apple_ios=llvm-ar-21
export CARGO_TARGET_AARCH64_APPLE_IOS_LINKER=$(rustc --print sysroot)/lib/rustlib/x86_64-unknown-linux-gnu/bin/rust-lld
export CARGO_TARGET_AARCH64_APPLE_IOS_RUSTFLAGS="-C linker-flavor=ld64.lld"
cargo build --locked --release -p notebook-ios --target aarch64-apple-ios
```

`llvm-objdump --macho --dylibs-used` shows that the executable loads only system libraries: UIKit, QuartzCore,
CoreGraphics, Metal, Foundation, CoreFoundation, `libSystem`, `libobjc` and `libiconv`. A Mac build links the same
set. Its build version says platform iOS, minimum 17.0, **SDK 17.0**. A Mac build records the SDK it was built with
(26.5). iOS turns on some newer UIKit behaviour only for apps built with a newer SDK, so the Linux build may behave
slightly differently. Passing the SDK version to the linker would fix this. It has not been tried.

### What is left, not tried yet

None of these steps has been tried. Each waits for the key, which waits for the owner at the Mac.


1. **The key.** At the Mac, in Terminal, the owner runs the `security export` command the agent gave them, which
   writes the login keychain's identities to a password-protected file and asks the owner to approve. The password
   is in a file in the Mac's temporary folder, readable only by the owner. The keychain holds two expired identities
   and one valid one, of team `9T25Z2B8GZ`. The agent copies the export to the folder in the owner's home that holds
   the profile, keeps only the valid identity, and deletes the export and the password file from the Mac. The other
   way is a second development certificate made for Linux: a new key on Linux, a certificate request approved on
   Apple's developer site, and a profile that names it. That keeps the Mac's key on the Mac, at the cost of a few
   steps on the website.
2. **The bundle.** `tools/bundle-ios.sh` uses the Mac's `actool`, `PlistBuddy`, `security` and `codesign`. On Linux
   the same bundle is the executable, the same `Info.plist` written as text, `embedded.mobileprovision`, and the
   compiled icon. Linux has no `actool`. The icon changes rarely, so its compiled output can be made on the Mac once
   and kept, or the first try can go without an icon.
3. **Signing.** `rcodesign sign` with the certificate and key, and the same entitlements `tools/bundle-ios.sh`
   writes (`application-identifier`, `com.apple.developer.team-identifier`, `get-task-allow`). The check is
   `codesign --verify --strict` on the Mac, on a copy of the bundle.
4. **Installing.** An `.ipa`, a manifest and an install page, served from Linux with Tailscale Serve. The phone is
   on the tailnet as `iphone-13-mini`. Ticket #80's `tools/share-iphone.sh` serves the same three files from the
   Mac through `tools/share-iphone-server.py`, so Linux can serve them the same way, on a Serve port of its own.
   Linux already serves another program's page on port 10443, which stays as it is. Each build needs a build
   number higher than the installed one, as `tools/bundle-ios.sh --build-number` gives, or iOS will not take it as
   an update.

### What one build costs

- **The owner, once:** exports the key, or approves a second certificate. Renews the profile when it runs out
  (22 August 2027), and the certificate when it does. Copies a new SDK when an iOS release needs one.
- **An agent, per build:** the `cargo build` above, `rcodesign sign`, the `.ipa`, and a fresh link.
- **One round:** about 5 s to build after a small change (measured), a few seconds to sign and package (estimated),
  then the owner taps the link in Safari and installs. About a minute from change to phone, with no Mac.

### What Apple's terms say, and what the owner decided

The Apple Developer Program License Agreement, section 2.6: "You agree not to install, use or run the Apple SDKs on
any non-Apple-branded computer, and not to install, use or run iOS, iPadOS, macOS, tvOS, visionOS, watchOS, and
Provisioning Profiles on or in connection with devices other than Apple-branded products, or to enable others to do
so." ([agreement][dpla]). The Xcode and Apple SDKs Agreement, section 2.7: "You agree not to, install, use or run
the Apple Software or Apple Services on any non-Apple-branded computer or device, or to enable others to do so"
([Xcode licence][xcode-sla]).

On the key, section 5.1 of the first agreement makes the owner "solely responsible for preventing any unauthorized
person or organization from having access to Your Apple Certificates and keys", and says the owner "will not
provide or transfer Apple Certificates or keys ... to any third party". The owner's own machine is not a third
party.

So this route goes against the words of section 2.6. It does not go against those of section 5.1. The owner read
this and chose on 19 November 2026 to go ahead, as a proof of concept for personal use on their own machine. The
decision is theirs. Apple has no technical way to stop it.

## The alternative: compile on Linux, finish in Xcode Cloud

Compiling our Rust for the iPhone needs nothing from Apple. The bindings to Apple's frameworks are plain Rust
(`docs/research/apple-check-from-linux.md`), and without the SDK the Linux build stops only at the link (trial 3
below). So the work splits cleanly:

- **Linux** compiles everything: `cargo build` for `aarch64-apple-ios`, producing one static library rather than a
  program. Its size is a guess, tens of megabytes; to be measured.
- **Xcode Cloud** links that library into the program, bundles it, signs it and uploads it to TestFlight. It needs
  a thin Xcode project and no Rust at all.

What has to be settled:

- **Getting the library to the cloud.** Xcode Cloud builds from a fresh clone of the repository and cannot reach
  the tailnet. The library would go to something it can download from, such as a GitHub release in the private
  repository, with a token in Xcode Cloud's secret environment variables. Committing it to the repository would be
  the wrong way.
- **SQLite.** Either the iPhone's own SQLite, with nothing to compile, or compiling `sqlite3.c` in the cloud step,
  which takes seconds.
- **The run has to stay matched to the commit** whose library it downloads, so that a run never links a library
  built from another commit.

What it costs:

- **The owner, once:** creates the app record for `com.avinoam.notebook-rust` in App Store Connect, connects the
  repository to Xcode Cloud (which gives Apple access to it), and approves the thin Xcode project.
- **An agent, per build:** builds the library on Linux, uploads it, and pushes, which starts the workflow. The
  phone updates from the TestFlight app.
- **Compute:** "Apple Developer Program membership includes 25 compute hours per month" ([Xcode
  Cloud][xcode-cloud]). A run that only links, bundles, signs and uploads might take 3 to 5 minutes. That is a
  guess, which one real run would settle. At that rate the free hours cover roughly 300 to 500 builds a month. If
  the cloud compiled the Rust too, it would also install Rust and build cold each time: perhaps 10 to 30 minutes a
  run, and 50 to 150 builds a month.
- **One round:** probably 10 to 20 minutes, mostly Xcode Cloud's start and TestFlight's processing. Compiling on
  Linux saves compute hours far more than it saves waiting.
- **What it keeps within Apple's terms:** the SDK stays on Apple's machines and the key stays at Apple, which
  signs with the team's cloud-managed certificate.

None of this has been tried.

## What iOS lets a development build load after it is installed

Read, not tried on a phone:

- **New machine code, fetched or replaced: no.** iOS requires "that all executable code be signed using an
  Apple-issued certificate", which "helps prevent third-party apps from loading unsigned code resources or using
  self-modifying code" ([App code signing process][apple-signing]).
- **A replaced dynamic library: only if it is signed again by the same team.** "A program may link against any
  platform library that ships with the system or any library with the same team identifier in its code signature
  as the main executable" (same page). It saves the reinstall but not the signing.
- **Code compiled on the phone (JIT): no, in practice.** Since the iOS 18.4 betas, and again in iOS 26, an app
  cannot make its own memory executable, even with the `get-task-allow` entitlement of a development build.
  Flutter's hot reload on a real iPhone works again only by having a debugger attached through Xcode do the writes
  ([flutter/flutter#163984][flutter-jit]).
- **An interpreter running code it downloads: yes.** Apple's agreement, section 3.3.1 B: "an Application may not
  download or install executable code. Interpreted code may be downloaded to an Application but only so long as
  such code: (a) does not change the primary purpose of the Application ... (b) does not bypass signing, sandbox,
  or other security features of the OS; and (c) for Applications distributed on the App Store, does not create a
  store or storefront for other Applications." ([agreement][dpla]).

## Other routes

- **A React-Native-style development shell.** A native shell is built on the Mac once: the host, the drawing,
  SQLite and a WebAssembly interpreter such as `wasmi`. Everything above the host contract is built on Linux for
  `wasm32-unknown-unknown` and loaded over Tailscale when the app starts. `notebook-app` built for WebAssembly on
  Linux in 59 s cold and 10 s after a one-line change (trial 6). The loop is as fast as the Linux route, with no
  signing per change. But it is an architecture change, needing a design note and a decision record under ADR 0006,
  and a ticket or two of work. Interpreted code is much slower, by an amount not measured here. Any native change
  still needs a Mac build of the shell. With the Linux route working, it has little left to offer.
- **Linux builds, the Mac only signs and serves: possible today, with no key export.** Linux now links the whole
  program, and ticket #80's `tools/share-iphone.sh --binary <notebook-ios binary>` signs a binary built elsewhere
  in the owner's session and serves it from the Mac, with no build there. An agent builds on Linux in about 5 s,
  copies the 8 MB binary to the Mac and runs that command. The Mac has to be on with the owner logged in, for
  seconds and not for a build. Not tried: a Linux binary has not been through `share-iphone.sh` yet. Without the
  SDK on Linux, the Mac would have to link as well, and since `rust-lld` cannot merge the objects into one (trial
  5), all 156 link inputs (260 MB) would go over. Only the changed crates differ from one build to the next.
- **GitHub Actions on macOS.** The repository is private, and GitHub Free includes "$12 USD" a month at "$0.062" a
  macOS minute ([GitHub billing][gha]), which is about 190 minutes. It needs the key as a repository secret.
- **The Mac builds, as now (ticket #80).** Several minutes a round at best. The Mac's build queue took 12 minutes
  once today.

## Earlier trials, without the SDK

These trials, run before the owner's decision, show where a build stops without the SDK:

| Trial | What was given | Where it stopped |
|---|---|---|
| 1 | the repository as it is | SQLite's build script: no `xcrun`, no `clang` |
| 2 | `clang`, with `SDKROOT` set to an empty folder | `'stdio.h' file not found` in `sqlite3.c` |
| 3 | SQLite not `bundled`, linked with `rust-lld` | **every Rust crate compiled**; the link wanted `libSystem`, `libobjc`, `libiconv`, `libsqlite3` and the frameworks, all of which only the SDK holds. 5.7 s after a one-line change |
| 5 | merging all objects into one on Linux | `rust-lld` for Apple has no relocatable (`-r`) link |
| 6 | `notebook-app` for `wasm32-unknown-unknown` | builds: 59 s cold, 10 s after a one-line change |

## Installed, copied and kept

- On Linux: `clang` 21 with `llvm-21` and their dependencies from Ubuntu's archive
  (`sudo apt-get remove clang clang-21 && sudo apt-get autoremove` takes them away), and `rcodesign` in a scratch
  folder.
- Copied from the Mac with the owner's agreement: the iOS 26.5 SDK, into a scratch folder, and the wildcard
  provisioning profile and the export's password, into a folder in the owner's home that only the owner can read.
  None of them is in the repository.
- On the Mac: the password file for the export, in its temporary folder, readable only by the owner. It stays until
  the owner runs the export, and is deleted right after it, or at once if the owner decides against exporting the
  key.
- Nothing was built on the Mac. In the repository, only this report and its line in `README.md` changed.

[apple-signing]: https://support.apple.com/guide/security/sec7c917bf14/web
[dpla]: https://developer.apple.com/support/terms/apple-developer-program-license-agreement/
[xcode-sla]: https://www.apple.com/legal/sla/docs/xcode.pdf
[flutter-jit]: https://github.com/flutter/flutter/issues/163984
[xcode-cloud]: https://developer.apple.com/xcode-cloud/
[gha]: https://docs.github.com/en/billing/concepts/product-billing/github-actions
[rcodesign]: https://github.com/indygreg/apple-platform-rs/tree/main/apple-codesign
