use std::path::Path;
use std::time::{Duration, Instant};

use drawing::{
    Colour, DisplayItem, DisplayList, FrameSize, Group, PasteControlColours, PlatformView,
    PlatformViewSlot,
};
use drawing_skia::{Image, RendererPreparation, SurfaceFault, TextureLike};
use geometry::{Point, Rect, Scale, Size};
use host_apple::{
    AreaSurfaces, DrawnOntoSurfaces, FinishedFrames, LayerDrawing, NotPresented, WarmUpStep,
    WarmUpViewDrawn,
};
use host_contract::{Frame, SheetFrame};
use host_shared::FrameLog;
use objc2_metal::MTLPixelFormat;
use objc2_quartz_core::CAMetalLayer;
use text_layout::{EmojiSizing, FontFamily, Fonts, Paragraph, ParagraphStyle, TextColours};

use crate::layer_drawing_support::{layer_drawing, read_back};

const APPLE_COLOR_EMOJI: &str = "/System/Library/Fonts/Apple Color Emoji.ttc";
const SIZE: FrameSize = FrameSize {
    width: 40,
    height: 20,
};

const fn frame(display_list: DisplayList) -> Frame {
    Frame {
        size: Size::new(20.0, 10.0),
        scale: Scale(2.0),
        display_list,
        sheet: None,
    }
}

fn last_frame_drawn(display_list: DisplayList) -> Image {
    read_back(&frame(display_list), SIZE)
}

fn pixel(image: &Image, x: usize, y: usize) -> [u8; 4] {
    let start = (y * usize::from(image.width()) + x) * 4;
    image.premultiplied_rgba()[start..start + 4]
        .try_into()
        .unwrap()
}

#[test]
fn a_frame_presented_on_the_layer_fills_its_rectangles_at_the_scale_and_leaves_the_rest_clear() {
    let mut display_list = DisplayList::new();
    display_list.push(DisplayItem::FillRect {
        rect: Rect::new(Point::new(0.0, 0.0), Size::new(10.0, 5.0)),
        colour: Colour::opaque(200, 0, 0),
    });

    let image = last_frame_drawn(display_list);

    assert_eq!((image.width(), image.height()), (40, 20));
    assert_eq!(pixel(&image, 0, 0), [200, 0, 0, 255]);
    assert_eq!(pixel(&image, 19, 9), [200, 0, 0, 255]);
    assert_eq!(pixel(&image, 20, 9), [0, 0, 0, 0]);
    assert_eq!(pixel(&image, 0, 10), [0, 0, 0, 0]);
}

fn filled(colour: Colour) -> DisplayList {
    let mut display_list = DisplayList::new();
    display_list.push(DisplayItem::FillRect {
        rect: Rect::new(Point::new(0.0, 0.0), Size::new(20.0, 10.0)),
        colour,
    });
    display_list
}

const PASTE_CONTROL: PlatformView = PlatformView::PasteControl(PasteControlColours {
    ink: Colour::WHITE,
    fill: Colour::BLACK,
});

const fn slot(view: PlatformView, rect: Rect) -> DisplayItem {
    DisplayItem::PlatformViewSlot(PlatformViewSlot {
        view,
        rect,
        takes_presses: true,
    })
}

const fn red(x: f32, y: f32, width: f32, height: f32) -> DisplayItem {
    DisplayItem::FillRect {
        rect: Rect::new(Point::new(x, y), Size::new(width, height)),
        colour: Colour::opaque(200, 0, 0),
    }
}

const LARGE: Size = Size::new(400.0, 800.0);

fn large_frame(items: &[DisplayItem]) -> Frame {
    let mut display_list = DisplayList::new();
    for item in items {
        display_list.push(item.clone());
    }
    Frame {
        size: LARGE,
        scale: Scale(2.0),
        display_list,
        sheet: None,
    }
}

const LARGE_IN_DEVICE_PIXELS: FrameSize = FrameSize {
    width: 800,
    height: 1600,
};

const NOTE: Rect = Rect::new(Point::new(0.0, 0.0), LARGE);

fn draw_large(drawing: &mut LayerDrawing, items: &[DisplayItem]) -> DrawnOntoSurfaces {
    drawing
        .draw(&large_frame(items), LARGE_IN_DEVICE_PIXELS)
        .expect("the frame is presented")
}

#[derive(Debug, PartialEq)]
struct Shown {
    views_under: usize,
    frame: (f64, f64, f64, f64),
    drawable_size: (f64, f64),
    depth: f64,
}

fn shown(surfaces: &AreaSurfaces) -> Vec<Shown> {
    (surfaces.upper())
        .map(|upper| {
            assert!(!upper.layer.isHidden());
            let frame = upper.layer.frame();
            let drawable = upper.layer.drawableSize();
            Shown {
                views_under: upper.views_under.len(),
                frame: (
                    frame.origin.x,
                    frame.origin.y,
                    frame.size.width,
                    frame.size.height,
                ),
                drawable_size: (drawable.width, drawable.height),
                depth: upper.layer.zPosition(),
            }
        })
        .collect()
}

fn layers(surfaces: &AreaSurfaces) -> Vec<*const CAMetalLayer> {
    (surfaces.upper())
        .map(|upper| std::ptr::from_ref(upper.layer))
        .collect()
}

#[test]
fn what_lies_over_a_platform_view_is_drawn_onto_a_surface_of_about_its_own_size() {
    let mut drawing = layer_drawing();

    let drawn = draw_large(
        &mut drawing,
        &[
            slot(PlatformView::SelectionViews, NOTE),
            red(20.0, 700.0, 360.0, 50.0),
            slot(PASTE_CONTROL, rect_of_paste_control()),
            red(110.0, 710.0, 10.0, 10.0),
        ],
    );

    assert_eq!(drawn.surfaces, 3);
    assert_eq!(drawn.new_faults, []);
    assert_eq!(
        shown(drawing.app_area()),
        [
            Shown {
                views_under: 1,
                frame: (20.0, 700.0, 384.0, 64.0),
                drawable_size: (768.0, 128.0),
                depth: 0.0,
            },
            Shown {
                views_under: 2,
                frame: (110.0, 710.0, 64.0, 64.0),
                drawable_size: (128.0, 128.0),
                depth: 1.0,
            }
        ]
    );
}

const fn rect_of_paste_control() -> Rect {
    Rect::new(Point::new(100.0, 705.0), Size::new(60.0, 38.0))
}

#[test]
fn a_surface_no_longer_needed_is_hidden_and_used_again_by_a_later_frame() {
    let mut drawing = layer_drawing();
    let note = slot(PlatformView::SelectionViews, NOTE);
    let toolbar = red(20.0, 700.0, 360.0, 50.0);

    let _ = draw_large(&mut drawing, &[note.clone(), toolbar.clone()]);
    let toolbar_layer = layers(drawing.app_area());
    let away = draw_large(&mut drawing, std::slice::from_ref(&note));
    let layers_away = layers(drawing.app_area());
    // SAFETY: the drawing keeps the layer of the first frame for as long as it lives.
    let hidden_while_away = unsafe { &*toolbar_layer[0] }.isHidden();
    let _ = draw_large(&mut drawing, &[note, toolbar]);

    assert_eq!(
        (away.surfaces, layers_away, hidden_while_away),
        (1, vec![], true)
    );
    assert_eq!(layers(drawing.app_area()), toolbar_layer);
}

#[test]
fn a_frame_with_no_platform_view_is_drawn_onto_the_main_surface_alone() {
    let mut drawing = layer_drawing();

    let drawn = draw_large(&mut drawing, &[red(20.0, 700.0, 360.0, 50.0)]);

    assert_eq!(drawn.surfaces, 1);
    assert_eq!(shown(drawing.app_area()), []);
}

#[test]
fn what_the_surfaces_cannot_do_is_told_once_until_a_frame_can_do_it() {
    let mut drawing = layer_drawing();
    let mut fading = DisplayList::new();
    for item in [
        red(0.0, 0.0, 200.0, 30.0),
        slot(
            PASTE_CONTROL,
            Rect::new(Point::new(0.0, 0.0), Size::new(60.0, 30.0)),
        ),
        red(10.0, 0.0, 20.0, 20.0),
    ] {
        fading.push(item);
    }
    let fading = DisplayItem::Group(Group::new(fading).faded(100));
    let mut new_faults = |items: &[DisplayItem]| draw_large(&mut drawing, items).new_faults;

    assert_eq!(
        new_faults(std::slice::from_ref(&fading)),
        [SurfaceFault::GroupFadedInParts]
    );
    assert_eq!(new_faults(std::slice::from_ref(&fading)), []);
    assert_eq!(new_faults(&[]), []);
    assert_eq!(new_faults(&[fading]), [SurfaceFault::GroupFadedInParts]);
}

#[test]
fn a_sheet_has_surfaces_of_its_own_the_main_one_as_large_as_the_sheet() {
    let mut drawing = layer_drawing();
    let mut surfaces = drawing.sheet_surfaces();
    let sheet = SheetFrame {
        size: Size::new(400.0, 300.0),
        display_list: large_frame(&[
            slot(PlatformView::SelectionViews, NOTE),
            red(0.0, 0.0, 400.0, 50.0),
        ])
        .display_list,
    };

    let drawn = drawing
        .draw_sheet(&sheet, Scale(2.0), &mut surfaces)
        .expect("the sheet is presented");

    assert_eq!(drawn.surfaces, 2);
    let main = surfaces.main().frame();
    assert_eq!((main.size.width, main.size.height), (400.0, 300.0));
    assert_eq!(shown(&surfaces)[0].frame, (0.0, 0.0, 448.0, 64.0));
    assert_eq!(shown(drawing.app_area()), []);
}

#[test]
fn the_last_frame_is_read_back_when_asked_for_and_is_the_last_one_presented() {
    let mut drawing = layer_drawing();
    drawing.keep_frames_readable();

    for colour in [Colour::opaque(200, 0, 0), Colour::opaque(0, 0, 200)] {
        drawing
            .draw(&frame(filled(colour)), SIZE)
            .expect("the frame is presented");
    }
    let first_read = drawing.last_frame().expect("the frame is read back");
    let second_read = drawing.last_frame().expect("the frame is kept");
    let larger = Frame {
        size: Size::new(30.0, 15.0),
        ..frame(filled(Colour::opaque(0, 200, 0)))
    };
    drawing
        .draw(
            &larger,
            FrameSize {
                width: 60,
                height: 30,
            },
        )
        .expect("the frame is presented");
    let after_a_larger_frame = drawing.last_frame().expect("the frame is read back");

    assert_eq!((first_read.width(), first_read.height()), (40, 20));
    assert_eq!(pixel(&first_read, 39, 19), [0, 0, 200, 255]);
    assert_eq!((second_read.width(), second_read.height()), (40, 20));
    assert_eq!(pixel(&second_read, 39, 19), [0, 0, 200, 255]);
    assert_eq!(
        (after_a_larger_frame.width(), after_a_larger_frame.height()),
        (60, 30)
    );
    assert_eq!(pixel(&after_a_larger_frame, 39, 19), [0, 200, 0, 255]);
    assert_eq!(pixel(&after_a_larger_frame, 59, 29), [0, 0, 0, 0]);
}

#[test]
fn a_layer_whose_frames_are_not_kept_readable_keeps_no_last_frame() {
    let mut drawing = layer_drawing();

    drawing
        .draw(&frame(DisplayList::new()), SIZE)
        .expect("the frame is presented");

    assert!(drawing.last_frame().is_none());
}

#[test]
fn apple_color_emoji_is_drawn_in_colour_by_core_text_from_its_file() {
    let mut fonts = Fonts::bundled();
    fonts.add_emoji_font(Path::new(APPLE_COLOR_EMOJI), EmojiSizing::CoreText);
    let style = ParagraphStyle {
        family: FontFamily::Inter,
        font_size: 14,
        line_height: 18,
        weight: 400,
        bold_weight: 700,
    };
    let paragraph = fonts.lay_out_paragraph(Paragraph::plain("😀", style), 40);
    let mut display_list = DisplayList::new();
    paragraph.draw(
        Point::default(),
        TextColours {
            ink: Colour::BLACK,
            highlight: Colour::WHITE,
        },
        &mut display_list,
    );

    let image = last_frame_drawn(display_list);

    let yellow = image
        .premultiplied_rgba()
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|[red, green, blue, alpha]| {
            *alpha == 255 && *red > 200 && *green > 150 && *blue < 100
        })
        .count();
    assert!(yellow > 100, "{yellow} yellow pixels");
}

#[test]
fn a_warm_up_is_drawn_off_the_screen_and_presents_nothing() {
    let mut drawing = layer_drawing();
    drawing.keep_frames_readable();
    let mut display_list = DisplayList::new();
    display_list.push(DisplayItem::FillRect {
        rect: Rect::new(Point::new(0.0, 0.0), Size::new(10.0, 5.0)),
        colour: Colour::opaque(200, 0, 0),
    });

    let drawn = drawing.warm_up(&display_list, Scale(2.0), SIZE);

    assert!(drawn.is_ok(), "{drawn:?}");
    assert!(drawing.last_frame().is_none());
    assert_eq!(drawing.finished_frames(), FinishedFrames::default());
}

#[test]
fn a_frame_presented_is_reported_once_the_graphics_card_has_finished_it() {
    let mut drawing = layer_drawing();
    let mut display_list = DisplayList::new();
    display_list.push(DisplayItem::FillRect {
        rect: Rect::new(Point::new(0.0, 0.0), Size::new(10.0, 5.0)),
        colour: Colour::opaque(200, 0, 0),
    });
    drawing
        .draw(&frame(display_list), SIZE)
        .expect("the frame is presented");

    let deadline = Instant::now() + Duration::from_secs(2);
    let mut finished = drawing.finished_frames().finished;
    while finished.is_empty() && Instant::now() < deadline {
        std::thread::yield_now();
        finished = drawing.finished_frames().finished;
    }

    assert_eq!(finished.len(), 1);
    assert!(
        finished[0].drawing > Duration::ZERO && finished[0].drawing < Duration::from_secs(2),
        "{finished:?}"
    );
    assert_eq!(drawing.finished_frames(), FinishedFrames::default());
}

#[test]
fn a_frame_still_awaiting_the_graphics_card_when_eight_newer_wait_is_counted_lost() {
    let mut drawing = layer_drawing();
    let mut presented = 0;
    let mut lost = 0;
    let mut finished = 0;
    while presented < 40 {
        drawing
            .draw(&frame(DisplayList::new()), SIZE)
            .expect("the frame is presented");
        presented += 1;
        if presented % 20 == 0 {
            let frames = drawing.finished_frames();
            lost += frames.lost;
            finished += frames.finished.len();
        }
    }
    let deadline = Instant::now() + Duration::from_secs(2);
    while finished + usize::try_from(lost).unwrap() < 40 && Instant::now() < deadline {
        let frames = drawing.finished_frames();
        lost += frames.lost;
        finished += frames.finished.len();
    }

    assert_eq!(finished + usize::try_from(lost).unwrap(), 40);
    assert!(lost >= 12, "{lost} lost");
}

#[test]
fn every_frame_presented_is_reported_once_the_graphics_card_is_waited_for() {
    let mut drawing = layer_drawing();
    for _ in 0..3 {
        drawing
            .draw(&frame(DisplayList::new()), SIZE)
            .expect("the frame is presented");
    }

    let frames = drawing.wait_for_the_graphics_card();

    assert_eq!((frames.finished.len(), frames.lost), (3, 0));
    assert_eq!(drawing.finished_frames(), FinishedFrames::default());
}

#[test]
fn an_off_screen_texture_larger_than_every_apple_device_draws_is_refused() {
    let renderer = RendererPreparation::start()
        .finish()
        .expect("the Mac's graphics card draws");

    let refused = renderer.off_screen_texture(FrameSize {
        width: 8_193,
        height: 10,
    });

    assert!(refused.is_none());
}

#[test]
fn an_off_screen_texture_made_like_a_layer_s_drawable_takes_its_size_and_pixel_format() {
    let renderer = RendererPreparation::start()
        .finish()
        .expect("the Mac's graphics card draws");
    let like = TextureLike {
        size: SIZE,
        pixel_format: MTLPixelFormat::RGBA16Float,
    };

    let made = renderer.off_screen_texture_like(like);

    assert_eq!(made.map(|texture| texture.like()), Some(like));
}

fn filled_in(colour: Colour, number: usize) -> (usize, DisplayList) {
    let mut display_list = DisplayList::new();
    display_list.push(DisplayItem::FillRect {
        rect: Rect::new(Point::new(0.0, 0.0), Size::new(10.0, 5.0)),
        colour,
    });
    (number, display_list)
}

fn drawn_number(step: &WarmUpStep) -> Option<usize> {
    step.drawn.as_ref().map(|drawn| drawn.number)
}

#[test]
fn a_warm_up_step_draws_on_the_calling_thread_only_a_view_another_thread_readied_first() {
    let mut drawing = layer_drawing();
    let (readied, each_readied) = std::sync::mpsc::channel();
    let wake = move || {
        let _ = readied.send(());
    };
    let mut views = [
        filled_in(Colour::opaque(200, 0, 0), 0),
        filled_in(Colour::opaque(0, 0, 200), 1),
    ]
    .into_iter();
    let mut step = |drawing: &mut LayerDrawing| {
        drawing.warm_up_step(|| views.next(), Scale(2.0), SIZE, wake.clone())
    };

    let first = step(&mut drawing);
    each_readied
        .recv_timeout(Duration::from_secs(20))
        .expect("the other thread readies view 0");
    let second = step(&mut drawing);
    each_readied
        .recv_timeout(Duration::from_secs(20))
        .expect("the other thread readies view 1");
    let third = step(&mut drawing);

    assert_eq!(drawn_number(&first), None);
    assert!(!first.ended);
    assert_eq!(drawn_number(&second), Some(0));
    assert!(
        second
            .drawn
            .as_ref()
            .is_some_and(|drawn| drawn.drawn_on_its_own_thread)
    );
    assert!(!second.ended);
    assert_eq!(drawn_number(&third), Some(1));
    assert!(third.ended);
    assert!(drawing.last_frame().is_none());
}

#[derive(Clone, Default)]
struct WrittenLines(std::rc::Rc<std::cell::RefCell<Vec<u8>>>);

impl std::io::Write for WrittenLines {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.borrow_mut().extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn written_without_times(step: &WarmUpStep) -> Vec<String> {
    let written = WrittenLines::default();
    step.write_to(&FrameLog::writing_to(
        Instant::now(),
        Box::new(written.clone()),
    ));
    let text = String::from_utf8(written.0.borrow().clone()).expect("the log is text");
    text.lines()
        .map(|line| {
            let (happening, rest) = line
                .split_once(": since_start_ms=")
                .expect("the line has its times");
            let after_times = rest
                .split_once(" unix_ms=")
                .and_then(|(_, after)| after.split_once(' '));
            format!(
                "{happening}: {}",
                after_times.map_or("", |(_, details)| details)
            )
        })
        .collect()
}

#[test]
fn a_warm_up_step_writes_a_view_its_own_thread_did_not_draw_first_as_not_readied() {
    let step = WarmUpStep {
        drawn: Some(WarmUpViewDrawn {
            number: 24,
            took: Ok(Duration::from_micros(310_250)),
            drawn_on_its_own_thread: false,
        }),
        ended: false,
    };

    assert_eq!(
        written_without_times(&step),
        [
            "warm-up not readied: number=24",
            "warm-up drawn: number=24 ms=310.250"
        ]
    );
}

#[test]
fn a_warm_up_step_writes_a_view_readied_first_and_the_end_of_the_warm_up() {
    let step = WarmUpStep {
        drawn: Some(WarmUpViewDrawn {
            number: 25,
            took: Err(NotPresented::NoDrawable),
            drawn_on_its_own_thread: true,
        }),
        ended: true,
    };

    assert_eq!(
        written_without_times(&step),
        [
            "warm-up drawn: number=25 reason=no_drawable",
            "warm-up ended: "
        ]
    );
}
