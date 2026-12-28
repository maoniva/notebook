use drawing::{Colour, DisplayItem, DisplayList, FrameSize};
use geometry::{Point, Rect, Scale, Size};
use host_contract::Frame;
use interface_kit::continuous_corner_path;
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_core_graphics::{CGBitmapContextCreate, CGColor, CGColorSpace, CGImageAlphaInfo};
use objc2_quartz_core::{
    CALayer, CALayerCornerCurve, kCACornerCurveCircular, kCACornerCurveContinuous,
};

use crate::layer_drawing_support::read_back;

const SIDE: u16 = 400;
const RADIUS: u16 = 100;

fn coverage_of_our_path() -> Vec<u8> {
    let size = Size::new(f32::from(SIDE), f32::from(SIDE));
    let mut display_list = DisplayList::new();
    display_list.push(DisplayItem::FillPath {
        path: continuous_corner_path(Rect::new(Point::new(0.0, 0.0), size), f32::from(RADIUS)),
        colour: Colour::opaque(255, 255, 255),
    });
    let frame = Frame {
        size,
        scale: Scale(1.0),
        display_list,
        sheet: None,
    };
    let image = read_back(
        &frame,
        FrameSize {
            width: SIDE.into(),
            height: SIDE.into(),
        },
    );
    coverage_of(image.premultiplied_rgba())
}

fn coverage_of_a_core_animation_layer(corner_curve: &CALayerCornerCurve) -> Vec<u8> {
    let layer = CALayer::new();
    layer.setFrame(CGRect::new(
        CGPoint::new(0.0, 0.0),
        CGSize::new(f64::from(SIDE), f64::from(SIDE)),
    ));
    layer.setBackgroundColor(Some(&CGColor::new_srgb(1.0, 1.0, 1.0, 1.0)));
    layer.setCornerRadius(f64::from(RADIUS));
    layer.setCornerCurve(corner_curve);
    let side = usize::from(SIDE);
    let mut pixels = vec![0_u8; side * side * 4];
    let colours = CGColorSpace::new_device_rgb();
    // SAFETY: the buffer holds `side` rows of `side` pixels of four bytes, as the sizes given say, and outlives the
    // context.
    let context = unsafe {
        CGBitmapContextCreate(
            pixels.as_mut_ptr().cast(),
            side,
            side,
            8,
            side * 4,
            colours.as_deref(),
            CGImageAlphaInfo::PremultipliedLast.0,
        )
    }
    .expect("the context is made");
    layer.renderInContext(&context);
    drop(context);
    coverage_of(&pixels)
}

fn coverage_of(premultiplied_rgba: &[u8]) -> Vec<u8> {
    premultiplied_rgba
        .chunks_exact(4)
        .map(|pixel| pixel[3])
        .collect()
}

fn greatest_difference(ours: &[u8], theirs: &[u8]) -> u8 {
    assert_eq!(ours.len(), theirs.len());
    ours.iter()
        .zip(theirs)
        .map(|(ours, theirs)| ours.abs_diff(*theirs))
        .max()
        .expect("the shape has pixels")
}

#[test]
fn a_continuous_corner_covers_each_pixel_as_core_animation_does_to_a_third_and_a_round_one_does_not()
 {
    let ours = coverage_of_our_path();
    // SAFETY: both are constants Core Animation exports and never changes.
    let (continuous, circular) = unsafe { (kCACornerCurveContinuous, kCACornerCurveCircular) };

    assert!(greatest_difference(&ours, &coverage_of_a_core_animation_layer(continuous)) <= 85);
    assert_eq!(
        greatest_difference(&ours, &coverage_of_a_core_animation_layer(circular)),
        255
    );
}
