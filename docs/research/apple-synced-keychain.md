# The library key in the synced keychain on Apple devices

Ticket #145, 22 November 2026. ADR 0017 lets an Apple device get the library key from the system's synced keychain,
iCloud Keychain, "where signing allows it". This report says what signing allows it, whether the Mac app and the
iPhone app have that signing today, and what the host ability would call on each. Each claim cites Apple's
documentation, a post by Apple's Developer Technical Support, or the program run on the Mac for this report.

## The answer

- **iPhone: yes, with the signing it has.** The team is in the paid Apple Developer Program, its profile allows
  the access group the item needs, and the app already claims it.
- **Mac: no, with the signing it has.** An ad hoc signature cannot reach the keychain that iCloud syncs: every write
  failed with `errSecMissingEntitlement` on the Mac. The Mac app needs the iPhone's kind of signing: the same Apple
  Development certificate, a Mac development profile for `com.maoniva.notebook`, and the entitlement naming the
  app's identifier. The team's paid membership covers that, and the certificate on Linux is already in the team's
  Mac profiles. What is missing is the profile for this app, which Xcode makes once on the Mac, and a change to
  `tools/bundle-mac-linux.sh` to embed it and sign with the `.p12`.
- **What would change the answers.** The Mac becomes yes once it is signed that way. Either becomes no if the app
  were signed by another team, or by a free personal team for longer than a week at a time (below).
- **Until the Mac is signed that way, a Mac joins by link code**, as Linux does. An iPhone that finds no key in the
  keychain also joins by link code: the item can take from seconds to an hour to arrive, and is never there when
  iCloud Keychain is off.

## What two apps need to share one synced item

- **The data protection keychain.** macOS has two keychains: the file-based one, which `SecItem` calls reach by
  default, and the data protection keychain, the iPhone's kind. "New features, like iCloud Keychain, require the
  data protection keychain." Setting `kSecAttrSynchronizable` or `kSecUseDataProtectionKeychain` to true sends a call
  there ([TN3137][tn3137]). The iPhone has only the data protection keychain, and ignores
  `kSecUseDataProtectionKeychain`, so one set of attributes serves both ([kSecUseDataProtectionKeychain][dp-key]).
- **One access group, which means one team.** A keychain item belongs to exactly one access group. An app belongs
  to the groups its entitlements name, in order: `keychain-access-groups`, then its app identifier, then its app
  groups, and the first is where an item goes when no group is given. The app identifier is the team ID followed by
  the bundle identifier, so "sharing [is limited] to apps that are delivered by a single development team"
  ([Sharing access to keychain items][sharing]). On macOS the app identifier entitlement is
  `com.apple.application-identifier` ([TN3125][tn3125]). Both apps here are `com.maoniva.notebook`, so both
  have the group `<team>.com.maoniva.notebook` from their app identifiers alone, with no keychain sharing
  capability. A synced item that two apps share "must have the [`keychain-access-groups`] enabled, and a common
  access group specified" ([kSecAttrSynchronizable][sync]); the app identifier's group is such a group.
- **Entitlements a profile allows.** On macOS, "restricted entitlements must be authorized by a provisioning
  profile", and `keychain-access-groups` is one, "so that other developers can't impersonate your app in order to
  steal its keychain items" ([TN3125][tn3125]). TN3137 says the same of the data protection keychain's groups, and
  that the program needs an app's bundle to hold the profile ([TN3137][tn3137]).
- **A team's certificate.** "Team IDs only makes sense in the context of a code-signing identity whose certificate
  was issued by Apple", and ad hoc code "can't use a provisioning profile because there's no way to tie the code to
  its profile" (Quinn, Apple DTS, [App Groups Entitlement: ad hoc signing][forum-adhoc]). Ad hoc signing "can't use
  restricted entitlements" (Quinn, [Can macOS apps with entitlements be developed locally][forum-local]).
- **Nothing else.** Syncing is not a capability: an item syncs when it is marked `kSecAttrSynchronizable` and
  iCloud Keychain is on ([Secure keychain syncing][platform-sync]; Quinn, [kSecUseDataProtectionKeychain creates
  sometimes keys into icloud keychain][forum-dp]). An item that syncs may not use an accessibility ending in
  `ThisDeviceOnly` ([kSecAttrSynchronizable][sync]).

## The Mac

**Ad hoc: no.** A throwaway program run on the Mac (macOS 26.6.2), a bundle `com.avinoam.notebook-rust.keychain-research`
signed ad hoc with no entitlements, run in the owner's login session, wrote and read a generic password of the
service `com.avinoam.notebook-rust.keychain-research`:

| Call | Ad hoc | Apple Development, no entitlements |
|---|---|---|
| `SecItemAdd`, synchronizable, data protection keychain, `AfterFirstUnlock` | -34018 `errSecMissingEntitlement` | -34018 |
| `SecItemAdd`, synchronizable, without `kSecUseDataProtectionKeychain` | -34018 | -34018 |
| `SecItemAdd`, data protection keychain, not synchronizable | -34018 | -34018 |
| `SecItemCopyMatching`, synchronizable, data protection keychain | -25300 `errSecItemNotFound` | -25300 |
| `SecItemDelete`, synchronizable any, data protection keychain | -34018 | -34018 |

So an ad hoc Mac app cannot reach the data protection keychain at all, synced or not. Signing with the team's
certificate alone does not help: the app needs the entitlement that names its group. A read does not say why it
failed: it reports "not found", the same as an item that has not arrived. No item was made, and the program and its
folder were removed from the Mac afterwards.

**What it needs.**

- **A Mac development profile** for the App ID `<team>.com.maoniva.notebook`, listing this Mac. None exists
  yet. An identifier is registered to one team only: on 22 November Xcode registered the app's identifier then,
  `com.avinoam.notebook-rust`, to the owner's free personal team, so the paid team could not make its profile,
  and the app's identifier became `com.maoniva.notebook` (#192). The program run above, on 22 November, still used
  the identifier from before. The team already has Xcode-made Mac profiles for the old app, which list one Mac, allow `keychain-access-groups`
  of `<team>.*`, last about a year, and list the same Apple Development certificate as `signing.p12` on Linux
  (checked by its hash). Opening a Mac target with that bundle identifier in Xcode with automatic signing would make
  the new one; this changes the owner's developer account, so it waits for the owner.
- **The profile in the bundle** as `Contents/embedded.provisionprofile`, and **a signature with the certificate**
  claiming `com.apple.application-identifier` = `<team>.com.maoniva.notebook` and
  `com.apple.developer.team-identifier` = `<team>`, and if wanted `keychain-access-groups` =
  `[<team>.com.maoniva.notebook]` ([TN3125][tn3125]; Quinn, [Troubleshooting -34018][forum-34018]).
- **`rcodesign` can probably make it on Linux.** It signs a bundle with a `.p12` and an entitlements file
  (`--p12-file`, `--entitlements-xml-file`, [signing with rcodesign][rcodesign-signing]). It has no option for a
  profile, in `rcodesign sign --help` of 0.29.0: the profile is a file copied into the bundle before signing, which
  `tools/bundle-ios-linux.sh` already does for the iPhone and which the Mac's `codesign --verify --strict` accepted
  (`docs/research/iphone-builds-without-the-mac.md`). Not tried for the Mac: a bundle signed this way on Linux and
  launched on the Mac would confirm that macOS accepts it, and the table above would then show 0 for each write.
- **Paid membership: the team has it.** The iPhone profile and the Mac profiles last 365 days, and the team is an
  organisation's, not a personal team. A free personal team's profiles "expire 7 days from issuance" ([Compare
  memberships][memberships]). Whether a personal team can make a Mac profile with this entitlement was not checked,
  since the team does not need one.
- **Its limits.** A development profile runs only on the Macs it lists and expires after a year, after which the
  app does not launch until it is signed with a new one ([TN3125][tn3125]).

## The iPhone

- **Yes, with the profile it has.** `tools/bundle-ios-linux.sh` embeds the team's wildcard development profile,
  which allows `application-identifier` `<team>.*` and `keychain-access-groups` `<team>.*` and `com.apple.token`,
  and lasts 365 days. The app claims `application-identifier` `<team>.com.maoniva.notebook`, so its default
  access group is already the one the Mac app would have. Not run on the phone: a build that writes and reads a
  test item would confirm it.
- **A free team's profile** was not checked for `keychain-access-groups`, and the app would not need it: the app
  identifier's group is enough. Such a profile expires after 7 days ([Compare memberships][memberships]), and the
  app cannot launch until it is signed and installed again. Not needed here.

## A build signed differently

- **The same team and App ID, any certificate: the same item.** An app's groups come from its entitlements, and
  "keychain access groups from [`keychain-access-groups` and the app identifier] depend on the App ID prefix. If that
  changes, you lose access to any keychain items in those groups" (Quinn, [App ID Prefix Change and Keychain
  Access][forum-prefix]). A development build and a later TestFlight, App Store or Developer ID build of the team's
  `com.maoniva.notebook` claim the same group. The profiles have an environment for iCloud containers and none
  for the keychain.
- **Another team: not the same item.** Its prefix differs, so its groups differ. Only an app group used as an access
  group survives a change of team, and on macOS only when all the app's entitlements are validated by a profile
  (same post).
- **Ad hoc: none.** See the Mac above.

## How long an item takes to arrive

- "In most cases keychain syncing should happen promptly but it can take an arbitrary amount of time based on
  network and service conditions." There is no call to make it sync sooner (Apple DTS, [Random delay in Keychain
  Sync][forum-delay]). The developer asking saw under a minute to over an hour.
- Another developer saw about 30 seconds from macOS to iOS and about 30 minutes from iOS to macOS, on iOS 26 and
  macOS 26. Quinn: "There are no API-level controls for this behaviour. You either opt in to synchronisation
  (`kSecAttrSynchronizable`) or you don't, and once you do the system is in charge" ([Slow iCloud Keychain
  synchronization to macOS][forum-slow]).
- **Meanwhile** the read returns `errSecItemNotFound`, as for any item the device does not hold
  ([Sharing access to keychain items][sharing]). The documents read for this report name no notification for an
  item arriving, so the app reads again, for example each time it comes to the front, until it finds the key or the
  person joins by link code.
- When two devices change the same item, "one or the other is chosen, resulting in eventual consistency" ([Secure
  keychain syncing][platform-sync]). The library key is written once, by the device that makes the library, so
  this does not arise.

## The host ability, call by call

One ability, which Linux and an ad hoc Mac app lack (ADR 0006): "can you keep a library key in a keychain the
person's devices share?". The service is `com.maoniva.notebook.library-key` and the account is the library's
id. Every call carries these, the same on both hosts:

| Attribute | Value | Why |
|---|---|---|
| `kSecClass` | `kSecClassGenericPassword` | A secret with no server or address |
| `kSecAttrService` | `com.maoniva.notebook.library-key` | The app's own name; never the old apps' |
| `kSecAttrAccount` | the library's id | One item per library |
| `kSecAttrSynchronizable` | `kCFBooleanTrue` | Without it, "no synchronizable items are added or returned" ([kSecAttrSynchronizable][sync]) |
| `kSecUseDataProtectionKeychain` | `kCFBooleanTrue` | Needed on macOS, ignored on iOS ([kSecUseDataProtectionKeychain][dp-key]) |

No `kSecAttrAccessGroup`: each app has only its app identifier's group, the same on both, which is the default
([Sharing access to keychain items][sharing]).

- **Write: `SecItemAdd`** with the attributes above, `kSecAttrAccessible` = `kSecAttrAccessibleAfterFirstUnlock`,
  readable once the device has been unlocked after it started ([kSecAttrAccessibleAfterFirstUnlock][afu]), and
  `kSecValueData` = the key's bytes. Not a `ThisDeviceOnly` class, which an item that syncs may not use, and not
  `kSecAttrAccess` or a persistent reference ([kSecAttrSynchronizable][sync]). `errSecDuplicateItem` means the key
  is already there: read it, never overwrite it. `errSecMissingEntitlement` means the app is not signed for it.
- **Read one: `SecItemCopyMatching`** with the attributes above, `kSecReturnData` = true and `kSecMatchLimit` =
  `kSecMatchLimitOne`. Only the class, attributes and `kSecMatchLimit` may be searched on for an item that syncs
  ([kSecAttrSynchronizable][sync]). `errSecItemNotFound` means not here: not yet arrived, iCloud Keychain off, never
  written, or, as the program showed, an app not signed for it. On the iPhone before its first unlock the item is
  not readable, which the documentation of the class says without naming the status ([kSecAttrAccessibleAfterFirstUnlock][afu]).
- **Find the libraries: `SecItemCopyMatching`** without `kSecAttrAccount`, with `kSecReturnAttributes` = true and
  `kSecMatchLimit` = `kSecMatchLimitAll`, then read each account found. A new device knows no library id yet.
- **Update: none.** The key of a library never changes. `SecItemUpdate` with the same query and `kSecValueData`
  would change it on every device.
- **Delete: `SecItemDelete`** with the attributes above. "Updating or deleting items using the
  [`kSecAttrSynchronizable`] key affects all copies of the item, not just the one on your local device"
  ([kSecAttrSynchronizable][sync]). Removing a library from one device must not call it; only forgetting the library
  everywhere does.

**With iCloud Keychain off**, items in the data protection keychain "are only synced if iCloud Keychain is enabled
[and] `kSecAttrSynchronizable` is set" (Quinn, [kSecUseDataProtectionKeychain creates sometimes keys into icloud
keychain][forum-dp]). Keychain Access then shows the data protection keychain as "Local Items" in place of "iCloud
Keychain" ([TN3137][tn3137]). So the device keeps its own copy and sees no item from the others: its reads return
`errSecItemNotFound`. No Apple document read for this report names an error for a write while it is off, or a call
that says whether it is on; a write on a device with iCloud Keychain off would confirm that it succeeds. The app
cannot tell "off" from "not arrived yet", which is one more reason to offer the link code at once.

[tn3137]: https://developer.apple.com/documentation/technotes/tn3137-on-mac-keychains
[tn3125]: https://developer.apple.com/documentation/technotes/tn3125-inside-code-signing-provisioning-profiles
[sync]: https://developer.apple.com/documentation/security/ksecattrsynchronizable
[dp-key]: https://developer.apple.com/documentation/security/ksecusedataprotectionkeychain
[sharing]: https://developer.apple.com/documentation/security/sharing-access-to-keychain-items-among-a-collection-of-apps
[afu]: https://developer.apple.com/documentation/security/ksecattraccessibleafterfirstunlock
[platform-sync]: https://support.apple.com/guide/security/sec0a319b35f/web
[memberships]: https://developer.apple.com/support/compare-memberships/
[forum-adhoc]: https://developer.apple.com/forums/thread/776087
[forum-local]: https://developer.apple.com/forums/thread/751658
[forum-34018]: https://developer.apple.com/forums/thread/114456
[forum-dp]: https://developer.apple.com/forums/thread/733767
[forum-prefix]: https://developer.apple.com/forums/thread/706128
[forum-delay]: https://developer.apple.com/forums/thread/727073
[forum-slow]: https://developer.apple.com/forums/thread/854637
[rcodesign-signing]: https://gregoryszorc.com/docs/apple-codesign/main/apple_codesign_rcodesign_signing.html
