use drawing::{Colour, DisplayItem, DisplayList, FrameSize};
use drawing_skia::RendererPreparation;
use geometry::{Point, Rect, Scale, Size};
use host_apple::LayerDrawing;
use host_contract::Frame;
use interface_kit::continuous_corner_path;
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_core_graphics::{CGBitmapContextCreate, CGColor, CGColorSpace, CGImageAlphaInfo};
use objc2_quartz_core::{
    CALayer, CALayerCornerCurve, kCACornerCurveCircular, kCACornerCurveContinuous,
};

const SIDE: usize = 400;
const RADIUS: u16 = 100;

fn coverage_of_our_path() -> Vec<u8> {
    let side = 400.0;
    let mut display_list = DisplayList::new();
    display_list.push(DisplayItem::FillPath {
        path: continuous_corner_path(
            Rect::new(Point::new(0.0, 0.0), Size::new(side, side)),
            f32::from(RADIUS),
        ),
        colour: Colour::opaque(255, 255, 255),
    });
    let mut drawing = LayerDrawing::new(
        RendererPreparation::start()
            .finish()
            .expect("the Mac's graphics card draws"),
    );
    drawing.keep_frames_readable();
    drawing
        .draw(
            &Frame {
                size: Size::new(side, side),
                scale: Scale(1.0),
                display_list,
            },
            FrameSize {
                width: 400,
                height: 400,
            },
        )
        .expect("the frame is presented");
    let image = drawing.last_frame().expect("the frame is read back");
    image
        .premultiplied_rgba()
        .chunks_exact(4)
        .map(|pixel| pixel[3])
        .collect()
}

fn coverage_of_core_animations(corner_curve: &CALayerCornerCurve) -> Vec<u8> {
    let layer = CALayer::new();
    layer.setFrame(CGRect::new(
        CGPoint::new(0.0, 0.0),
        CGSize::new(400.0, 400.0),
    ));
    layer.setBackgroundColor(Some(&CGColor::new_srgb(1.0, 1.0, 1.0, 1.0)));
    layer.setCornerRadius(f64::from(RADIUS));
    layer.setCornerCurve(corner_curve);
    let mut pixels = vec![0_u8; SIDE * SIDE * 4];
    let colours = CGColorSpace::new_device_rgb();
    // SAFETY: the buffer holds 400 rows of 400 pixels of four bytes, as the sizes given say, and outlives the context.
    let context = unsafe {
        CGBitmapContextCreate(
            pixels.as_mut_ptr().cast(),
            SIDE,
            SIDE,
            8,
            SIDE * 4,
            colours.as_deref(),
            CGImageAlphaInfo::PremultipliedLast.0,
        )
    }
    .expect("the context is made");
    layer.renderInContext(&context);
    drop(context);
    pixels.chunks_exact(4).map(|pixel| pixel[3]).collect()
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
fn a_continuous_corner_covers_each_pixel_as_core_animations_does_to_a_third_and_a_round_one_does_not()
 {
    let ours = coverage_of_our_path();
    // SAFETY: both are names `Core Animation` exports and never changes.
    let (continuous, circular) = unsafe { (kCACornerCurveContinuous, kCACornerCurveCircular) };

    assert!(greatest_difference(&ours, &coverage_of_core_animations(continuous)) <= 85);
    assert_eq!(
        greatest_difference(&ours, &coverage_of_core_animations(circular)),
        255
    );
}
