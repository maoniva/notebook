use drawing::{
    Colour, DisplayItem, DisplayList, FrameRenderer, FrameSize, Group, KeptImageCounts, Layer,
    Path, PathStep,
};
use drawing_skia::{
    CardChoice, GraphicsCardRenderer, GraphicsCardSurface, Image, ImageSize, LayerGroupDrawing,
    NotPresented, ProcessorRenderer, RendererPreparation,
};
use geometry::{Point, Rect, Scale, Turn, Vector};

use crate::display_lists::{PAPER, fill, list, rect};
use stored_images::{DrawnOn, compare_pixels};

use super::{SIZE, page_with_a_paragraph};

const INK: Colour = Colour::opaque(55, 52, 44);
const ROOT: u64 = 1;
const INNER: u64 = 2;
const ROWS: u64 = 3;
const PAGE: Rect = rect(0.0, 0.0, 800.0, 296.0);

const fn layered(items: DisplayList, key: u64, covered: Rect) -> Group {
    Group::new(items).layered(Layer {
        key,
        content_number: 1,
        covered,
    })
}

fn alone(group: Group) -> DisplayList {
    list([DisplayItem::Group(group)])
}

fn spinner_turned(degrees: f32) -> DisplayItem {
    let spokes = Path::new(vec![
        PathStep::MoveTo(Point::new(10.0, 2.0)),
        PathStep::LineTo(Point::new(10.0, 7.0)),
        PathStep::MoveTo(Point::new(18.0, 10.0)),
        PathStep::LineTo(Point::new(13.0, 10.0)),
    ]);
    let items = list([DisplayItem::StrokePath {
        path: spokes,
        width: 2.0,
        colour: INK,
    }]);
    DisplayItem::Group(
        layered(items, INNER, rect(0.0, 0.0, 20.0, 20.0))
            .turned(Turn::new(Point::new(10.0, 10.0), degrees))
            .moved(Vector::new(300.0, 40.0)),
    )
}

fn page_and(inner: DisplayItem) -> Group {
    let mut items = page_with_a_paragraph();
    items.push(inner);
    layered(items, ROOT, PAGE)
}

fn spinner_over_a_still_screen() -> Vec<DisplayList> {
    [0.0, 30.0, 45.0, 90.0]
        .map(|degrees| alone(page_and(spinner_turned(degrees))))
        .into()
}

fn inner_layer_under_a_fading_parent() -> Vec<DisplayList> {
    let inner = layered(
        list([
            fill(rect(0.0, 0.0, 120.0, 60.0), PAPER),
            fill(rect(10.0, 10.0, 60.0, 8.0), INK),
        ]),
        INNER,
        rect(0.0, 0.0, 120.0, 60.0),
    )
    .moved(Vector::new(240.0, 60.0));
    let parent = page_and(DisplayItem::Group(inner));
    [255, 164, 90, 20]
        .map(|opacity| {
            list([
                fill(PAGE, PAPER),
                DisplayItem::Group(parent.clone().faded(opacity)),
            ])
        })
        .into()
}

fn tall_page(offset: f32) -> DisplayList {
    let covered = rect(0.0, 0.0, 400.0, 1200.0);
    let mut items = list([fill(covered, PAPER)]);
    for page in 0..4_u8 {
        items.push(DisplayItem::Group(
            Group::new(page_with_a_paragraph()).moved(Vector::new(0.0, f32::from(page) * 296.0)),
        ));
    }
    alone(layered(items, ROWS, covered).moved(Vector::new(0.0, -offset)))
}

fn scroll_through_bands() -> Vec<DisplayList> {
    [0.0, 60.0, 120.0, 300.0, 580.0, 850.0, 400.0]
        .map(tall_page)
        .into()
}

struct Motion {
    name: &'static str,
    frames: Vec<DisplayList>,
    frames_not_turned: usize,
}

fn spinner_turning() -> Motion {
    Motion {
        name: "a spinner over a still screen",
        frames: spinner_over_a_still_screen(),
        frames_not_turned: 1,
    }
}

fn parent_fading() -> Motion {
    Motion {
        name: "an inner layer under a fading parent",
        frames: inner_layer_under_a_fading_parent(),
        frames_not_turned: 4,
    }
}

fn bands_scrolling() -> Motion {
    Motion {
        name: "a scroll through bands",
        frames: scroll_through_bands(),
        frames_not_turned: 7,
    }
}

fn motions() -> [Motion; 3] {
    [spinner_turning(), parent_fading(), bands_scrolling()]
}

fn renderer_on(choice: CardChoice, layer_group_drawing: LayerGroupDrawing) -> GraphicsCardRenderer {
    let mut renderer = RendererPreparation::start(choice, None).finish().unwrap();
    renderer.set_layer_group_drawing(layer_group_drawing);
    renderer
}

fn keeping_layers(choice: CardChoice) -> GraphicsCardRenderer {
    renderer_on(choice, LayerGroupDrawing::FromKeptImages)
}

fn drawn_by(renderer: &mut GraphicsCardRenderer, frame: &DisplayList, scale: Scale) -> Image {
    let mut surface = renderer.off_screen_surface(SIZE);
    renderer.draw_frame(frame, scale, &mut surface).unwrap();
    surface.last_frame().unwrap()
}

fn drawn_by_the_processor(frame: &DisplayList, scale: Scale) -> Image {
    let mut image = Image::blank(ImageSize::from(SIZE));
    ProcessorRenderer::new()
        .draw_frame(frame, scale, &mut image)
        .unwrap();
    image
}

fn check_both_ways(choice: CardChoice) {
    for Motion {
        name: motion,
        frames,
        ..
    } in motions()
    {
        for scale in [Scale(1.0), Scale(2.0)] {
            let mut each_way = [
                ("straight through", LayerGroupDrawing::StraightThrough),
                ("from layers", LayerGroupDrawing::FromKeptImages),
            ]
            .map(|(way, drawing)| (way, renderer_on(choice, drawing)));
            for (number, frame) in frames.iter().enumerate() {
                let expected = drawn_by_the_processor(frame, scale);
                for (way, renderer) in &mut each_way {
                    let drawn = drawn_by(renderer, frame, scale);
                    let compared = compare_pixels(
                        expected.premultiplied_rgba(),
                        drawn.premultiplied_rgba(),
                        DrawnOn::GraphicsCard,
                    );
                    let place = format!(
                        "{}, {motion}, frame {number} at scale {}, {way}",
                        renderer.card().name,
                        scale.0
                    );
                    println!("{place}: {} pixels differ", compared.differing);
                    assert!(
                        compared.alike,
                        "{place}: {} pixels differ",
                        compared.differing
                    );
                }
            }
        }
    }
}

#[test]
fn both_cards_draw_moving_layers_straight_through_and_from_kept_images_as_the_processor_draws_them()
{
    check_both_ways(CardChoice::GraphicsCard);
    check_both_ways(CardChoice::SoftwareDriver);
}

#[test]
fn a_spinner_and_a_fade_draw_no_kept_image_again_on_the_graphics_card_after_their_first_frame() {
    let mut renderer = keeping_layers(CardChoice::GraphicsCard);
    for Motion {
        name: motion,
        frames,
        ..
    } in [spinner_turning(), parent_fading()]
    {
        for (number, frame) in frames.iter().enumerate().skip(1) {
            drawn_by(&mut renderer, &frames[0], Scale(1.0));
            drawn_by(&mut renderer, frame, Scale(1.0));
            let counts = renderer.kept_image_counts().unwrap();
            assert_eq!(
                (counts.drawn_again, counts.only_composed),
                (0, 2),
                "{motion}, frame {number}"
            );
        }
    }
}

#[test]
fn at_whole_device_pixels_the_graphics_card_composes_what_it_draws_straight_through_but_for_1_in_a_channel()
 {
    let mut straight_through =
        renderer_on(CardChoice::GraphicsCard, LayerGroupDrawing::StraightThrough);
    let mut largest = 0;
    let mut most_pixels = 0;
    for scale in [Scale(1.0), Scale(2.0)] {
        let mut from_layers = keeping_layers(CardChoice::GraphicsCard);
        for Motion {
            name: motion,
            frames,
            frames_not_turned,
        } in motions()
        {
            for (number, frame) in frames.iter().take(frames_not_turned).enumerate() {
                let expected = drawn_by(&mut straight_through, frame, scale);
                let composed = drawn_by(&mut from_layers, frame, scale);
                let differences: Vec<u8> = (expected.premultiplied_rgba().chunks(4))
                    .zip(composed.premultiplied_rgba().chunks(4))
                    .filter_map(|(one, other)| {
                        let of_channels = one.iter().zip(other).map(|(a, b)| a.abs_diff(*b));
                        of_channels.max().filter(|difference| *difference > 0)
                    })
                    .collect();
                let most = differences.iter().copied().max().unwrap_or(0);
                println!(
                    "{motion}, frame {number} at scale {}: {} pixels differ, by at most {most}",
                    scale.0,
                    differences.len()
                );
                largest = largest.max(most);
                most_pixels = most_pixels.max(differences.len());
            }
        }
    }
    assert!(largest <= 1, "a channel differs by {largest}");
    assert!(most_pixels <= 511, "{most_pixels} pixels differ");
}

fn still_frame() -> DisplayList {
    let inner = rect(0.0, 0.0, 20.0, 10.0);
    let covered = rect(0.0, 0.0, 100.0, 50.0);
    alone(layered(
        list([
            fill(covered, PAPER),
            DisplayItem::Group(layered(list([fill(inner, INK)]), INNER, inner)),
        ]),
        ROOT,
        covered,
    ))
}

fn draw_on(
    renderer: &mut GraphicsCardRenderer,
    surface: &mut GraphicsCardSurface,
) -> KeptImageCounts {
    renderer
        .draw_frame(&still_frame(), Scale(1.0), surface)
        .unwrap();
    renderer.kept_image_counts().unwrap()
}

const BYTES_OF_THE_STILL_FRAME: usize = 100 * 50 * 4 + 20 * 10 * 4;
const DRAWN_FOR_THE_FIRST_TIME: KeptImageCounts = KeptImageCounts {
    drawn_again: 2,
    drawn_ahead: 0,
    only_composed: 0,
    bytes_kept: BYTES_OF_THE_STILL_FRAME,
};

fn swapchain_that_needs_no_screen(renderer: &GraphicsCardRenderer) -> GraphicsCardSurface {
    renderer.surface_on_no_window(SIZE).unwrap()
}

#[test]
fn a_swapchain_made_again_keeps_the_kept_images() {
    let mut renderer = keeping_layers(CardChoice::SoftwareDriver);
    let mut surface = swapchain_that_needs_no_screen(&renderer);
    assert_eq!(
        draw_on(&mut renderer, &mut surface),
        DRAWN_FOR_THE_FIRST_TIME
    );

    let larger = FrameSize {
        width: 900,
        height: 400,
    };
    surface.set_size(larger);
    let after = draw_on(&mut renderer, &mut surface);

    assert_eq!(surface.size(), larger);
    assert_eq!((after.drawn_again, after.only_composed), (0, 2));
}

#[test]
fn giving_up_the_graphics_card_lets_go_of_every_kept_image_and_draws_no_more() {
    let mut renderer = keeping_layers(CardChoice::SoftwareDriver);
    let mut surface = renderer.off_screen_surface(SIZE);
    assert_eq!(
        draw_on(&mut renderer, &mut surface),
        DRAWN_FOR_THE_FIRST_TIME
    );

    renderer.give_up_the_graphics_card();

    assert_eq!(renderer.kept_image_counts().unwrap().bytes_kept, 0);
    let not_drawn = renderer.draw_frame(&still_frame(), Scale(1.0), &mut surface);
    assert!(not_drawn.unwrap_err().needs_another_renderer());
}

#[test]
fn a_frame_skia_fails_to_draw_lets_go_of_every_kept_image_and_the_next_draws_them_again() {
    let mut renderer = keeping_layers(CardChoice::SoftwareDriver);
    let mut surface = renderer.off_screen_surface(SIZE);
    draw_on(&mut renderer, &mut surface);
    let mut larger_than_any_texture = renderer.off_screen_surface(FrameSize {
        width: u16::MAX,
        height: u16::MAX,
    });

    let not_drawn = renderer.draw_frame(&still_frame(), Scale(1.0), &mut larger_than_any_texture);

    assert!(matches!(not_drawn, Err(NotPresented::Refused(_))));
    assert_eq!(renderer.kept_image_counts().unwrap().bytes_kept, 0);
    assert_eq!(
        draw_on(&mut renderer, &mut surface),
        DRAWN_FOR_THE_FIRST_TIME
    );
}
