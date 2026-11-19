# Installing on the owner's Mac and iPhone

How the walking skeleton is installed as "Notebook Rust" (`com.avinoam.notebook-rust`) on the Mac and on the paired
iPhone, each showing the large generated library. Everything runs on the Mac, from a checkout under
`/var/tmp/notebook-rust/` made by `tools/sync-mac.sh`, with the `PATH` that `. tools/mac-env.sh` sets.

The old apps, `com.avinoam.notebook` and `com.avinoam.notebook2`, hold the owner's real notes. The scripts refuse a
bundle with any other identifier than `com.avinoam.notebook-rust`, print it before installing, and touch no other
app, data folder or container.

## Steps

```sh
livetree task --medium -- cargo build --locked --release -j 2 -p notebook-desktop -p notebook-test-support \
    --bin notebook-desktop --bin generate-library
IPHONEOS_DEPLOYMENT_TARGET=17.0 livetree task --medium -- cargo build --locked --release -j 2 -p notebook-ios \
    --target aarch64-apple-ios
target/release/generate-library large --path /var/tmp/notebook-rust/generated-libraries/large.sqlite

tools/bundle-mac.sh target/release/notebook-desktop "/var/tmp/notebook-rust/bundles/Notebook Rust.app"
tools/install-mac.sh "/var/tmp/notebook-rust/bundles/Notebook Rust.app" \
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
| The app | `/Applications/Notebook Rust.app`, or `~/Applications` when `/Applications` is not writable | installed by `xcrun devicectl device install app` |
| The library | `~/Library/Application Support/com.avinoam.notebook-rust/library.sqlite` | `Library/Application Support/com.avinoam.notebook-rust/library.sqlite` in the app's own data container, copied by `xcrun devicectl device copy to --domain-type appDataContainer --domain-identifier com.avinoam.notebook-rust` |
| Signing | ad hoc | Apple Development, with the Xcode-managed profile in `~/Library/Developer/Xcode/UserData/Provisioning Profiles` that covers `com.avinoam.notebook-rust` (the team's wildcard profile if there is no exact one) and lists the phone |
| The icon | `assets/icon/AppIcon.icon`, compiled by `actool` | the same |

Each script keeps a library already in place, so a later install keeps what the app wrote there. `--replace-library`
copies the library in again; on the iPhone it does so by removing `com.avinoam.notebook-rust` and its container
first, since `devicectl` cannot delete a file in a container.

## By hand

- The iPhone must be paired with the Mac, with Developer Mode on, and unlocked for `devicectl` to launch the app.
  The first time an app signed by this developer is launched, iOS may ask to trust the developer: Settings, General,
  VPN & Device Management, the developer's name, Trust.
- A development profile lasts a year. When Xcode's team profile has expired, opening any iOS project in Xcode with
  the team signed in makes a new one.
