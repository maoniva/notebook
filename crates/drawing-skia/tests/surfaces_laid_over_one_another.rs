use drawing::{
    Colour, DisplayItem, DisplayList, FrameRenderer, Group, LaidPlatformView, Path, PathStep,
    RoundedRectShadow,
};
use drawing_skia::{Image, ImageSize, ProcessorRenderer, SplitOntoSurfaces, SurfaceSplitter};
use geometry::{
    Point, Rect, Scale, Scaling, Size, Turn, Vector, device_pixels_covering, whole_pixels_nearest,
    whole_pixels_u16,
};
use text_layout::{Paragraph, TextColours};

use crate::display_lists::{fill, list, rect};
use crate::drawn::largest_difference;
use crate::emoji::{BODY, fonts_with_emoji};
use crate::surfaces::slot;

const AREA: Size = Size::new(200.0, 160.0);
const SEEDS: u64 = 300;
const DIFFERENCE_BY_ROUNDING: u8 = 2;

const PLATFORM_VIEW_STAND_IN: Colour = Colour {
    red: 200,
    green: 40,
    blue: 90,
    alpha: 210,
};

struct MadeUpNumbers(u64);

impl MadeUpNumbers {
    const fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        mixed ^ (mixed >> 31)
    }

    fn below(&mut self, limit: u16) -> u16 {
        u16::try_from(self.next() % u64::from(limit)).unwrap()
    }

    fn byte(&mut self) -> u8 {
        u8::try_from(self.below(256)).unwrap()
    }

    fn between_pixels(&mut self, limit: u16) -> f32 {
        f32::from(self.below(limit)) + 0.37
    }

    fn rect(&mut self) -> Rect {
        rect(
            self.between_pixels(180) - 10.0,
            self.between_pixels(140) - 10.0,
            self.between_pixels(50) + 4.0,
            self.between_pixels(40) + 4.0,
        )
    }

    fn colour(&mut self) -> Colour {
        Colour {
            red: self.byte(),
            green: self.byte(),
            blue: self.byte(),
            alpha: self.byte().max(60),
        }
    }
}

struct MadeUpLists {
    numbers: MadeUpNumbers,
    words: DisplayList,
}

#[derive(Clone, Copy)]
struct Around {
    depth: u8,
    may_hold_slots: bool,
}

impl MadeUpLists {
    const fn new(seed: u64, words: DisplayList) -> Self {
        Self {
            numbers: MadeUpNumbers(seed),
            words,
        }
    }

    fn list(&mut self, around: Around) -> DisplayList {
        let count = 2 + self.numbers.below(5);
        list((0..count).map(|_| self.item(around)).collect::<Vec<_>>())
    }

    fn item(&mut self, around: Around) -> DisplayItem {
        let nests = around.depth > 0;
        match self.numbers.below(12) {
            0..=2 if around.may_hold_slots => slot(self.numbers.rect()),
            3 if nests => DisplayItem::Clip {
                rect: self.numbers.rect(),
                corner_radius: [0.0, 6.0][usize::from(self.numbers.below(2))],
                items: self.list(deeper(around)),
            },
            4 | 5 if nests => self.group(around),
            6 => DisplayItem::RoundedRectShadow(RoundedRectShadow {
                rect: self.numbers.rect(),
                corner_radius: 2.0,
                drop: 3.0,
                blur_deviation: 2.5,
                colour: self.numbers.colour(),
            }),
            7 => DisplayItem::StrokeRoundedRect {
                rect: self.numbers.rect(),
                corner_radius: 2.0,
                width: 1.5,
                colour: self.numbers.colour(),
            },
            8 => self.curve(),
            9 => DisplayItem::Group(
                Group::new(self.words.clone()).moved(self.place_away_from_the_corner()),
            ),
            10 => DisplayItem::FillRectFadingDown {
                rect: self.numbers.rect(),
                colour: self.numbers.colour(),
            },
            _ => fill(self.numbers.rect(), self.numbers.colour()),
        }
    }

    fn group(&mut self, around: Around) -> DisplayItem {
        let fades_or_turns = self.numbers.below(2) == 0;
        let inside = Around {
            may_hold_slots: around.may_hold_slots && !fades_or_turns,
            ..deeper(around)
        };
        let factor = [0.8, 1.0, 1.3][usize::from(self.numbers.below(3))];
        let about = self.numbers.rect().origin;
        let mut group = Group::new(self.list(inside))
            .moved(self.place_away_from_the_corner())
            .scaled(Scaling::new(about, factor));
        if fades_or_turns {
            group = group.faded(self.numbers.byte());
            if self.numbers.below(2) == 0 {
                group = group.turned(Turn::new(about, 20.0));
            }
        }
        DisplayItem::Group(group)
    }

    fn place_away_from_the_corner(&mut self) -> Vector {
        Vector::new(
            self.numbers.between_pixels(80) - 20.0,
            self.numbers.between_pixels(80) - 20.0,
        )
    }

    fn curve(&mut self) -> DisplayItem {
        let mut point = || self.numbers.rect().origin;
        let path = Path::new(vec![
            PathStep::MoveTo(point()),
            PathStep::CubicTo(point(), point(), point()),
        ]);
        DisplayItem::StrokePath {
            path,
            width: 2.0,
            colour: self.numbers.colour(),
        }
    }
}

fn words_with_an_emoji() -> DisplayList {
    let mut words = DisplayList::new();
    fonts_with_emoji()
        .lay_out_paragraph(Paragraph::plain("Lunch 😀 at noon", BODY), 200)
        .draw(
            Point::default(),
            TextColours {
                ink: Colour::BLACK,
                highlight: Colour::WHITE,
            },
            &mut words,
        );
    words
}

const fn deeper(around: Around) -> Around {
    Around {
        depth: around.depth - 1,
        ..around
    }
}

fn with_views_drawn_in_place(display_list: &DisplayList) -> DisplayList {
    list(display_list.items().iter().map(|item| match item {
        DisplayItem::PlatformViewSlot(slot) => fill(slot.rect, PLATFORM_VIEW_STAND_IN),
        item => item.held_items().map_or_else(
            || item.clone(),
            |items| item.holding(with_views_drawn_in_place(items)),
        ),
    }))
}

fn view_as_a_host_lays_it(view: &LaidPlatformView) -> DisplayList {
    let stand_in = fill(view.place.rect, PLATFORM_VIEW_STAND_IN);
    let clipped =
        (view.place.clips.iter().rev()).fold(stand_in, |inside, clip| DisplayItem::Clip {
            rect: clip.rect,
            corner_radius: clip.corner_radius,
            items: list([inside]),
        });
    list([DisplayItem::Group(
        Group::new(list([clipped]))
            .scaled(view.scaling)
            .faded(view.opacity),
    )])
}

struct Screen {
    image: Image,
    scale: f32,
    renderer: ProcessorRenderer,
}

impl Screen {
    fn new(scale: f32) -> Self {
        Self {
            image: Image::blank(image_size(AREA, scale)),
            scale,
            renderer: ProcessorRenderer::new(),
        }
    }

    fn lay_over(&mut self, display_list: &DisplayList, rect: Rect) {
        let mut surface = Image::blank(self.size());
        (self.renderer)
            .draw_frame(display_list, Scale(self.scale), &mut surface)
            .unwrap();
        let left = self.device_pixels(rect.origin.x);
        let top = self.device_pixels(rect.origin.y);
        let across = left..left + self.device_pixels(rect.size.width);
        let down = top..top + self.device_pixels(rect.size.height);
        let width = usize::from(self.image.width());
        let mut pixels = self.image.premultiplied_rgba().to_vec();
        let shown = (surface.premultiplied_rgba().as_chunks::<4>().0.iter())
            .zip(pixels.as_chunks_mut::<4>().0);
        for (index, (over, under)) in shown.enumerate() {
            if over[3] > 0 && across.contains(&(index % width)) && down.contains(&(index / width)) {
                lay_pixel_over(*over, under);
            }
        }
        self.image = Image::from_premultiplied_rgba(self.size(), &pixels).unwrap();
    }

    fn size(&self) -> ImageSize {
        image_size(AREA, self.scale)
    }

    fn device_pixels(&self, points: f32) -> usize {
        let device_pixels = points * self.scale;
        assert!(
            (device_pixels - device_pixels.round()).abs() < 0.001,
            "{points} points are no whole device pixels"
        );
        usize::try_from(whole_pixels_nearest(device_pixels.into())).unwrap()
    }
}

fn lay_pixel_over(over: [u8; 4], under: &mut [u8; 4]) {
    let see_through = 255 - u16::from(over[3]);
    for (over, under) in over.into_iter().zip(under) {
        let shows = (u16::from(*under) * see_through + 127) / 255;
        *under = u8::try_from((shows + u16::from(over)).min(255)).unwrap();
    }
}

fn image_size(size: Size, scale: f32) -> ImageSize {
    ImageSize {
        width: whole_pixels_u16(device_pixels_covering(size.width, scale)),
        height: whole_pixels_u16(device_pixels_covering(size.height, scale)),
    }
}

fn laid_over_one_another(split: &SplitOntoSurfaces, scale: f32) -> Image {
    let area = Rect::new(Point::default(), AREA);
    let mut screen = Screen::new(scale);
    screen.lay_over(&split.main, area);
    for (index, view) in split.views.iter().enumerate() {
        screen.lay_over(&view_as_a_host_lays_it(view), area);
        for surface in &split.upper {
            if surface.views_under == index + 1 {
                screen.lay_over(&surface.display_list, surface.rect);
            }
        }
    }
    screen.image
}

fn assert_same_picture(whole: &DisplayList, split: &SplitOntoSurfaces, scale: f32) {
    let mut expected = Screen::new(scale);
    expected.lay_over(
        &with_views_drawn_in_place(whole),
        Rect::new(Point::default(), AREA),
    );
    let difference = largest_difference(&expected.image, &laid_over_one_another(split, scale));
    assert!(
        difference <= DIFFERENCE_BY_ROUNDING,
        "the pictures differ by {difference}: {whole:?} is split into {split:?}"
    );
}

fn assert_same_pictures_of_made_up_lists(scale: f32) {
    let mut splitter = SurfaceSplitter::default();
    let words = words_with_an_emoji();
    let mut with_upper_surfaces = 0;
    let mut with_two_depths = 0;
    for seed in 0..SEEDS {
        let whole = MadeUpLists::new(seed, words.clone()).list(Around {
            depth: 3,
            may_hold_slots: true,
        });
        let split = splitter.split(&whole, AREA, Scale(scale));
        with_upper_surfaces += usize::from(!split.upper.is_empty());
        with_two_depths += usize::from(
            (split.upper.windows(2)).any(|pair| pair[0].views_under != pair[1].views_under),
        );
        assert_same_picture(&whole, &split, scale);
    }
    assert!(
        with_upper_surfaces > 60 && with_two_depths > 10,
        "only {with_upper_surfaces} lists needed an upper surface, {with_two_depths} at two depths"
    );
}

#[test]
fn parts_joined_past_the_limit_with_drawing_between_them_give_the_picture_of_the_whole_list() {
    let part = |x: f32, y: f32| {
        let see_through = Colour {
            alpha: 150,
            ..Colour::BLACK
        };
        fill(rect(x, y, 10.0, 10.0), see_through)
    };
    let whole = list([
        slot(rect(0.0, 0.0, 60.0, 160.0)),
        slot(rect(140.0, 0.0, 60.0, 160.0)),
        slot(rect(80.0, 60.0, 40.0, 40.0)),
        part(5.0, 5.0),
        part(5.0, 145.0),
        fill(rect(65.0, 0.0, 10.0, 160.0), Colour::WHITE),
        part(185.0, 5.0),
        part(185.0, 145.0),
        part(145.0, 75.0),
        part(95.0, 75.0),
    ]);

    let split = SurfaceSplitter::default().split(&whole, AREA, Scale(1.0));

    assert_eq!(split.upper.len(), 4);
    assert_same_picture(&whole, &split, 1.0);
}

#[test]
fn the_surfaces_and_the_views_between_them_give_the_picture_of_the_whole_list_at_one_device_pixel_a_point()
 {
    assert_same_pictures_of_made_up_lists(1.0);
}

#[test]
fn the_surfaces_and_the_views_between_them_give_the_picture_of_the_whole_list_at_two_device_pixels_a_point()
 {
    assert_same_pictures_of_made_up_lists(2.0);
}
