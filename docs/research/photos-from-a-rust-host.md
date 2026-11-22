# Photos from a Rust host

Ticket #178, for the map #169, read on 22 November 2026. How a host written in Rust takes a photo, lets a person
choose photos or files, prepares an image and finds a page in it, on iOS, macOS and Linux. Nothing was built or
run: every claim cites Apple's documentation, a crate's source as published on crates.io, the portal
specification's source, or the Swift app's source. What is inferred says so.

## Verdict

- **Everything the Swift app called can be called from Rust**, in the way `host-ios` and `host-macos` call their
  other frameworks. The objc2 family at 0.3.2, the version the hosts pin, binds AVFoundation capture, the preview
  layer, the document picker, `NSOpenPanel`, ImageIO, Core Image and Vision's document request.
- **One binding is missing: `PHPickerViewController` on iOS.** `objc2-photos-ui` 0.3.2 declares the class and its
  delegate's method for macOS only. objc2's author says to copy the two declarations and change the superclass,
  about 60 lines. Small, but it is the one place the iOS host must declare a platform class itself.
- **Linux needs no Apple framework to prepare an image**: the `image` crate reads the orientation, turns the
  picture upright, resizes it and writes a JPEG. It cannot read HEIC, the format an iPhone's camera writes, which
  matters for files a person copies to Linux.
- **Page detection exists only on Apple.** No published Rust crate finds a page in a photo. `imageproc` has the
  parts for a classical detector and does the perspective correction, but a detector built from them is new work
  of unknown quality.

**Risky enough to need an experiment:**

1. **The camera preview under our own drawing, on a real iPhone.** The preview is a Core Animation layer the
   platform fills; our drawing is a `CAMetalLayer`. The host already lays a see-through `CAMetalLayer` over
   platform views, so the arrangement has a precedent, but a camera layer under it, the capture session on its own
   thread, rotation and the crop that matches what the preview showed have never been run from Rust here. Whether
   the simulator has any camera was not confirmed from Apple's documentation, and the Swift app's code treats "no
   camera" as a case; if it has none, only the owner's iPhone can run this.
2. **The hand-declared `PHPickerViewController`**, presented from the Rust view controller, returning ordered
   results and loading each as data on a queue that is not the main thread. Runs in the simulator.
3. **A page detector on Linux**, only if 4.4 wants cropping there. Without one, Linux sends the whole photo, as
   the old TypeScript app did.

Not risky: `NSOpenPanel`, the document picker, the Linux file chooser, ImageIO, Vision and Core Image. Each is a
plain call with a block or a delegate, of the kind the hosts already make.

## What the Swift app did

Read from `~/code/notebook/Sources`, as evidence of behaviour (ADR 0001).

| Step | Swift app | File |
|---|---|---|
| Camera, iPhone only | `AVCaptureSession` with preset `.photo`, the back wide-angle camera, `AVCapturePhotoOutput` asking for a `32BGRA` pixel buffer, flash on or off, tap to focus, on a serial queue of its own | `PhotoCapture/iOS/CameraPhotoCapture.swift` |
| Preview | An `AVCaptureVideoPreviewLayer` inserted as the lowest sublayer of the view, `resizeAspectFill`, with SwiftUI controls over it | same file, `CameraViewController` |
| What is kept of a capture | The rectangle of the photo the preview showed: `metadataOutputRectConverted(fromLayerRect:)` on the layer, then `outputRectConverted(fromMetadataOutputRect:)` on the output, as a crop in fractions | same file, `CameraFraming.swift` |
| Photo library, iPhone | `PHPickerViewController`, filter `.images`, ordered selection, each result loaded with `loadDataRepresentation` | `PhotoCapture/iOS/PhonePhotoPicker.swift` |
| Files, iPhone | SwiftUI's `.fileImporter` for `.image`, then `startAccessingSecurityScopedResource` | `PhotoCapture/TranscriptionPageSelection.swift` |
| Files, Mac | `NSOpenPanel`, `allowedContentTypes = [.image]`, begun without a sheet. The Mac had no camera and no photo library picker | `PhotoCapture/macOS/MacPhotoPicker.swift` |
| Preparing | `CGImageSourceCreateThumbnailAtIndex` with the transform and a maximum of 2576 pixels, then `CGImageDestination` as JPEG at quality 0.8, refused over 5 MiB | `PhotoCapture/TranscriptionImage.swift` |
| Page detection | `VNDetectDocumentSegmentationRequest`, kept when its confidence is at least 0.8 and the quadrilateral covers at least 0.3 of the photo; then `CIPerspectiveCorrection`, resized and written as above | `NotebookEngine/Transcription/CapturePageCropping.swift` |
| Permissions | `NSCameraUsageDescription` in the iPhone's `Info.plist`. No photo library key. The Mac app had no sandbox and no camera entitlement | `Resources/Info-iOS.plist`, `Resources/*.entitlements` |

## How the hosts call Apple frameworks today

- `host-ios` and `host-macos` depend on `objc2` 0.6.5 and the framework crates at 0.3.2 with default features off,
  naming one feature per class (`crates/host-ios/Cargo.toml`, `crates/host-macos/Cargo.toml`). A new framework is
  one more dependency with its features listed.
- Neither host passes a block yet: no source file names `block2`. It is in `Cargo.lock` at 0.6.2 already, through
  the framework crates. The Phase 0 experiment passed blocks from Rust with `block2::RcBlock`
  (`docs/research/ios-host-in-rust.md`). Every call below that answers later takes a block or a delegate.
- The iPhone host already draws on two layers: an opaque `CAMetalLayer`, and a see-through one laid over platform
  views (`crates/host-apple/src/layer_drawing.rs`, `add_layer_over_selection`).
- The iPhone app's `Info.plist` is written by `tools/ios-info-plist.py`, with a minimum of iOS 17.0. The Mac app's
  minimum is macOS 13.0 (`tools/mac-info-plist.py`), and it is signed ad hoc with no entitlements
  (`tools/bundle-mac.sh`, `tools/bundle-mac-linux.sh`).
- Building the Apple apps on Linux links against the SDK copied from the Mac (`tools/setup-apple-linux.sh`).
  *Inferred:* the new frameworks are in that SDK like the others, so linking them needs nothing new. Not tried.

## iOS

### Taking a photo

The calls, each present in `objc2-av-foundation` 0.3.2 under `src/generated/`:

| Call | Rust name in the binding | File |
|---|---|---|
| Permission state and request | `AVCaptureDevice::authorizationStatusForMediaType`, `requestAccessForMediaType_completionHandler` | `AVCaptureDevice.rs` |
| The camera | `AVCaptureDevice::defaultDeviceWithDeviceType_mediaType_position` | `AVCaptureDevice.rs` |
| The session | `AVCaptureSession`: `beginConfiguration`, `setSessionPreset`, `addInput`, `addOutput`, `startRunning` | `AVCaptureSession.rs` |
| Rotation | `AVCaptureConnection::isVideoRotationAngleSupported`, `setVideoRotationAngle` | `AVCaptureSession.rs` |
| The capture | `AVCapturePhotoOutput::capturePhotoWithSettings_delegate`, `AVCapturePhotoSettings::photoSettingsWithFormat`, `setFlashMode` | `AVCapturePhotoOutput.rs` |
| The result | the protocol `AVCapturePhotoCaptureDelegate` with `captureOutput_didFinishProcessingPhoto_error`; `AVCapturePhoto::CGImageRepresentation`, `fileDataRepresentation`, `metadata` | `AVCapturePhotoOutput.rs` |
| The preview | `AVCaptureVideoPreviewLayer`, a subclass of `CALayer`: `layerWithSession`, `setSession`, `setVideoGravity`, `connection` | `AVCaptureVideoPreviewLayer.rs` |

Nearly all are `unsafe fn` in the binding, so each call needs its `// SAFETY:` note, as trap 3 of
`docs/research/ios-host-in-rust.md` found for UIKit. The preview layer's class is behind the crate's
`objc2-quartz-core` feature.

What Apple's documentation says the host must respect:

- **`startRunning` blocks.** "This method is synchronous and blocks until the session starts running or it fails",
  and "start the session on a serial dispatch queue so that you don't block the main queue"
  ([startRunning][start-running], [AVCaptureSession][capture-session]). The contract runs everything on the main
  thread (`docs/design/host-contract.md`), so the session needs a thread or queue of the host's own, as the Swift
  app had, answering through the main thread.
- **The permission answer arrives elsewhere.** The binding's own note on `requestAccessForMediaType_completionHandler`
  says "The completion handler is called on an arbitrary dispatch queue". Until permission is granted "the system
  only vends black video frames" ([requestAccess][request-access]).
- **The delegate decides what arrives.** A still capture's delegate must implement
  `photoOutput(_:didFinishProcessingPhoto:error:)` or `capturePhoto` raises an exception, and each capture needs
  its own settings object, matched to its result by `uniqueID` ([AVCapturePhotoCaptureDelegate][photo-delegate]).
  A missing method is found at run time, not when the Rust compiles.
- **Rotation is written, not applied.** For a photo output the connection's angle "records it in Exif tags", and
  only 0, 90, 180 and 270 are valid; another value raises an exception ([videoRotationAngle][rotation-angle]). So
  the captured image still has to be turned upright when it is prepared.
- **The preview layer is meant to back a view**: Apple's example sets it as a `UIView`'s `layerClass`
  ([AVCaptureVideoPreviewLayer][preview-layer]). In Rust that is a `define_class!` subclass of `UIView` that
  overrides the class method `layerClass`. The Swift app instead inserted the layer as a sublayer; both are plain
  Objective-C runtime work.

**The preview under our own drawing.** *Inferred from the code, not run:* the camera's view would sit where the
host's views for scrollers sit today, between the opaque drawing layer and the see-through layer the host already
lays over platform views, and the app would draw the camera's controls on that upper layer. The app would name
the region, as it names a scroller's. Whether the upper layer's presents stay in step with the camera layer, and
what a frame costs while both run, is what experiment 1 would show.

**Not confirmed:** whether the iOS simulator offers a camera. Apple's page comparing the simulator with hardware
was not found at its old address. The Swift app handles `AVCaptureDevice.default` returning nothing. AGENTS.md says
iOS means the simulator, so if the simulator has no camera, the camera can only be checked on the owner's iPhone.

### Choosing photos

- **`PHPickerViewController` needs no permission and no `Info.plist` key.** "Because the system manages its life
  cycle in a separate process, it's private by default. The user doesn't need to explicitly authorize your app to
  select photos" ([Delivering an enhanced privacy experience][photos-privacy]). `NSPhotoLibraryUsageDescription` is
  for "APIs that have read or write access to the user's photo library" ([its page][photo-usage]), which the
  picker is not. The Swift app shipped without the key.
- **It cannot be drawn by us or subclassed.** "As a system-rendered UI, you can't subclass" it, and it stops
  taking touches if its opacity is changed ([PHPickerViewController][phpicker]). It is presented from the host's
  view controller with `presentViewController_animated_completion`, which `objc2-ui-kit` binds.
- **The binding gap.** In `objc2-photos-ui` 0.3.2, `src/generated/PHPicker.rs` declares `PHPickerFilter`,
  `PHPickerConfiguration` (`setFilter`, `setSelectionLimit`, `setSelection`, `setPreferredAssetRepresentationMode`)
  and `PHPickerResult` (`itemProvider`) for every platform, but `PHPickerViewController` and the delegate method
  `picker_didFinishPicking` only under `#[cfg(target_os = "macos")]`, as a subclass of `NSViewController`. The
  crate has no dependency on `objc2-ui-kit`. Its author, asked on 2 March 2026: "copy-paste
  `PHPickerViewController` and `PHPickerViewControllerDelegate` into your project for now, remove the
  `cfg`-gating, and replace `NSViewController` with `UIViewController`" ([objc2 issue 822][objc2-822], still open;
  0.3.2 of October 2025 is the newest release).
- **Limits and order.** `selectionLimit` defaults to 1, and 0 means the most the system allows
  ([selectionLimit][selection-limit]). The Swift app asked for ordered selection.
- **Reading a result.** `NSItemProvider::loadDataRepresentationForTypeIdentifier_completionHandler` and
  `loadFileRepresentationForTypeIdentifier_completionHandler` are in `objc2-foundation` 0.3.2, whose
  `NSItemProvider` feature `host-ios` already turns on. The file form's temporary file is deleted "when the
  completion handler returns" ([loadFileRepresentation][load-file]), so the bytes are read inside the handler.
  Both answer asynchronously; which queue is not stated on the pages read.
- **The format that arrives.** `preferredAssetRepresentationMode` chooses it: `current` "avoids transcoding, if
  possible", `compatible` uses "the most compatible representation" ([the property][representation-mode]). An
  iPhone photo is HEIC unless converted, which ImageIO reads either way.

### Choosing files

- `UIDocumentPickerViewController::initForOpeningContentTypes_asCopy`, `setAllowsMultipleSelection`, and the
  delegate's `documentPicker_didPickDocumentsAtURLs` and `documentPickerWasCancelled` are in `objc2-ui-kit` 0.3.2
  (`UIDocumentPickerViewController.rs`), and need no declaration of ours. `UTTypeImage` is a static in
  `objc2-uniform-type-identifiers` 0.3.2, which `objc2-ui-kit` already depends on.
- No permission key. The URLs are "security-scoped, referring to files outside your app's sandbox"
  ([didPickDocumentsAt][did-pick]): call `startAccessingSecurityScopedResource` before reading and
  `stopAccessingSecurityScopedResource` after ([Providing access to directories][access-directories]); both are in
  `objc2-foundation`'s `NSURL.rs`. With `asCopy` true the picker hands over a copy instead
  ([init(forOpeningContentTypes:asCopy:)][open-as-copy]). Apple also says to read through a file coordinator.
- *Inferred:* since the app keeps its own prepared JPEG, it reads each file once and keeps no URL or bookmark.

### Permissions and `Info.plist`, iOS

| Need | Key | Source |
|---|---|---|
| Camera | `NSCameraUsageDescription`, a sentence shown in the system's question. Without it, requesting access or starting a session "raises an exception" | [requestAccess][request-access], [the key][camera-usage] |
| Photo library through the picker | none | [photos-privacy] |
| Files through the document picker | none | [access-directories] |

One line is added to `tools/ios-info-plist.py`. No entitlement and no change to the provisioning profile.

## macOS

- **Files: `NSOpenPanel`.** `openPanel`, `setAllowsMultipleSelection`, `setCanChooseDirectories`,
  `setAllowedContentTypes`, `URLs`, and from `NSSavePanel` `setMessage`, `setPrompt`, `beginWithCompletionHandler`
  and `beginSheetModalForWindow_completionHandler`, are in `objc2-app-kit` 0.3.2 (`NSOpenPanel.rs`,
  `NSSavePanel.rs`), safe functions on the main thread. "In macOS 10.15 and later, the system always draws Open
  panels in a separate process, regardless of whether the app is sandboxed" ([NSOpenPanel][open-panel]).
- **Permissions for files: none today.** `com.apple.security.files.user-selected.read-only` belongs to the App
  Sandbox ([its page][user-selected]), which the Mac app does not use. It would be needed only if the app were
  ever sandboxed. *Inferred, not from Apple's pages:* macOS still asks the person the first time an app without a
  sandbox reads the Desktop, Documents or Downloads folders by path; a file chosen in the panel is not asked for.
- **Photo library.** `PHPickerViewController` exists on macOS 13.0 and later ([PHPickerViewController][phpicker]),
  the app's minimum, and is the class `objc2-photos-ui` does bind. The Swift app never offered it on the Mac.
- **Camera.** The same AVFoundation classes exist on macOS. They would need `NSCameraUsageDescription` and, once
  the app has a hardened runtime or a sandbox, `com.apple.security.device.camera`; without them "the system
  terminates your app" ([Requesting authorization][capture-authorization], [the entitlement][camera-entitlement]).
  The Swift app had no camera on the Mac. Continuity Camera, which takes the picture on a nearby iPhone and
  delivers it through the pasteboard to a responder, is a separate route ([Supporting Continuity
  Camera][continuity]); it was not read further.
- **Preparing and page detection** are the same calls as on iOS, below.

## Linux

The map says Linux takes photos from files only, so only the file chooser is read in full.

### The file chooser portal

From the specification's source, `org.freedesktop.portal.FileChooser`, version 4 ([FileChooser.xml][portal-file]):

- `OpenFile(parent_window, title, options)` returns the path of a `Request` object. The answer comes later as that
  object's `Response` signal, carrying `uris`, "All URIs have the `file://` scheme".
- Options: `multiple` (default one file), `filters` as a list of named groups of glob patterns or MIME types,
  `current_filter`, `accept_label`, `modal`, `current_folder`.
- "filters are purely there to aid the user in making a useful selection. The portal may still allow the user to
  select files that don't match any filter criteria, and applications must be prepared to handle that." So what
  comes back must be checked by decoding it.
- The caller should subscribe to `Response` before calling, using a `handle_token` of its own, "thereby avoiding a
  race condition" ([Request.xml][portal-request]).
- It asks no permission of the person beyond the dialog itself, and needs no key or manifest outside a sandbox.

The shape is the contract's own: a request out and one reply later (`docs/design/host-contract.md`, "Host
services"; ADR 0008 names a file dialog as its example).

### Crates that reach it

| Crate | Version read | How it reaches the portal | Against ADR 0008 |
|---|---|---|---|
| `rfd` | 0.18.0 | Feature `xdg-portal`, on by default: speaks D-Bus through the system's `libdbus`, and falls back to running `zenity` when the library or portal is missing. The blocking `FileDialog` waits with `pollster`. Its Linux dependencies are `pollster`, `percent-encoding`, `libc` and the Wayland client crates, for the parent window's identifier | No runtime. The blocking call would run on a thread of the host's, with a `ThreadWaker` |
| `ashpd` | 0.14.3 | Typed wrappers for every portal on `zbus` 6; feature `file_chooser`. Default feature `tokio`; `async-io` is the other choice | Every call is `async`. It would live on a thread that blocks on it, as ADR 0008 allows for sync |
| `zbus` alone | 6 | The program calls `OpenFile` and listens for `Response` itself. "A program with no async runtime of its own drives it with `zbus::block_on`" ([zbus README][zbus-readme]) | No runtime, more code of our own |

`rfd` also covers `NSOpenPanel` on macOS, but there it is one call the host already knows how to make, so it would
save little. `rfd`'s notes say the wlroots portal backend lacks the file chooser, and that packages should ship a
portal backend and `zenity`. Neither `rfd`, `ashpd` nor `zbus` is in `Cargo.lock` today; each would be a new
library and goes through `docs/architecture.md` first.

### The camera portal, for the record

`org.freedesktop.portal.Camera` has `AccessCamera`, which asks the person, and `OpenPipeWireRemote`, which returns
a file descriptor to PipeWire where "the camera nodes are available" ([Camera.xml][portal-camera]). A camera on
Linux therefore means a PipeWire client and decoding its video frames. Out of scope by the map's decision.

## Preparing an image without Apple's frameworks

The target: upright, long edge at most 2576 pixels, JPEG. On Apple the Swift app's two ImageIO calls do all of it,
and `objc2-image-io` 0.3.2 binds them: `CGImageSourceCreateThumbnailAtIndex` with
`kCGImageSourceCreateThumbnailWithTransform`, which rotates "to match the image's orientation"
([the key][thumbnail-transform]), `kCGImageSourceThumbnailMaxPixelSize` and
`kCGImageSourceCreateThumbnailFromImageAlways`; then `CGImageDestinationCreateWithData`, `CGImageDestinationAddImage`
with `kCGImageDestinationLossyCompressionQuality` (0.0 to 1.0, [its page][lossy-quality]) and
`CGImageDestinationFinalize`. They are C functions taking Core Foundation dictionaries.

In Rust, from the source of `image` 0.25.10:

| Step | Call | Where |
|---|---|---|
| Decode | `DynamicImage::from_decoder`, JPEG through `zune-jpeg`, PNG through `png`; also WebP, TIFF, GIF, BMP and AVIF by feature | `src/images/dynimage.rs`, `Cargo.toml` |
| Read the orientation | `ImageDecoder::orientation`, which the JPEG, TIFF and WebP decoders implement from Exif; `Orientation::from_exif` | `src/io/decoder.rs`, `src/codecs/jpeg/decoder.rs`, `src/metadata.rs` |
| Turn upright | `DynamicImage::apply_orientation` | `src/images/dynimage.rs` |
| Resize | `DynamicImage::resize(width, height, filter)`, which keeps the aspect ratio and fits within both; filters include `Triangle`, `CatmullRom` and `Lanczos3`. "This method operates on pixel channel values directly without taking into account color space data" | `src/images/dynimage.rs`, `src/imageops/sample.rs` |
| Write JPEG | `JpegEncoder::new_with_quality(writer, quality)`, quality as a whole number to 100 | `src/codecs/jpeg/encoder.rs` |

What that leaves:

- **No HEIC.** The crate's formats are "AVIF, BMP, DDS, EXR, FF, GIF, HDR, ICO, JPEG, PNG, PNM, QOI, TGA, TIFF, and
  WebP" (`README.md`). An iPhone photo copied to Linux as a file is HEIC unless it was converted on the way.
  `libheif-rs` 3.0.0 exists on crates.io and wraps the C library `libheif`; it was not read. Apple's ImageIO reads
  HEIC with no extra work.
- **Colour.** `resize` ignores the colour space, and whether the encoder carries an ICC profile through was not
  checked. A photo in Display P3, which iPhones write, could come out with shifted colours on Linux. *Inferred;*
  for handwriting sent to a model it may not matter, and one photo through both paths would show it.
- **Only the features needed.** `image`'s default features pull in AVIF encoding, OpenEXR and `rayon`. Turning
  defaults off and naming `jpeg` and `png` keeps the build small (`Cargo.toml`). The workspace already uses `png`
  0.18.1.
- **Faster or finer parts, if `image` falls short:** `fast_image_resize` 6.2.0 resizes with SSE4.1, AVX2 and Neon
  (`README.md`); `jpeg-encoder` 0.7.1 adds progressive output, optimised Huffman tables and a choice of chroma
  subsampling (`src/encoder.rs`); `kamadak-exif` 0.6.2 reads Exif by itself.
- **The same result on every platform is not given.** ImageIO's quality 0.8 and a Rust encoder's 80 are different
  encoders, so byte sizes and the 5 MiB limit behave differently. *Inferred.* If prepared photos should be the
  same wherever they were prepared, the Rust path can run on Apple too, at the cost of HEIC, which the picker's
  `compatible` mode or `AVCapturePhoto` as pixels can avoid.

## Page detection and perspective correction

### On Apple: Vision and Core Image

- `VNDetectDocumentSegmentationRequest` is in iOS 15 and macOS 12, both below the app's minimums: "The result that
  the request generates contains the four corner points of a document's quadrilateral and saliency mask"
  ([its page][document-request]). Its `results` are `VNRectangleObservation`s with `topLeft`, `topRight`,
  `bottomRight`, `bottomLeft` and a `confidence`.
- `objc2-vision` 0.3.2 binds it: `VNDetectDocumentSegmentationRequest::results`, `VNRectangleObservation::topLeft`
  and the others, `VNImageRequestHandler::initWithCGImage_options`, `initWithData_options` and
  `performRequests_error` (`src/generated/VNDetectDocumentSegmentationRequest.rs`, `VNObservation.rs`,
  `VNRequestHandler.rs`). `perform` "returns after all requests have either completed or failed"
  ([perform][vision-perform]), so it is a blocking call for a thread that is not the main one.
- The Swift-only `DetectDocumentSegmentationRequest` of iOS 18 ([its page][document-request-swift]) is a Swift
  struct and cannot be called through objc2. The Objective-C class above is the one to use.
- `objc2-core-image` 0.3.2, already in `Cargo.lock`, binds `CIImage::imageWithCGImage`,
  `imageByApplyingFilter_withInputParameters`, `imageByApplyingOrientation`, `imageByApplyingTransform`,
  `CIVector::vectorWithX_Y`, `CIFilter::perspectiveCorrectionFilter` and `CIContext::createCGImage_fromRect`: the
  Swift app's correction, call for call.
- Vision's corners are fractions of the image with the origin at the bottom left; the Swift app flips `y` before
  storing them (`CapturePageCropping.swift`).
- VisionKit's `VNDocumentCameraViewController` is Apple's whole scanner screen, iOS only
  ([its page][document-camera]). No `objc2-vision-kit` crate was found on crates.io on the day read, and it would
  replace our own camera screen, not sit under our drawing. The Swift app did not use it.

### Elsewhere in Rust

- **No crate does it.** Searches of crates.io on 22 November 2026 for document scanner, document detection, page
  detection, paper detection, document segmentation and perspective correction returned no library that finds a
  page in a photograph.
- **Perspective correction is covered.** `imageproc` 0.27.0 has `Projection::from_control_points(from, to)`,
  "a projection from a set of four control point pairs", and `warp`, `warp_into` and `warp_into_with`
  (`src/geometric_transformations.rs`). Given four corners, wherever they came from, Linux can produce the
  corrected page. Its dependencies include `nalgebra`, `rand` and by default `rayon`, a font crate and an FFT
  crate; the defaults can be turned off (`Cargo.toml`).
- **The parts of a classical detector are there, unassembled:** `canny` (`src/edges.rs`), `find_contours`
  (`src/contours.rs`), `approximate_polygon_dp`, `convex_hull`, `min_area_rect`, `contour_area`
  (`src/geometry.rs`), `detect_lines` by Hough transform (`src/hough.rs`), `otsu_level` and `adaptive_threshold`
  (`src/contrast.rs`). *Inferred:* the usual recipe (blur, edges, contours, the largest four-cornered one) can be
  written from these, but nothing read says how it does on handwriting on a desk, or gives a confidence to
  compare with Vision's 0.8.
- **Heavier routes, not read beyond their crates.io entries:** `opencv` 0.102.0 binds the C++ library, and
  `ort` and `tract-onnx` 0.23.10 run an ONNX model, which would also need a model that is free to ship.
- **The corners travel, the detector need not.** The Swift app kept four corners per photo, on the device, and
  left the original untouched. *Inferred:* if 4.4 lets corners found on one device reach another, a device
  without a detector could still show and send the corrected page using `imageproc`'s warp. That is a design
  question for 4.4, not a finding.

## What each platform would add

| | iOS | macOS | Linux |
|---|---|---|---|
| New crates | `objc2-av-foundation`, `objc2-photos-ui`, `objc2-vision`, `objc2-image-io`, `objc2-core-image`, `objc2-uniform-type-identifiers`, and `block2` named directly | `objc2-vision`, `objc2-image-io`, `objc2-core-image`, `objc2-uniform-type-identifiers`, `block2` | `image`; one of `rfd`, `ashpd` or `zbus`; `imageproc` only for correction |
| Declared by hand | `PHPickerViewController` and its delegate's method | nothing | the page detector, if wanted |
| `Info.plist` | `NSCameraUsageDescription` | nothing for files | not applicable |
| Entitlements | none | none while unsandboxed and without a camera | none |
| Threads besides the main one | the capture session; Vision and preparing | Vision and preparing | the file chooser's wait; preparing |

## Sources

Read on 22 November 2026.

- Apple's documentation, linked below.
- Crate sources as published on crates.io, by file: `objc2-av-foundation`, `objc2-photos-ui`, `objc2-vision`,
  `objc2-image-io`, `objc2-core-image`, `objc2-uniform-type-identifiers`, `objc2-foundation`, `objc2-ui-kit` and
  `objc2-app-kit` 0.3.2; `image` 0.25.10; `imageproc` 0.27.0; `rfd` 0.18.0; `ashpd` 0.14.3;
  `fast_image_resize` 6.2.0; `jpeg-encoder` 0.7.1.
- The portal specification's interface files in `flatpak/xdg-desktop-portal`, branch `main`.
- The Swift app: `~/code/notebook/Sources/Notebook/PhotoCapture/`,
  `Sources/NotebookEngine/Transcription/CapturePageCropping.swift` and `Resources/`.
- This repository: `docs/research/old-app-sync-transcription.md` section 6, `docs/research/ios-host-in-rust.md`,
  `docs/design/host-contract.md`, ADR 0006, ADR 0008 and ADR 0011, and the host crates named above.

[start-running]: https://developer.apple.com/documentation/avfoundation/avcapturesession/startrunning()
[capture-session]: https://developer.apple.com/documentation/avfoundation/avcapturesession
[request-access]: https://developer.apple.com/documentation/avfoundation/avcapturedevice/requestaccess(for:completionhandler:)
[capture-authorization]: https://developer.apple.com/documentation/avfoundation/requesting-authorization-to-capture-and-save-media
[camera-usage]: https://developer.apple.com/documentation/bundleresources/information-property-list/nscamerausagedescription
[camera-entitlement]: https://developer.apple.com/documentation/bundleresources/entitlements/com.apple.security.device.camera
[photo-delegate]: https://developer.apple.com/documentation/avfoundation/avcapturephotocapturedelegate
[rotation-angle]: https://developer.apple.com/documentation/avfoundation/avcaptureconnection/videorotationangle
[preview-layer]: https://developer.apple.com/documentation/avfoundation/avcapturevideopreviewlayer
[phpicker]: https://developer.apple.com/documentation/photosui/phpickerviewcontroller
[photos-privacy]: https://developer.apple.com/documentation/photokit/delivering-an-enhanced-privacy-experience-in-your-photos-app
[photo-usage]: https://developer.apple.com/documentation/bundleresources/information-property-list/nsphotolibraryusagedescription
[selection-limit]: https://developer.apple.com/documentation/photosui/phpickerconfiguration-swift.struct/selectionlimit
[representation-mode]: https://developer.apple.com/documentation/photosui/phpickerconfiguration-swift.struct/preferredassetrepresentationmode
[load-file]: https://developer.apple.com/documentation/foundation/nsitemprovider/loadfilerepresentation(fortypeidentifier:completionhandler:)
[objc2-822]: https://github.com/madsmtm/objc2/issues/822
[did-pick]: https://developer.apple.com/documentation/uikit/uidocumentpickerdelegate/documentpicker(_:didpickdocumentsat:)
[open-as-copy]: https://developer.apple.com/documentation/uikit/uidocumentpickerviewcontroller/init(foropeningcontenttypes:ascopy:)
[access-directories]: https://developer.apple.com/documentation/uikit/providing-access-to-directories
[open-panel]: https://developer.apple.com/documentation/appkit/nsopenpanel
[user-selected]: https://developer.apple.com/documentation/bundleresources/entitlements/com.apple.security.files.user-selected.read-only
[continuity]: https://developer.apple.com/documentation/appkit/supporting-continuity-camera-in-your-mac-app
[thumbnail-transform]: https://developer.apple.com/documentation/imageio/kcgimagesourcecreatethumbnailwithtransform
[lossy-quality]: https://developer.apple.com/documentation/imageio/kcgimagedestinationlossycompressionquality
[document-request]: https://developer.apple.com/documentation/vision/vndetectdocumentsegmentationrequest
[document-request-swift]: https://developer.apple.com/documentation/vision/detectdocumentsegmentationrequest
[vision-perform]: https://developer.apple.com/documentation/vision/vnimagerequesthandler/perform(_:)
[document-camera]: https://developer.apple.com/documentation/visionkit/vndocumentcameraviewcontroller
[portal-file]: https://github.com/flatpak/xdg-desktop-portal/blob/main/data/org.freedesktop.portal.FileChooser.xml
[portal-request]: https://github.com/flatpak/xdg-desktop-portal/blob/main/data/org.freedesktop.portal.Request.xml
[portal-camera]: https://github.com/flatpak/xdg-desktop-portal/blob/main/data/org.freedesktop.portal.Camera.xml
[zbus-readme]: https://github.com/z-galaxy/zbus/blob/main/zbus/README.md
