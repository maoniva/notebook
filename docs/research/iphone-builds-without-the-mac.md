# iPhone builds without the Mac building them

Ticket #81, 19 November 2026. The owner asked whether the iPhone app could be built and installed without the Mac
doing the build. An iPhone that is not jailbroken runs only machine code signed with an Apple-issued certificate
([App code signing process][apple-signing]). So unlike React Native's JavaScript, every Rust change is a new build
that has to be signed and installed. There are two paths to doing that without the Mac.

## Path 1: build, sign and serve on Linux

Linux does everything, using a copy of the iOS SDK from the Mac and the owner's development key.

- **Build: tried, works.** With the iOS SDK copied from Xcode on the Mac, `clang` for the bundled SQLite and the
  `rust-lld` that ships with Rust, Linux built and linked the real `notebook-ios` for `aarch64-apple-ios`. That
  took 40 s, and 5 s after a one-line change. It loads only the iPhone's system frameworks.
- **Sign: not tried yet.** [`rcodesign`][rcodesign] signs iPhone apps on Linux. It needs the owner's development
  certificate and key, exported once from the Mac's keychain. macOS asks the owner in person to approve that
  export, so it waits until the owner is at the Mac. A password file for the export waits in the Mac's temporary
  folder. It is to be deleted right after the export, or at once if the owner decides against exporting.
- **Install: not tried yet.** Linux serves an install link over Tailscale, the same way `tools/share-iphone.sh`
  does from the Mac.
- **Per build:** an agent builds, signs and serves; the owner taps the link. About a minute.
- **Until the key is on Linux:** a binary built on Linux can go through `tools/share-iphone.sh --binary` on the
  Mac, which signs and serves it in seconds, with no build there.

**Apple's terms.** The Apple Developer Program License Agreement, section 2.6: "You agree not to install, use or
run the Apple SDKs on any non-Apple-branded computer" ([agreement][dpla]). The Xcode and Apple SDKs Agreement,
section 2.7, says the same ([Xcode licence][xcode-sla]). The owner chose to go ahead anyway, as a proof of concept
for personal use on their own machine. The key and the SDK are kept outside the repository.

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
