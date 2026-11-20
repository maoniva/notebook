# iPhone builds without the Mac building them

Research for ticket #81, done on 19 November 2026 on the Linux machine, with only reading on the Mac. The owner
asked: "is there some way to have rust code be updated but leave the native code as is so we don't need to rebuild
on Mac?", and later asked whether this could work the way React Native updates its JavaScript, and whether a cloud
build like EAS Build is the only way.

## The answer

**React Native's trick works only for code the app interprets, never for new machine code.** A React Native
development build keeps its native part fixed and loads new JavaScript, which its engine interprets. An iPhone that
is not jailbroken runs no machine code unless it is signed with an Apple-issued certificate. A new build of our Rust
program is new machine code, so it has to be signed and installed again, every time.

So there are two kinds of answer:

1. **Do what React Native does.** Split the app in two. A native shell is built and signed on the Mac once and
   rarely changes: the host, the drawing on the graphics card, SQLite, and a WebAssembly interpreter. Everything
   above the host contract is compiled on Linux to WebAssembly, and the shell loads it over Tailscale each time it
   starts. Apple's licence allows downloaded interpreted code in an app, on conditions quoted below. Nobody has
   built this, and it changes the architecture. The shared code already builds for WebAssembly on Linux: tried
   below, in about 10 seconds after a one-line change.
2. **Keep shipping native builds, with the Mac doing less or nothing.** A cloud build is one way, and Apple's own
   Xcode Cloud is free for 25 hours a month and keeps the signing key at Apple. The other way is for Linux to
   compile and the Mac only link and sign, which takes seconds. Linux can compile all of our Rust for the iPhone
   (tried below). Two things stop it doing the rest. Linking needs Apple's iOS SDK, and Apple's licence says not to
   run the SDKs on a computer Apple did not make. Signing needs the owner's key, which is in the Mac's keychain.

The ranked routes are at the end.

## What iOS lets a development build load after it is installed

Read, not tried on a phone:

- **New machine code, fetched or replaced: no.** Apple's security guide says that iOS requires "that all
  executable code be signed using an Apple-issued certificate", and that this "helps prevent third-party apps from
  loading unsigned code resources or using self-modifying code" ([App code signing process][apple-signing]).
- **A replaced dynamic library: only if it is signed again, by the same team.** The same page says: "A program may
  link against any platform library that ships with the system or any library with the same team identifier in its
  code signature as the main executable." So swapping a library in place of the executable saves the reinstall but
  not the signing. That leaves the same problem as a whole build, with more parts to go wrong.
- **Code compiled on the phone (JIT): no, for practical purposes.** Since the iOS 18.4 betas, and again in iOS 26,
  an app can no longer make its own memory executable, even with the `get-task-allow` entitlement that a
  development build carries. Flutter's hot reload on a real iPhone broke because of this. It works again only by
  having a debugger attached through Xcode make the memory writes ([flutter/flutter#163984][flutter-jit]). That
  needs a debugger connection to the phone, which is what we are trying to avoid.
- **An interpreter running code it downloads: yes, technically and under the licence.** Interpreted code is data
  to iOS, so signing does not cover it. The Apple Developer Program License Agreement, section 3.3.1 B, says:
  "Except as set forth in the next paragraph, an Application may not download or install executable code.
  Interpreted code may be downloaded to an Application but only so long as such code: (a) does not change the
  primary purpose of the Application by providing features or functionality that are inconsistent with the intended
  and advertised purpose of the Application (b) does not bypass signing, sandbox, or other security features of
  the OS; and (c) for Applications distributed on the App Store, does not create a store or storefront for other
  Applications." ([agreement][dpla]). A development shell that loads the next version of the same notebook app meets
  (a) and (b), and (c) is about the App Store. This is the route React Native takes.

## Can Linux build the iPhone program

Tried, in a scratch copy at `/var/tmp/notebook-rust/ticket-81/` with its own `CARGO_TARGET_DIR`, all through
`livetree task`. The repository's pinned toolchain (Rust 1.99.0) already lists the target `aarch64-apple-ios`.

| Trial | What was given | Where it stopped |
|---|---|---|
| 1 | the repository as it is | SQLite's build script: `failed to find tool "xcrun"`, and no `clang` |
| 2 | `clang` 21 from Ubuntu, `SDKROOT` set to an empty folder | SQLite's C: `'stdio.h' file not found`. The C headers come from the iOS SDK |
| 3 | the scratch copy with `bundled` taken off `rusqlite` so it uses the iPhone's own SQLite, and Rust's own `rust-lld` as the linker | **every Rust crate compiled**; the link stopped on what only the SDK holds: `library not found for -lSystem`, `-lobjc`, `-liconv`, `-lsqlite3`, `framework not found` for `UIKit`, `QuartzCore`, `CoreGraphics`, `Metal`, `Foundation`, `CoreFoundation` |
| 4 | trial 3 after a one-line change in `notebook-app` | 5.7 s from the change back to the link step |
| 5 | an attempt to merge everything into one object on Linux, so that the Mac would link only that | `rust-lld` for Apple has no relocatable (`-r`) link; the Mac would need the 156 separate inputs, 260 MB in all, of which only the changed crates differ from one build to the next |
| 6 | `notebook-app` for `wasm32-unknown-unknown` | builds: 59 s cold, 10 s after a one-line change |

So the compiler is not the obstacle. Linking needs only the SDK's stub files (`.tbd` files, which list what each
system library exports) and the C headers if SQLite stays bundled. On the Mac the iOS 26.5 SDK in Xcode 26.6 holds
both, including `usr/lib/libsqlite3.tbd`. Nothing was copied off it.

**What Apple's licence says about the SDK off a Mac.** The Apple Developer Program License Agreement, section 2.6:
"You agree not to install, use or run the Apple SDKs on any non-Apple-branded computer, and not to install, use or
run iOS, iPadOS, macOS, tvOS, visionOS, watchOS, and Provisioning Profiles on or in connection with devices other
than Apple-branded products, or to enable others to do so." ([agreement][dpla]). The Xcode and Apple SDKs Agreement,
section 2.7: "You agree not to, install, use or run the Apple Software or Apple Services on any non-Apple-branded
computer or device, or to enable others to do so", and in its section on copies, "You are expressly prohibited from
separately using the Apple SDKs or attempting to run any part of the Apple Software on non-Apple-branded hardware"
([Xcode licence][xcode-sla]). A link on Linux needs the SDK there, either copied
from the Mac or downloaded from a third party, and that is the case the words name. Whether to do it is the owner's
decision. This research did neither.

**Ways around the SDK that are not worth taking.** One is to write our own stub files listing the few hundred
symbols we use. That is a copy of the SDK's contents in all but name, it is fragile, and it is not tested by
anyone. The other is to ship the link inputs to the Mac and link there (trial 5). That works within the licence,
but it still needs the Mac.

**What SQLite costs.** With `bundled`, the C source needs the SDK's headers wherever it is compiled. With the
iPhone's own SQLite, there is no C to compile at all, and the app links `libsqlite3` from the system. That is a
product choice (which SQLite version, and its options) and not a decision for this research.
`docs/research/apple-check-from-linux.md` already suggested it.

## Signing

Read, and the Mac inspected without exporting anything:

- The Mac holds one valid signing identity, of team `9T25Z2B8GZ`. Its development profiles include the team's
  wildcard profile, which covers `com.avinoam.notebook-rust`, lists 6 devices and runs to 22 August 2027.
- **Signing on Linux** works with `rcodesign` (the `apple-codesign` crate): "All functionality is implemented in
  pure Rust and doesn't require any 3rd party or proprietary software nor do we require running on Apple
  platforms", and it signs `.app` bundles ([apple-codesign README][rcodesign]). It needs the certificate and its
  private key as a file. That is an export from the Mac's keychain, which needs the owner's say. Section 5.1 of the
  agreement makes the owner "solely responsible for preventing any unauthorized person or organization from having
  access to Your Apple Certificates and keys", and says the owner "will not provide or transfer Apple Certificates
  or keys ... to any third party (except for a Service Provider who is using them on Your behalf ...)"
  ([agreement][dpla]). A key on the owner's own Linux machine is not a transfer to a third party. A key given to
  GitHub as a secret falls under the Service Provider clause.
- **Signing on the Mac a program built elsewhere** is what `tools/bundle-ios.sh --device` already does with a
  binary from any source. It takes seconds, needs the owner logged in at the Mac (`tools/in-login-session.sh`), and
  needs no build there.
- **A bundle made once and reused with only its executable replaced:** yes. The bundle is the executable,
  `Info.plist`, the compiled icon and `embedded.mobileprovision` (`tools/bundle-ios.sh`), and none of them except
  the executable changes from build to build. The signature covers the executable, so the bundle has to be signed
  again after each swap. Whoever signs can keep the rest of the bundle from the first time.

## Getting a build onto the phone with no Mac

- **A link served from Linux over Tailscale: possible.** The phone (`iphone-13-mini`) is on the tailnet and was
  online today. Linux already runs `tailscale serve` for something else, at `https://<this machine>.ts.net:10443`
  (another program's, left as it is). Apple's deployment guide asks for a manifest and an `.ipa` "downloaded from a
  website whose address begins with HTTPS" with a certificate "trusted by iOS" ([Apple deployment
  guide][apple-ota]). Tailscale Serve uses publicly trusted certificates, which is Tailscale's claim and was not
  checked here. Apple's guide is written for in-house apps, and ticket #80 is finding out whether the same link
  works with the development profile. Whatever #80 serves from the Mac,
  Linux could serve the same files: the install page, the manifest and the `.ipa` are static files. A build made or
  signed on Linux reaches #80's tool simply by being the `.ipa` it serves.
- **Installing straight from Linux: possible, untried.** `pymobiledevice3` installs apps from Linux, and for
  iOS 17.4 and later it does so "the same on macOS, Windows and Linux" ([pymobiledevice3][pmd3]). The phone has to
  trust the Linux machine first, which means plugging it in there once. Over Wi-Fi it then needs the phone and the
  machine on the same network. A link needs neither, so it ranks below a link.

## Cloud builds

EAS Build is made for Expo and React Native projects and was not looked at further. Two services build any iOS
project on Apple hardware:

- **Xcode Cloud.** "Apple Developer Program membership includes 25 compute hours per month" ([Xcode
  Cloud][xcode-cloud]). It signs with the team's credentials, which stay at Apple, and hands builds to TestFlight,
  which installs them on the phone. It builds an Xcode project, so we would need a thin one whose build runs cargo
  and our bundling, and a script that installs Rust on each run. Apple also has to be given access to the private
  repository. Nobody has tried any of this.
- **GitHub Actions on macOS.** The repository is private. GitHub Free includes "$12 USD" of compute a month, and a
  macOS runner costs "$0.062" a minute ([GitHub billing][gha]), which is about 190 macOS minutes a month. Use beyond
  that is paid, so it is free only for a modest number of builds. It needs the certificate, the key and the profile
  as repository secrets, which means exporting them.

## The routes that work, ranked

The times are estimates, except where they say they were measured.

### 1. A React-Native-style development shell (best loop, needs building first)

- **The owner, once:** agrees to the design: a development-only shell with a WebAssembly interpreter (for example
  `wasmi`, a pure interpreter) under the host contract. That needs a design note and a decision record (ADR 0006
  owns the host contract), and its build is a ticket or two of work. After that, one install of the shell from the
  Mac. A new shell is needed only when the host or the contract changes.
- **An agent, per build:** `cargo build --target wasm32-unknown-unknown` on Linux, and publish the module over
  Tailscale Serve from Linux. The phone loads it the next time the app starts, or on a reload gesture.
- **One round:** about 10 s to build (measured for `notebook-app` in trial 6), then a reopen. Under a minute.
- **The catches:** interpreted code is much slower than native. How much slower has not been measured here, so the
  speed budgets would not apply to this shell, and release builds stay native. Each frame would cross between the
  shell and the module. Which side the storage thread's queries run on is a design question. Any change to what
  the host does natively still needs a Mac build of the shell.

### 2. Xcode Cloud and TestFlight (no Mac of the owner's, no key leaves Apple)

- **The owner, once:** creates the app record for `com.avinoam.notebook-rust` in App Store Connect, connects the
  repository to Xcode Cloud, which gives Apple access to it, and approves a thin Xcode project whose build runs
  cargo.
- **An agent, per build:** pushes a branch, which starts a workflow. The build is uploaded to TestFlight, and the
  phone updates through the TestFlight app.
- **One round:** a cold Rust build on each run, plus TestFlight's processing. Probably 20 to 40 minutes. Up to
  25 hours a month free.

### 3. GitHub Actions on macOS, served by Linux (no Mac, but the key leaves it)

- **The owner, once:** agrees to export the development certificate, key and profile into repository secrets
  (agreement section 5.1, Service Provider). A workflow builds, bundles and signs.
- **An agent, per build:** starts the workflow and downloads the `.ipa`, which Linux serves as #80's link.
- **One round:** about 10 to 20 minutes, within about 190 free macOS minutes a month.

### 4. Linux compiles, the Mac links and signs (Mac for seconds, not for a build)

- **The owner, once:** decides between bundled SQLite (compiled on the Mac once per SQLite version) and the
  iPhone's own. The owner stays logged in at the Mac.
- **An agent, per build:** builds on Linux with a linker wrapper that copies the link inputs to the Mac (only the
  changed crates move) and runs Apple's linker there, then `tools/bundle-ios.sh --device` through
  `tools/in-login-session.sh`, then serves the link.
- **One round:** about 6 s to compile (measured, trial 4), plus the copy, the link and the signing. Probably under
  a minute. The Mac must be on, but it leaves the Mac's build queue, which is where #80's build waited 12 minutes.

### 5. The Mac builds, as now (#80)

- **The owner, once:** nothing new.
- **An agent, per build:** #80's command on the Mac.
- **One round:** the Mac's queue (12 minutes once today), a release build (about 70 s for the desktop program,
  `docs/machines.md`), signing, and an install from the link. Several minutes at best.

### Not ranked: Linux does all of it

With the iOS SDK and the owner's key on Linux, a build would go from Linux to the phone in under a minute, with no
Mac and no cloud. The licence words in section 2.6 above are against the SDK being there. It is listed so that the
owner can see what that sentence costs. It was not done.

## What was installed, and where things are

- `clang` 21 and its dependencies from Ubuntu's archive (`sudo apt-get install clang`), to see trial 2's stop.
  `sudo apt-get remove clang clang-21 && sudo apt-get autoremove` takes them away.
- Scratch copies, logs and the build folder (1.3 GB) are in `/var/tmp/notebook-rust/ticket-81/`. Nothing was built
  or written on the Mac, and no file in the repository changed except this report and its line in `README.md`.

[apple-signing]: https://support.apple.com/guide/security/sec7c917bf14/web
[dpla]: https://developer.apple.com/support/terms/apple-developer-program-license-agreement/
[xcode-sla]: https://www.apple.com/legal/sla/docs/xcode.pdf
[flutter-jit]: https://github.com/flutter/flutter/issues/163984
[rcodesign]: https://github.com/indygreg/apple-platform-rs/tree/main/apple-codesign
[apple-ota]: https://support.apple.com/guide/deployment/depce7cefc4d/web
[pmd3]: https://github.com/doronz88/pymobiledevice3/blob/master/docs/guides/ios17-tunnels.md
[xcode-cloud]: https://developer.apple.com/xcode-cloud/
[gha]: https://docs.github.com/en/billing/concepts/product-billing/github-actions
