use drawing::{
    Colour, DisplayItem, DisplayList, FrameRenderer, FrameSize, Group, KeptImageCounts, Layer,
    Path, PathStep,
};
use drawing_skia::{
    CardChoice, GraphicsCardRenderer, GraphicsCardSurface, Image, ImageSize, LayerGroupDrawing,
    ProcessorRenderer, RendererPreparation,
};
use geometry::{Point, Rect, Scale, Size, Turn, Vector};
use stored_images::{DrawnOn, compare_pixels};

use super::{SIZE, page_with_a_paragraph};

const PAPER: Colour = Colour::opaque(255, 254, 252);
const INK: Colour = Colour::opaque(55, 52, 44);
const ROOT: u64 = 1;
const INNER: u64 = 2;
const ROWS: u64 = 3;
const PAGE: Rect = rect(0.0, 0.0, 800.0, 296.0);

const fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
    Rect::new(Point::new(x, y), Size::new(width, height))
}

const fn fill(rect: Rect, colour: Colour) -> DisplayItem {
    DisplayItem::FillRect { rect, colour }
}

fn list(items: impl IntoIterator<Item = DisplayItem>) -> DisplayList {
    let mut display_list = DisplayList::new();
    for item in items {
        display_list.push(item);
    }
    display_list
}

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

fn motions() -> [(&'static str, Vec<DisplayList>); 3] {
    [
        (
            "a spinner over a still screen",
            spinner_over_a_still_screen(),
        ),
        (
            "an inner layer under a fading parent",
            inner_layer_under_a_fading_parent(),
        ),
        ("a scroll through bands", scroll_through_bands()),
    ]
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
    for (motion, frames) in motions() {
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
    for (motion, frames) in motions().into_iter().take(2) {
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
    for scale in [Scale(1.0), Scale(2.0)] {
        let mut from_layers = keeping_layers(CardChoice::GraphicsCard);
        for (motion, frames) in motions() {
            let unturned = if motion.contains("spinner") {
                1
            } else {
                frames.len()
            };
            for (number, frame) in frames.iter().take(unturned).enumerate() {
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
            }
        }
    }
    assert_eq!(largest, 1);
}

fn still_page() -> DisplayList {
    alone(page_and(spinner_turned(0.0)))
}

fn draw_on(
    renderer: &mut GraphicsCardRenderer,
    surface: &mut GraphicsCardSurface,
) -> Option<KeptImageCounts> {
    renderer
        .draw_frame(&still_page(), Scale(1.0), surface)
        .unwrap();
    renderer.kept_image_counts()
}

#[test]
fn a_swapchain_made_again_keeps_the_kept_images() {
    let mut renderer = keeping_layers(CardChoice::SoftwareDriver);
    let mut surface = renderer.surface_on_no_window(SIZE).unwrap();
    let first = draw_on(&mut renderer, &mut surface).unwrap();
    assert_eq!((first.drawn_again, first.only_composed), (2, 0));

    let larger = FrameSize {
        width: 900,
        height: 400,
    };
    surface.set_size(larger);
    let after = draw_on(&mut renderer, &mut surface).unwrap();

    assert_eq!(surface.size(), larger);
    assert_eq!((after.drawn_again, after.only_composed), (0, 2));
}

#[test]
fn giving_up_the_skia_context_lets_go_of_every_kept_image_and_a_renderer_made_again_draws_them_again()
 {
    let mut renderer = keeping_layers(CardChoice::SoftwareDriver);
    let mut surface = renderer.off_screen_surface(SIZE);
    let kept = draw_on(&mut renderer, &mut surface).unwrap();
    assert!(kept.bytes_kept > 0);

    renderer.give_up_the_graphics_card();

    assert_eq!(renderer.kept_image_counts().unwrap().bytes_kept, 0);
    let not_drawn = renderer.draw_frame(&still_page(), Scale(1.0), &mut surface);
    assert!(not_drawn.unwrap_err().needs_another_renderer());
    let mut made_again = keeping_layers(CardChoice::SoftwareDriver);
    let mut surface = made_again.off_screen_surface(SIZE);
    let after = draw_on(&mut made_again, &mut surface).unwrap();
    assert_eq!((after.drawn_again, after.only_composed), (2, 0));
}
