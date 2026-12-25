use drawing::{DisplayItem, DisplayList, FrameRenderer, Group, Layer};
use drawing_skia::{CardChoice, LayerGroupDrawing, RendererPreparation};
use geometry::{Point, Scale, Scaling, Turn, Vector};

use super::{CLIPPED_FRAME_SIZE, INK, rect};

fn alone(item: DisplayItem) -> DisplayList {
    let mut alone = DisplayList::new();
    alone.push(item);
    alone
}

fn filled_rect() -> DisplayList {
    alone(DisplayItem::FillRect {
        rect: rect(10.0, 10.0, 60.0, 40.0),
        colour: INK,
    })
}

fn clipped(corner_radius: f32, items: DisplayList) -> DisplayList {
    alone(DisplayItem::Clip {
        rect: rect(20.0, 20.0, 200.0, 100.0),
        corner_radius,
        items,
    })
}

type Composed = (&'static str, u8, DisplayList);

fn composed_whole() -> Vec<Composed> {
    let layer_group = Group::new(filled_rect()).layered(Layer {
        key: 1,
        content_number: 1,
        covered: rect(10.0, 10.0, 60.0, 40.0),
    });
    let whole = alone(DisplayItem::Group(layer_group.clone()));
    let about = Point::new(40.0, 30.0);
    vec![
        ("whole", 255, whole.clone()),
        ("cut by a clip", 255, clipped(0.0, whole.clone())),
        ("crossed by a rounded corner", 255, clipped(18.0, whole)),
        (
            "faded",
            90,
            alone(DisplayItem::Group(layer_group.clone().faded(90))),
        ),
        (
            "moved by part of a device pixel",
            255,
            alone(DisplayItem::Group(
                layer_group.clone().moved(Vector::new(5.25, 3.5)),
            )),
        ),
        (
            "scaled",
            255,
            alone(DisplayItem::Group(
                layer_group.clone().scaled(Scaling::new(about, 0.9)),
            )),
        ),
        (
            "turned",
            255,
            alone(DisplayItem::Group(
                layer_group.turned(Turn::new(about, 70.0)),
            )),
        ),
    ]
}

fn composed_in_bands() -> Vec<Composed> {
    let tall = rect(10.0, 10.0, 60.0, 2000.0);
    let in_bands = Group::new(alone(DisplayItem::FillRect {
        rect: tall,
        colour: INK,
    }))
    .layered(Layer {
        key: 2,
        content_number: 1,
        covered: tall,
    });
    vec![
        (
            "in bands",
            255,
            alone(DisplayItem::Group(
                in_bands.clone().moved(Vector::new(0.0, -220.0)),
            )),
        ),
        (
            "in bands moved by part of a device pixel",
            255,
            alone(DisplayItem::Group(in_bands.moved(Vector::new(0.0, -220.5)))),
        ),
    ]
}

#[test]
fn a_warm_up_readies_a_layer_group_composed_from_its_kept_image_in_each_way_a_frame_composes_one() {
    let mut renderer = RendererPreparation::start(CardChoice::SoftwareDriver, None)
        .naming_compiled_programs()
        .finish()
        .unwrap();
    let mut surface = renderer.off_screen_surface(CLIPPED_FRAME_SIZE);
    renderer
        .warm_up(&filled_rect(), Scale(1.0), &surface)
        .unwrap();
    let _compiled_by_the_warm_up = renderer.take_compiled_programs();
    renderer.set_layer_group_drawing(LayerGroupDrawing::FromKeptImages);

    for (composed, alpha, frame) in composed_whole().into_iter().chain(composed_in_bands()) {
        renderer
            .draw_frame(&frame, Scale(1.0), &mut surface)
            .unwrap();
        assert_eq!(renderer.take_compiled_programs(), Vec::new(), "{composed}");
        let drawn = surface.last_frame().unwrap();
        assert_eq!(crate::drawn::pixel(&drawn, 45, 35)[3], alpha, "{composed}");
    }
}
