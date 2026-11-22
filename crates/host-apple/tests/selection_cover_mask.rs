use drawing::{Colour, DisplayItem, DisplayList, RoundedRectShadow};
use drawing_vello::ProcessorRenderer;
use geometry::{Point, Rect, Scale, Scaling, Size};
use host_apple::SelectionCoverMask;
use host_contract::SelectionCover;

fn cover(rect: Rect, items: DisplayList) -> SelectionCover {
    SelectionCover {
        rect,
        items,
        opacity: u8::MAX,
        scaling: Scaling::new(Point::default(), 1.0),
    }
}

fn shown_at(mask: &SelectionCoverMask, x: u16, y: u16) -> u8 {
    mask.shown[usize::from(y) * usize::from(mask.width) + usize::from(x)]
}

#[test]
fn the_mask_grows_out_to_whole_device_pixels() {
    let rect = Rect::new(Point::new(0.3, 0.7), Size::new(10.0, 10.0));
    let mask = SelectionCoverMask::of(
        &cover(rect, DisplayList::new()),
        Scale(2.0),
        &mut ProcessorRenderer::new(),
    );
    assert_eq!(
        (mask.rect, mask.width, mask.height),
        (
            Rect::new(Point::new(0.0, 0.5), Size::new(10.5, 10.5)),
            21,
            21
        )
    );
    assert!(mask.shown.iter().all(|&shown| shown == 255));
}

#[test]
fn a_see_through_fill_shows_what_it_leaves_clear() {
    let mut items = DisplayList::new();
    items.push(DisplayItem::FillRect {
        rect: Rect::new(Point::new(12.0, 22.0), Size::new(4.0, 4.0)),
        colour: Colour {
            red: 255,
            green: 255,
            blue: 255,
            alpha: 235,
        },
    });
    let rect = Rect::new(Point::new(10.0, 20.0), Size::new(10.0, 10.0));
    let mask = SelectionCoverMask::of(&cover(rect, items), Scale(3.0), &mut ProcessorRenderer::new());
    assert_eq!((mask.width, mask.height), (30, 30));
    assert_eq!(
        [
            shown_at(&mask, 5, 5),
            shown_at(&mask, 6, 6),
            shown_at(&mask, 17, 17),
            shown_at(&mask, 18, 18),
        ],
        [255, 20, 20, 255]
    );
}

#[test]
fn a_shadow_hides_the_selection_as_deeply_as_it_is_dark() {
    let bar = Rect::new(Point::new(48.0, 48.0), Size::new(100.0, 50.0));
    let mut items = DisplayList::new();
    items.push(DisplayItem::RoundedRectShadow(RoundedRectShadow {
        rect: bar,
        corner_radius: 25.0,
        drop: 6.0,
        blur_deviation: 16.0,
        colour: Colour {
            red: 0,
            green: 0,
            blue: 0,
            alpha: 92,
        },
    }));
    let rect = Rect::new(Point::default(), Size::new(196.0, 152.0));
    let mask = SelectionCoverMask::of(&cover(rect, items), Scale(1.0), &mut ProcessorRenderer::new());
    assert_eq!(
        [
            shown_at(&mask, 98, 73),
            shown_at(&mask, 98, 100),
            shown_at(&mask, 98, 120),
            shown_at(&mask, 98, 46),
            shown_at(&mask, 0, 0),
        ],
        [255, 202, 241, 226, 255]
    );
}
