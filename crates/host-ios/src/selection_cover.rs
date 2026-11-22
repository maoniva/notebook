use std::cell::RefCell;

use drawing::DisplayList;
use drawing_vello::ProcessorRenderer;
use geometry::{Rect, Scale};
use host_apple::SelectionCoverMask;
use host_contract::SelectionCover;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_core_foundation::{CFData, CFRetained, CFType, CGFloat, CGPoint, CGRect, CGSize};
use objc2_core_graphics::{
    CGBitmapInfo, CGColorRenderingIntent, CGColorSpace, CGDataProvider, CGImage, CGImageAlphaInfo,
};
use objc2_quartz_core::{CALayer, CATransaction};
use objc2_ui_kit::UIView;

use super::paste_control::view_transform_scaling_about;

/// Shows UIKit's selection views, its highlight, handles and caret, which lie over the app's frame in the text input
/// view, beneath what the frame names as lying over the selection (`Frame::selection_cover`), such as the toolbar's
/// glass: a mask on the text input view's layer lets as much of them show at each point as the cover leaves clear.
///
/// The mask is drawn once for each cover, whole and at its whole size, as an image of what the cover leaves clear,
/// with white bands around it out to far beyond the view so that the selection shows everywhere else. As the toolbar
/// grows and shrinks, the image and the bands are scaled together; as it fades, a white layer over the image at the
/// opacity the cover lacks lets that much more of the selection show.
pub struct SelectionCoverLayers {
    target: Retained<UIView>,
    mask: Retained<CALayer>,
    scaled: Retained<CALayer>,
    bands: [Retained<CALayer>; 4],
    clear_share: Retained<CALayer>,
    fading: Retained<CALayer>,
    drawn: RefCell<Option<DrawnCover>>,
    renderer: RefCell<ProcessorRenderer>,
}

#[derive(PartialEq)]
struct DrawnCover {
    rect: Rect,
    items: DisplayList,
    scale: f32,
}

const FAR_BEYOND_THE_VIEW: f64 = 100_000.0;

impl SelectionCoverLayers {
    /// The layers for a mask on `target`, which hold no mask until a frame names a cover.
    pub fn on(target: &UIView) -> Self {
        let mask = CALayer::new();
        let scaled = CALayer::new();
        mask.addSublayer(&scaled);
        let white = white_pixel();
        let white_layer = || {
            let layer = CALayer::new();
            if let Some(white) = &white {
                set_image(&layer, white);
            }
            scaled.addSublayer(&layer);
            layer
        };
        let clear_share = CALayer::new();
        scaled.addSublayer(&clear_share);
        let bands = [white_layer(), white_layer(), white_layer(), white_layer()];
        let fading = white_layer();
        Self {
            target: objc2::Message::retain(target),
            mask,
            scaled,
            bands,
            clear_share,
            fading,
            drawn: RefCell::new(None),
            renderer: RefCell::new(ProcessorRenderer::new()),
        }
    }

    /// Masks the target's selection views by `cover`, whose rectangle is in the coordinates of `app_area`, the view
    /// the app draws in, at `scale` device pixels per pixel, or takes the mask away when there is no cover.
    pub fn place(&self, cover: Option<&SelectionCover>, app_area: &UIView, scale: f32) {
        let layer = self.target.layer();
        let Some(cover) = cover else {
            if layer.mask().is_some() {
                // SAFETY: a layer with no mask draws all of itself.
                unsafe { layer.setMask(None) };
            }
            return;
        };
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        self.draw_if_new(cover, scale);
        let origin = self
            .target
            .convertPoint_fromView(CGPoint::new(0.0, 0.0), Some(app_area));
        let size = app_area.bounds().size;
        self.mask.setFrame(CGRect::new(origin, size));
        let whole = Rect::new(
            geometry::Point::default(),
            geometry::Size::new(
                geometry::pixels_from_f64(size.width),
                geometry::pixels_from_f64(size.height),
            ),
        );
        self.scaled.setAffineTransform(IDENTITY);
        self.scaled.setFrame(cg_rect(whole));
        self.scaled
            .setAffineTransform(view_transform_scaling_about(cover.scaling, whole));
        self.fading
            .setOpacity(f32::from(u8::MAX - cover.opacity) / f32::from(u8::MAX));
        if layer.mask().as_deref() != Some(&*self.mask) {
            // SAFETY: the mask is a layer of its own, in no layer tree, which the target holds while it masks it.
            unsafe { layer.setMask(Some(&self.mask)) };
        }
        CATransaction::commit();
    }

    fn draw_if_new(&self, cover: &SelectionCover, scale: f32) {
        let wanted = DrawnCover {
            rect: cover.rect,
            items: cover.items.clone(),
            scale,
        };
        if self.drawn.borrow().as_ref() == Some(&wanted) {
            return;
        }
        let mask = SelectionCoverMask::of(cover, Scale(scale), &mut self.renderer.borrow_mut());
        if let Some(image) = clear_share_image(&mask) {
            set_image(&self.clear_share, &image);
        }
        self.clear_share.setContentsScale(CGFloat::from(scale));
        self.clear_share.setFrame(cg_rect(mask.rect));
        self.fading.setFrame(cg_rect(mask.rect));
        self.lay_bands_around(mask.rect, 1.0 / f64::from(scale));
        *self.drawn.borrow_mut() = Some(wanted);
    }

    /// Lays the bands around `rect`, each reaching one device pixel into it, so that no seam shows between them and
    /// the image as the toolbar is scaled: the image is all but wholly clear at its edges.
    fn lay_bands_around(&self, rect: Rect, device_pixel: f64) {
        let left = f64::from(rect.origin.x) + device_pixel;
        let top = f64::from(rect.origin.y) + device_pixel;
        let right = f64::from(rect.origin.x + rect.size.width) - device_pixel;
        let bottom = f64::from(rect.origin.y + rect.size.height) - device_pixel;
        let far = FAR_BEYOND_THE_VIEW;
        let band = |x0: f64, y0: f64, x1: f64, y1: f64| {
            CGRect::new(CGPoint::new(x0, y0), CGSize::new(x1 - x0, y1 - y0))
        };
        let [above, below, before, after] = &self.bands;
        above.setFrame(band(-far, -far, far, top));
        below.setFrame(band(-far, bottom, far, far));
        before.setFrame(band(-far, top, left, bottom));
        after.setFrame(band(right, top, far, bottom));
    }
}

const IDENTITY: objc2_core_foundation::CGAffineTransform = objc2_core_foundation::CGAffineTransform {
    a: 1.0,
    b: 0.0,
    c: 0.0,
    d: 1.0,
    tx: 0.0,
    ty: 0.0,
};

fn cg_rect(rect: Rect) -> CGRect {
    CGRect::new(
        CGPoint::new(f64::from(rect.origin.x), f64::from(rect.origin.y)),
        CGSize::new(f64::from(rect.size.width), f64::from(rect.size.height)),
    )
}

fn set_image(layer: &CALayer, image: &CGImage) {
    let object: &CFType = image;
    let object: &AnyObject = object.as_ref();
    // SAFETY: a layer's contents may be a `CGImage`, which it retains.
    unsafe { layer.setContents(Some(object)) };
}

/// The mask as an image whose every channel is how much of the selection shows, which is white at that opacity
/// with its colour premultiplied: only its opacity masks.
fn clear_share_image(mask: &SelectionCoverMask) -> Option<CFRetained<CGImage>> {
    let pixels: Vec<u8> = mask.shown.iter().flat_map(|&shown| [shown; 4]).collect();
    rgba_image(usize::from(mask.width), usize::from(mask.height), &pixels)
}

fn white_pixel() -> Option<CFRetained<CGImage>> {
    rgba_image(1, 1, &[u8::MAX; 4])
}

fn rgba_image(width: usize, height: usize, pixels: &[u8]) -> Option<CFRetained<CGImage>> {
    let data = CFData::from_bytes(pixels);
    let provider = CGDataProvider::with_cf_data(Some(&data))?;
    let space = CGColorSpace::new_device_rgb()?;
    let premultiplied_last = CGBitmapInfo(CGImageAlphaInfo::PremultipliedLast.0);
    // SAFETY: the provider holds width × height pixels of four 8-bit channels, and a null decode array asks for none.
    unsafe {
        CGImage::new(
            width,
            height,
            8,
            32,
            width * 4,
            Some(&space),
            premultiplied_last,
            Some(&provider),
            std::ptr::null(),
            false,
            CGColorRenderingIntent::RenderingIntentDefault,
        )
    }
}
