use geometry::{Point, Rect, Size, Vector};
use host_contract::{
    App, Frame, HostEvent, HostEventKind, Key, KeyEvent, Modifiers, PointerKind, PointerPhase,
    ScrollDelta, ScrollEvent, ScrollPhase, ScrollerName,
};
use interface_kit::{
    BarButtonContent, BarItemSized, BarItems, BarScroll, BarSegment, DescribesControls, KitApp,
    KitParts, ListRows, Role, Style, Theme, View, bar, bar_button, bar_divider, bar_items_by_key,
    bar_segmented_control, bar_size, column, scrolled_bar,
};
use reactive_values::{CheckSwitch, Reactive, Readable, set_check_switch};

use crate::bar_segments::{SEGMENTS, segment_button, type_at};
use crate::bar_views::{fills_in, lettered, worded};
use crate::drawn_words::{check_words, drawn_in_words, drawn_inside_the_bar};
use crate::support::{drawn, mouse};
use crate::view_tree::{at, frame_at, never_kept, state};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Item {
    Cut,
    DividerAfterCut,
    Headings,
    Bold,
    SelectAll,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    ToggleCutAndItsDivider,
    Toggle(Item),
    ToggleDark,
    UseFingerSizes,
    ChangeBoldsFace,
    Choose(usize),
    Pressed(&'static str),
}

#[derive(Clone, Debug)]
struct Model {
    items: Vec<Item>,
    theme: Theme,
    bolds_face: BarButtonContent,
    chosen: usize,
    pressed: String,
}

impl Model {
    fn started() -> Self {
        Self {
            items: vec![Item::Headings, Item::Bold],
            theme: Theme::LIGHT,
            bolds_face: lettered("B"),
            chosen: 0,
            pressed: "nothing".to_owned(),
        }
    }

    fn toggle(&mut self, item: Item) {
        if self.items.contains(&item) {
            self.items.retain(|shown| *shown != item);
        } else {
            self.items.push(item);
            self.items.sort();
        }
    }
}

#[derive(Clone, Copy)]
struct Values {
    items: Reactive<Vec<Item>>,
    theme: Reactive<Theme>,
    bolds_face: Reactive<BarButtonContent>,
    chosen: Reactive<Option<usize>>,
    pressed: Reactive<String>,
}

fn make_values(model: &Model) -> Values {
    Values {
        items: Reactive::new("items", model.items.clone()),
        theme: Reactive::new("theme", model.theme),
        bolds_face: Reactive::new("bold's face", model.bolds_face.clone()),
        chosen: Reactive::new("chosen", Some(model.chosen)),
        pressed: Reactive::new("pressed", model.pressed.clone()),
    }
}

fn stamp_values(model: &Model, values: &Values) {
    values.items.set(model.items.clone());
    values.theme.set(model.theme);
    values.bolds_face.set(model.bolds_face.clone());
    values.chosen.set(Some(model.chosen));
    values.pressed.set(model.pressed.clone());
}

fn apply(mut model: Model, action: Action) -> Model {
    match action {
        Action::ToggleCutAndItsDivider => {
            model.toggle(Item::Cut);
            model.toggle(Item::DividerAfterCut);
        }
        Action::Toggle(item) => model.toggle(item),
        Action::ToggleDark => {
            model.theme = if model.theme == Theme::LIGHT {
                Theme::DARK
            } else {
                Theme::LIGHT
            }
        }
        Action::UseFingerSizes => model.theme = finger_theme(),
        Action::ChangeBoldsFace => {
            model.bolds_face = worded("Heavy").opening_menu();
        }
        Action::Choose(segment) => model.chosen = segment,
        Action::Pressed(name) => name.clone_into(&mut model.pressed),
    }
    model
}

const fn finger_theme() -> Theme {
    Theme::LIGHT.for_pointer(PointerKind::Finger)
}

fn typed_actions(_: &Model, event: &HostEvent) -> Option<Action> {
    let HostEventKind::Key(KeyEvent {
        key: Key::Character(typed),
        ..
    }) = &event.kind
    else {
        return None;
    };
    match typed.as_str() {
        "c" => Some(Action::ToggleCutAndItsDivider),
        "e" => Some(Action::Toggle(Item::SelectAll)),
        "h" => Some(Action::Toggle(Item::Headings)),
        "b" => Some(Action::Toggle(Item::Bold)),
        "d" => Some(Action::ToggleDark),
        "t" => Some(Action::UseFingerSizes),
        "f" => Some(Action::ChangeBoldsFace),
        "3" => Some(Action::Choose(2)),
        _ => None,
    }
}

fn set_up_item(_: u64, item: Reactive<Item>, values: Values) -> View<Action> {
    let theme = values.theme;
    match item.get() {
        Item::Cut => {
            bar_button("cut", theme, lettered("C"), false, true).on_release(Action::Pressed("cut"))
        }
        Item::DividerAfterCut => bar_divider(theme),
        Item::Headings => bar_segmented_control(
            theme,
            values.chosen,
            0,
            SEGMENTS
                .into_iter()
                .map(|(label, text)| BarSegment {
                    name: label,
                    content: segment_button(label, text),
                    action: Action::Pressed(label),
                })
                .collect(),
        ),
        Item::Bold => bar_button("bold", theme, values.bolds_face, false, true)
            .on_release(Action::Pressed("bold")),
        Item::SelectAll => bar_button("select all", theme, worded("Select All"), true, true)
            .on_release(Action::Pressed("select all")),
    }
}

fn items_of(values: Values) -> BarItems<Action> {
    bar_items_by_key(
        "bar item",
        values.items,
        ListRows {
            key_of: |item| *item as u64 + 1,
            props: values,
            set_up: set_up_item,
            on_press: None,
            on_menu: None,
        },
    )
}

const TOP_LEFT: Point = Point::new(100.0, 50.0);

fn whole_bar(values: &Values) -> View<Action> {
    column((
        bar(values.theme, TOP_LEFT, u8::MAX, items_of(*values)),
        column(())
            .named("pressed")
            .describe(Role::Text, values.pressed),
    ))
}

fn narrow_bar(values: &Values) -> View<Action> {
    let scroll = BarScroll {
        scroller: ScrollerName("narrow bar"),
        width: 150.0,
        offset_kept_in: None,
        leading_end_jump_count: 0,
    };
    column((scrolled_bar(
        values.theme,
        TOP_LEFT,
        u8::MAX,
        scroll,
        items_of(*values),
    ),))
    .style(Style::COLUMN)
}

type ItemsApp = KitApp<Model, Values, Action>;

fn app_showing(root: fn(&Values) -> View<Action>) -> ItemsApp {
    set_check_switch(CheckSwitch::On);
    let mut app = crate::support::kit_app_offered_its_thread_s_working_time(KitParts {
        model: Model::started(),
        make_values,
        stamp_values,
        root,
        apply,
        other_events: typed_actions,
        keeps_last_frame: never_kept,
    });
    app.handle_event(at(
        0,
        HostEventKind::Started(state(Size::new(600.0, 200.0), 1.0)),
    ));
    app.draw_frame(frame_at(0));
    app
}

fn frame_after_typing(app: &mut ItemsApp, millis: u64, letters: &str) -> Frame {
    for letter in letters.chars() {
        type_at(app, millis, &letter.to_string());
    }
    app.draw_frame(frame_at(millis))
}

#[track_caller]
fn check_after_typing(app: &mut ItemsApp, letters: &str, expected: &[&str]) {
    let frame = frame_after_typing(app, 100, letters);
    check_words(&drawn_in_words(&drawn(&frame))[3..], expected);
}

#[test]
fn a_bar_draws_an_item_that_comes_and_a_change_of_theme() {
    let mut app = app_showing(whole_bar);

    check_after_typing(
        &mut app,
        "",
        &[
            "clip 100,50 131x36 radius 18",
            "  rounded 108,56 90x24 radius 12 #f1f0edff",
            "  rounded 110,58 26x20 radius 10 #fffefcff",
            "  2 glyphs 117,72 #37342cff",
            "  2 glyphs 146,72 #37342cff",
            "  2 glyphs 176,72 #37342cff",
            "  1 glyphs 208,73 #37342cff",
        ],
    );
    check_after_typing(
        &mut app,
        "c",
        &[
            "clip 100,50 168x36 radius 18",
            "  1 glyphs 113,73 #37342cff",
            "  rect 136,60 1x16 #37342c26",
            "  rounded 145,56 90x24 radius 12 #f1f0edff",
            "  rounded 147,58 26x20 radius 10 #fffefcff",
            "  2 glyphs 154,72 #37342cff",
            "  2 glyphs 183,72 #37342cff",
            "  2 glyphs 213,72 #37342cff",
            "  1 glyphs 245,73 #37342cff",
        ],
    );
    check_after_typing(
        &mut app,
        "d",
        &[
            "clip 100,50 168x36 radius 18",
            "  1 glyphs 113,73 #e0e0e0ff",
            "  rect 136,60 1x16 #e0e0e026",
            "  rounded 145,56 90x24 radius 12 #2b2926ff",
            "  rounded 147,58 26x20 radius 10 #4a4844ff",
            "  2 glyphs 154,72 #e0e0e0ff",
            "  2 glyphs 183,72 #e0e0e0ff",
            "  2 glyphs 213,72 #e0e0e0ff",
            "  1 glyphs 245,73 #e0e0e0ff",
        ],
    );
}

#[test]
fn a_bar_draws_the_items_left_as_others_go() {
    let mut app = app_showing(whole_bar);

    check_after_typing(
        &mut app,
        "cde",
        &[
            "clip 100,50 249x36 radius 18",
            "  1 glyphs 113,73 #e0e0e0ff",
            "  rect 136,60 1x16 #e0e0e026",
            "  rounded 145,56 90x24 radius 12 #2b2926ff",
            "  rounded 147,58 26x20 radius 10 #4a4844ff",
            "  2 glyphs 154,72 #e0e0e0ff",
            "  2 glyphs 183,72 #e0e0e0ff",
            "  2 glyphs 213,72 #e0e0e0ff",
            "  1 glyphs 245,73 #e0e0e0ff",
            "  rounded 265,55 79x26 radius 13 #373632ff",
            "  10 glyphs 275,73 #e0e0e0ff",
        ],
    );
    check_after_typing(
        &mut app,
        "c",
        &[
            "clip 100,50 212x36 radius 18",
            "  rounded 108,56 90x24 radius 12 #2b2926ff",
            "  rounded 110,58 26x20 radius 10 #4a4844ff",
            "  2 glyphs 117,72 #e0e0e0ff",
            "  2 glyphs 146,72 #e0e0e0ff",
            "  2 glyphs 176,72 #e0e0e0ff",
            "  1 glyphs 208,73 #e0e0e0ff",
            "  rounded 228,55 79x26 radius 13 #373632ff",
            "  10 glyphs 238,73 #e0e0e0ff",
        ],
    );
    check_after_typing(
        &mut app,
        "h",
        &[
            "clip 100,50 117x36 radius 18",
            "  1 glyphs 113,73 #e0e0e0ff",
            "  rounded 133,55 79x26 radius 13 #373632ff",
            "  10 glyphs 143,73 #e0e0e0ff",
        ],
    );
    check_after_typing(&mut app, "be", &["clip 100,50 10x36 radius 18"]);
}

#[test]
fn a_bar_draws_its_items_in_a_theme_of_other_sizes() {
    let mut app = app_showing(whole_bar);

    check_after_typing(
        &mut app,
        "be",
        &[
            "clip 100,50 184x36 radius 18",
            "  rounded 108,56 90x24 radius 12 #f1f0edff",
            "  rounded 110,58 26x20 radius 10 #fffefcff",
            "  2 glyphs 117,72 #37342cff",
            "  2 glyphs 146,72 #37342cff",
            "  2 glyphs 176,72 #37342cff",
            "  rounded 200,55 79x26 radius 13 #e5e4e1ff",
            "  10 glyphs 210,73 #37342cff",
        ],
    );
    check_after_typing(
        &mut app,
        "t",
        &[
            "clip 100,50 228x50 radius 25",
            "  rounded 109,59 132x32 radius 16 #f1f0edff",
            "  rounded 111,61 40x28 radius 14 #fffefcff",
            "  2 glyphs 125,79 #37342cff",
            "  2 glyphs 168,79 #37342cff",
            "  2 glyphs 212,79 #37342cff",
            "  rounded 243,56 79x38 radius 19 #e5e4e1ff",
            "  10 glyphs 253,80 #37342cff",
        ],
    );
}

fn scroll_right(app: &mut ItemsApp, pixels: f32) {
    app.handle_event(at(
        50,
        HostEventKind::Scroll(ScrollEvent {
            delta: ScrollDelta::Pixels(Vector::new(pixels, 0.0)),
            phase: ScrollPhase::Wheel,
            position: Point::new(150.0, 68.0),
            modifiers: Modifiers::NONE,
        }),
    ));
}

#[test]
fn a_scrolled_bar_keeps_its_scroll_within_its_ends_as_items_and_the_theme_change() {
    let mut app = app_showing(narrow_bar);
    let drawn_first = |frame: &Frame| drawn_inside_the_bar(frame)[..3].to_vec();

    frame_after_typing(&mut app, 40, "e");
    scroll_right(&mut app, 20.0);
    check_words(
        &drawn_first(&app.draw_frame(frame_at(60))),
        &[
            "rounded 88,56 90x24 radius 12 #f1f0edff",
            "rounded 90,58 26x20 radius 10 #fffefcff",
            "2 glyphs 97,72 #37342cff",
        ],
    );
    check_words(
        &drawn_first(&frame_after_typing(&mut app, 70, "cd")),
        &[
            "1 glyphs 93,73 #e0e0e0ff",
            "rect 116,60 1x16 #e0e0e026",
            "rounded 125,56 90x24 radius 12 #2b2926ff",
        ],
    );
    scroll_right(&mut app, 500.0);
    app.draw_frame(frame_at(80));
    check_words(
        &drawn_first(&frame_after_typing(&mut app, 90, "e")),
        &[
            "1 glyphs 95,73 #e0e0e0ff",
            "rect 118,60 1x16 #e0e0e026",
            "rounded 127,56 90x24 radius 12 #2b2926ff",
        ],
    );
}

fn mouse_goes(app: &mut ItemsApp, phase: PointerPhase, x: f32) {
    app.handle_event(at(200, HostEventKind::Pointer(mouse(phase, x, 68.0))));
}

fn pressed(app: &mut ItemsApp) -> String {
    app.draw_frame(frame_at(300));
    app.control_descriptions()
        .as_slice()
        .iter()
        .find(|description| description.role == Role::Text)
        .map(|description| description.label.clone())
        .expect("the app describes what was pressed")
}

fn held(frame: &Frame) -> Vec<Rect> {
    fills_in(frame, Theme::LIGHT.held_fill)
}

const fn square_button_at(left: f32) -> Rect {
    Rect::new(Point::new(left, 55.0), Size::new(26.0, 26.0))
}

#[test]
fn a_press_held_on_a_button_stays_held_as_items_come_and_go_before_and_after_it() {
    let mut app = app_showing(whole_bar);
    mouse_goes(&mut app, PointerPhase::Down, 210.0);

    let alone = frame_after_typing(&mut app, 210, "");
    let beside_one_after = frame_after_typing(&mut app, 220, "e");
    let beside_one_before = frame_after_typing(&mut app, 230, "c");
    let once_one_before_went = frame_after_typing(&mut app, 240, "c");
    let once_one_after_went = frame_after_typing(&mut app, 250, "e");
    mouse_goes(&mut app, PointerPhase::Up, 210.0);

    assert_eq!(held(&alone), vec![square_button_at(200.0)]);
    assert_eq!(held(&beside_one_after), vec![square_button_at(200.0)]);
    assert_eq!(held(&beside_one_before), vec![square_button_at(237.0)]);
    assert_eq!(held(&once_one_before_went), vec![square_button_at(200.0)]);
    assert_eq!(held(&once_one_after_went), vec![square_button_at(200.0)]);
    assert_eq!(pressed(&mut app), "bold");
}

#[test]
fn a_press_on_a_button_that_goes_sends_nothing_even_once_it_is_back() {
    let mut app = app_showing(whole_bar);
    mouse_goes(&mut app, PointerPhase::Down, 210.0);
    frame_after_typing(&mut app, 210, "b");
    frame_after_typing(&mut app, 220, "b");
    mouse_goes(&mut app, PointerPhase::Up, 210.0);

    assert_eq!(pressed(&mut app), "nothing");
}

#[test]
fn a_raised_fill_slides_on_as_items_come_and_go_and_the_theme_changes_beside_it() {
    let mut app = app_showing(whole_bar);
    let raised = |frame: &Frame, theme: Theme| -> Vec<f32> {
        fills_in(frame, theme.segment_on_fill)
            .iter()
            .map(|rect| rect.origin.x)
            .collect()
    };

    let chosen = frame_after_typing(&mut app, 1000, "3");
    let half_way = frame_after_typing(&mut app, 1110, "c");
    let half_way_dark = frame_after_typing(&mut app, 1110, "dc");
    let landed = frame_after_typing(&mut app, 1220, "");

    assert_eq!(raised(&chosen, Theme::LIGHT), vec![110.0]);
    assert_eq!(raised(&half_way, Theme::LIGHT), vec![199.5]);
    assert_eq!(raised(&half_way_dark, Theme::DARK), vec![162.5]);
    assert_eq!(raised(&landed, Theme::DARK), vec![170.0]);
}

#[test]
fn a_button_s_changed_face_is_drawn_sized_and_described_in_place() {
    let mut app = app_showing(whole_bar);
    let frame = frame_after_typing(&mut app, 10, "f");
    check_words(
        &drawn_in_words(&drawn(&frame)),
        &[
            "shadow 100,50 165x36 radius 18 drop 6 blur 16 #00000021",
            "rounded 100,50 165x36 radius 18 #fffefceb",
            "stroke 118,50.5 247,50.5 264.5,68 264.5,68 247,85.5 118,85.5 100.5,68 100.5,68 118,50.5 width 1 #37342c1f",
            "clip 100,50 165x36 radius 18",
            "  rounded 108,56 90x24 radius 12 #f1f0edff",
            "  rounded 110,58 26x20 radius 10 #fffefcff",
            "  2 glyphs 117,72 #37342cff",
            "  2 glyphs 146,72 #37342cff",
            "  2 glyphs 176,72 #37342cff",
            "  5 glyphs 210,73 #37342cff",
        ],
    );
    assert!(
        app.control_descriptions()
            .as_slice()
            .iter()
            .any(|control| control.role == Role::MenuButton && control.label == "Heavy")
    );
}

#[test]
fn the_size_given_for_a_bar_s_items_is_the_size_it_is_laid_out_at() {
    let mut app = app_showing(whole_bar);
    let (cut, bold, select_all) = (lettered("C"), lettered("B"), worded("Select All"));
    let mut laid_out = |letters| {
        fills_in(
            &frame_after_typing(&mut app, 10, letters),
            Theme::LIGHT.row_fill,
        )[0]
        .size
    };
    let mut items = vec![
        BarItemSized::Button(&cut),
        BarItemSized::Divider,
        BarItemSized::SegmentedControl { segments: 3 },
        BarItemSized::Button(&bold),
    ];

    assert_eq!(laid_out("c"), Size::new(168.0, 36.0));
    assert_eq!(bar_size(&Theme::LIGHT, &items), Size::new(168.0, 36.0));

    items.push(BarItemSized::Button(&select_all));
    assert_eq!(laid_out("e"), Size::new(249.0, 36.0));
    assert_eq!(bar_size(&Theme::LIGHT, &items), Size::new(249.0, 36.0));
    assert_eq!(laid_out("t"), Size::new(317.0, 50.0));
    assert_eq!(bar_size(&finger_theme(), &items), Size::new(317.0, 50.0));

    assert_eq!(laid_out("cehb"), Size::new(12.0, 50.0));
    assert_eq!(bar_size(&finger_theme(), &[]), Size::new(12.0, 50.0));
}
