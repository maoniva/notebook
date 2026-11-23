# iPhone builds without the Mac building them

Ticket #81, 19 November 2026. The owner asked whether the iPhone app could be built and installed without the Mac
doing the build. An iPhone that is not jailbroken runs only machine code signed with an Apple-issued certificate
([App code signing process][apple-signing]). So unlike React Native's JavaScript, every Rust change is a new build
that has to be signed and installed. There are two paths to doing that without the Mac.

## Path 1: build, sign and serve on Linux

Linux does everything, using a copy of the iOS SDK from the Mac and the owner's development key. This is the path
taken: `tools/share-iphone.sh` does it on Linux (ticket #88, `docs/installing.md`).

- **Build: works.** With the iOS SDK copied from Xcode on the Mac, `clang` for the bundled SQLite and the
  `rust-lld` that ships with Rust, Linux builds and links the real `notebook-ios` for `aarch64-apple-ios`. It loads
  only the iPhone's system frameworks. A release build takes 53 to 82 s in a fresh target folder and about 4 s
  after a one-line change.
  - Without `-platform_version` the binary records SDK 17.0, where the Mac's build records the SDK's own version,
    26.5; iOS decides from it which older behaviours the app gets. `-C link-arg=-platform_version -C link-arg=ios
    -C link-arg=17.0 -C link-arg=26.5` gives `minos 17.0, sdk 26.5`, as on the Mac.
  - Two source trees must not share a target folder: Cargo records workspace paths relative to the workspace and
    took one tree's build as fresh for the other.
- **The icon: no Linux equivalent.** `actool` compiles `AppIcon.icon`, Icon Composer's format, into `Assets.car`,
  and nothing on Linux does. `tools/setup-apple-linux.sh` runs `actool` on the Mac once for each hash of
  `assets/icon` and keeps its output and its partial `Info.plist`.
- **Sign: works.** [`rcodesign`][rcodesign] 0.29.0 signs with the key and certificate the owner exported from the
  Mac's keychain as a `.p12`, in 0.2 s, with `--timestamp-url none` as `codesign --timestamp=none` does. It adds
  Apple's intermediate and root certificates itself. On the Mac, `codesign --verify --strict` accepts the bundle,
  and its entitlements, embedded profile and designated requirement are the same as the Mac-made bundle's. The one
  difference is the page size of the code hashes, 4 KB where `codesign` uses 16 KB; both are valid.
  - The Mac's tools each have a Linux stand-in: `openssl smime -verify -noverify -inform der` for `security cms -D`,
    `openssl pkcs12` for the keychain's identities, `zip -qry` for `ditto -c -k --keepParent`, `sha256sum` for
    `shasum -a 256`, Python's `plistlib` for `PlistBuddy`.
  - `rcodesign sign` names the certificate in its output, so the tool keeps that output in the signing folder.
- **Serve: works.** The same server and checks as on the Mac, with `tailscale serve` on Linux, where this user is
  Tailscale's operator. The server runs as a systemd user unit. A build shared from Linux came back through the
  link byte for byte, a second share took the first link down, and `--stop` left the owner's Serve entries as they
  were.
- **Install: not tried yet.** Whether iOS accepts a signature made on Linux is seen only when the owner installs
  from a link made on Linux.
- **Per build:** an agent runs `tools/share-iphone.sh`; the owner taps the link. Bundling, signing, packaging and
  the check through the link take a few seconds after the build; the build's time is mostly waiting for `livetree`.

**Apple's terms.** The Apple Developer Program License Agreement, section 2.6: "You agree not to install, use or
run the Apple SDKs on any non-Apple-branded computer" ([agreement][dpla]). The Xcode and Apple SDKs Agreement,
section 2.7, says the same ([Xcode licence][xcode-sla]). The owner chose to go ahead anyway, for personal use on their
own machine, first as a proof of concept and since 20 November 2026 as standing permission. The key and the SDK are
kept outside the repository.

## Path 2: compile on Linux, finish in Xcode Cloud

Not tried. Compiling our Rust for the iPhone needs nothing from Apple: without the SDK, the Linux build stops only
at the link. So Linux compiles the program into one static library, and Xcode Cloud links it, bundles it, signs it
with the team's certificate held at Apple, and sends it to TestFlight.

- **Once:** the owner creates the app's record in App Store Connect, connects the repository to Xcode Cloud, and
  approves a thin Xcode project. The library goes somewhere Xcode Cloud can download it from, such as a GitHub
  release in the private repository.
- **Per build:** an agent compiles on Linux, uploads the library and starts the workflow. The phone updates from
  the TestFlight app. Probably 10 to 20 minutes, mostly Xcode Cloud's start and TestFlight's processing.
- **Cost:** free. "Apple Developer Program membership includes 25 compute hours per month" ([Xcode
  Cloud][xcode-cloud]). A run that only links, signs and uploads might take 3 to 5 minutes, which would be
  roughly 300 to 500 builds a month.
- **Terms:** the SDK and the key stay with Apple.

[apple-signing]: https://support.apple.com/guide/security/sec7c917bf14/web
[dpla]: https://developer.apple.com/support/terms/apple-developer-program-license-agreement/
[xcode-sla]: https://www.apple.com/legal/sla/docs/xcode.pdf
[rcodesign]: https://github.com/indygreg/apple-platform-rs/tree/main/apple-codesign
[xcode-cloud]: https://developer.apple.com/xcode-cloud/
