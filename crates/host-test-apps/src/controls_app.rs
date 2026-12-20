use geometry::Point;
use host_contract::{
    App, EventOutcome, Frame, FrameRequest, HitKind, HostEvent, HostEventKind, HostRequest,
    HostTime, TextInputDocument,
};
use interface_kit::{
    CalendarDay, ControlDescriptions, DescribesControls, DialogAnswer, FieldEnd, KitApp, KitParts,
    RowReveal, View,
};
use reactive_values::{Derived, Reactive, Readable, derived};
use std::collections::BTreeMap;

use crate::animation_page::{AnimationAction, AnimationGoals, AnimationValues, animation_page};
use crate::bar_page::{BarPageButton, BarPageModel, BarPageValues, bar_page};
use crate::calendar_page::{CalendarPageValues, FIRST_CHOSEN, calendar_page};
use crate::dialog_page::{Asking, DialogPageValues, dialog_page};
use crate::field_page::{field_page, finish_words_for};
use crate::list_page::{ListPageRow, ListPageRowAction, list_page, list_page_rows};
use crate::menu_page::{MenuPageValues, OpenMenu, chosen_words, menu_page};
mod applying_overlay_pages;

use crate::overlay_page::{OverlayAction, OverlayPageModel, OverlayPageValues, overlay_page};
use crate::store_page::store_page;
use crate::views_page::{PANE_MOVE, ViewsButton, layer_page, views_page};
use applying_overlay_pages::apply_to_overlay_pages;

/// Every how many rows of the list page a row has an action that always shows, beside the one that shows under the
/// mouse.
pub const LIST_PAGE_ROWS_PINNED_EVERY: usize = 5;

/// How many rows the list page's list has.
pub const LIST_PAGE_ROWS: usize = 40;

/// How wide the list page's list is, from the app area's left edge.
pub const LIST_PAGE_WIDTH: f32 = 260.0;

/// The room the list page's list keeps clear above its first row and below its last.
pub const LIST_PAGE_ROOM: f32 = 8.0;

/// Which page of controls the test app shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlsPage {
    /// A list labelled "Rows" of [`LIST_PAGE_ROWS`] rows down the app area's left side, [`LIST_PAGE_WIDTH`] wide,
    /// with the keyboard's focus. Row `n`, from 1, reads "Row n" over "Second line n". A press or Return on a row
    /// marks it and reveals it, and a finger's swipe to the right past its threshold writes "Swipe pressed" into its
    /// second line.
    List,
    /// A menu button labelled "Fruit" at the app area's top left, [`crate::MENU_BUTTON`], whose menu, labelled
    /// "Fruit" too, has items with a check mark, a second line, sections, a disabled item, a submenu "Berries" and a
    /// destructive item. A press on the button, or Down, Return or Space, opens it; a second menu button, "Low Fruit",
    /// as large and as far left, [`crate::LOW_MENU_BUTTON_ABOVE_BOTTOM`] above the bottom of the app area, opens the
    /// same items in a menu labelled "Low Fruit"; a secondary press anywhere else opens them at the pointer. A line of
    /// text says "Nothing Chosen", or "Chose" and the item chosen last.
    Menu,
    /// A rounded text field labelled "Name" at [`crate::FIELD_ORIGIN`], [`crate::FIELD_WIDTH`] wide, with the
    /// placeholder "Untitled" and the keyboard's focus, whose text input document is the app's. A line of text says
    /// "Nothing Submitted", "Submitted" and the text when Return was last pressed, or "Cancelled" after Escape. It
    /// cuts, copies and pastes plain text through the host's clipboard.
    Field,
    /// A line of text "Fruit: Apples" and two buttons, "Rename…" at [`crate::RENAME_BUTTON`], which asks for a new
    /// name in a dialog "Rename Fruit" with a text field labelled "Name", and "Throw Away…" at
    /// [`crate::THROW_AWAY_BUTTON`], which asks "Throw Away Apples?" with a destructive button. An empty name, or
    /// "Pears" in any case, is refused with a problem, shown once the name was changed or Return pressed.
    Dialog,
    /// A button labelled "Choose Day" at the app area's top left, [`crate::CALENDAR_BUTTON`], whose press, Return or
    /// Space opens a calendar's panel labelled "Day" below it, with 10 November 2026 chosen and 22 November 2026 as
    /// today, its words in English and its weeks from Sunday. A line beside the button says "Day" and the day set
    /// last.
    Calendar,
    /// The kit's views: two buttons, "First" and "Second", 100 by 28 at 20 20 and 128 20,
    /// named `first button` and `second button` and described as buttons, which Tab moves the keyboard's focus
    /// between, and below them the words "Nothing Pressed", or "Pressed" and the
    /// button pressed last, named `pressed words`.
    Views,
    /// The kit's views, with a layer that moves: a button labelled "Move", 100 by 28 at 20 20, named `move button`,
    /// and a pane 160 by 80 at 20 60, named `pane`, which declares a layer and holds the words "Pane", named
    /// `pane words`. Each press of the button moves the pane right by [`crate::PANE_MOVE`] through its group's
    /// offset alone.
    Layer,
    /// The kit's animation: buttons 64 by 28 at 20 20, 92 20, 164 20, 236 20 and 308 20, labelled "Ease", "Spring",
    /// "Coast", "Level" and "Grow" and named `ease button`, `spring button`, `coast button`, `level button` and `grow
    /// button`. The first three move a box 60 by 40 at 20 70, named `box`, inside a view named `box animation`, to its
    /// other end, [`crate::BOX_TRAVEL`] right or back, by an eased move of [`crate::EASED_MOVE_MILLIS`] slow at both
    /// ends, the theme's spring or the theme's coast. A drag moves the box across, and its release springs it to
    /// whichever end is nearer where a coast from there would rest. A coasting box 60 by 40 at 20 130, named `coasting
    /// box` inside `coasting box animation`, moves across with a drag and coasts on when let go. A meter 200 by 12 at
    /// 20 190, named `meter`, fills from its left by its level, from a quarter to three quarters and back over 200 ms
    /// at each press of "Level". A panel 200 wide at 20 220, named `panel`, holds the words "Panel" and, after a press of
    /// "Grow", "Grown" below them; a box 60 by 20 below it, named `glider`, glides on the theme's spring to where the
    /// panel's growing puts it.
    Animation,
    /// A store in a scope: a button 100 by 28 at 20 20, named `form button`, labelled "Close Form" while the form
    /// shows and "Open Form" while it does not, and below it the form, named `form`, which shows at the start. The form
    /// holds a rounded text field labelled "Name", named `name field`, 240 wide, whose text is the form's draft; the
    /// words `draft words`, "No Draft" or "Draft" and the draft; a stepper of its own action type, with buttons "Back"
    /// and "Next", 60 by 28, named `back button` and `next button`, around the words `step words`, "Step 1 of 3" to
    /// "Step 3 of 3"; and a button "Done", 100 by 28, named `done button`. The draft and the step are the form's store,
    /// made in its scope, so closing the form drops them. Done, or Return in the field, sends one action up to the
    /// page, which the words `done words` below the form show, "Nothing Done" or "Done", the name and the step; Escape
    /// in the field empties the draft.
    Store,
    /// The kit's bar of controls: a bar at [`crate::BAR_PAGE_BAR`], named `bar`, holding the buttons "Bold" and
    /// "Italic", showing "B" and "I", a divider, the worded button "Clear", a segmented control of "Large Heading",
    /// "Small Heading" and "Body", showing "T1", "T2" and "Aa", "Undo", showing "U", and "Add", showing a plus, or the
    /// word "Added" while "Undo" is enabled, named
    /// `bold button`, `italic button`, `large heading segment` and so on, each sending its press when let go over it;
    /// "Bold" is shown on after an odd number of its presses, "Undo" is disabled until an odd number of presses of
    /// "Add", and a segment, "Large Heading" at the start, is chosen by its press. Below the bar the words "Nothing
    /// Pressed", or "Pressed" and the button pressed last, named `pressed words`, and at 20 104 a button "Fade", 100 by
    /// 28, named `fade button`, which fades the bar after an odd number of its presses. Beside it at
    /// 128 104 "Show Paste" puts a divider and the worded button "Paste" before the second bar's "Select All", or takes
    /// them away, and at 236 104 "Dark" shows both bars in the dark theme, or the light. At
    /// [`crate::BAR_PAGE_NARROW_BAR`] a second bar, [`crate::BAR_PAGE_NARROW_BAR_WIDTH`] wide, scrolls its buttons
    /// "Underline", "Strikethrough", "Select All" and "Cut", named
    /// `underline button` and so on, sideways, in the scroller `narrow bar` on a host with
    /// scrollers.
    Bar,
    /// A button labelled "Open Overlay" at [`crate::OPEN_OVERLAY_BUTTON`], named `open overlay button`, whose press
    /// opens an overlay of several views: a panel at [`crate::OVERLAY_PANEL`] holding the buttons "First" and
    /// "Second", 80 by 28, named `first button` and `second button`, each filled with the held fill while pressed, a
    /// scroll view named `overlay lines` 100 tall holding [`crate::OVERLAY_LINES`] lines "Line 1" and on, each
    /// [`crate::OVERLAY_LINE_HEIGHT`] tall, and a button "Close", named `close button`, which shuts the overlay. Lines
    /// of words below the Open Overlay button say "Pressed" and the overlay's button pressed last, or "Nothing",
    /// "Over" and the overlay's button the mouse is over, or "Nothing", and "Scrolled" and how far the scroll view has
    /// scrolled. Under where the overlay's panel lies, at the same place and 260 tall, is a list labelled "Rows" of the
    /// list page's rows.
    Overlay,
}

impl ControlsPage {
    /// The page a script names, such as `list`.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        match name {
            "list" => Some(Self::List),
            "menu" => Some(Self::Menu),
            "field" => Some(Self::Field),
            "dialog" => Some(Self::Dialog),
            "calendar" => Some(Self::Calendar),
            "views" => Some(Self::Views),
            "layer" => Some(Self::Layer),
            "animation" => Some(Self::Animation),
            "store" => Some(Self::Store),
            "bar" => Some(Self::Bar),
            "overlay" => Some(Self::Overlay),
            _ => None,
        }
    }
}

/// What the pages made of views do: the page of views, the layer page, the field page, the list page and the animation page.
#[derive(Clone, Debug, PartialEq)]
pub enum ControlsAction {
    /// A button of the page of views was pressed.
    Pressed(ViewsButton),
    /// A button of the bar page was pressed.
    BarPressed(BarPageButton),
    /// The field page's text field holds this text after an edit.
    FieldEdited(String),
    /// Return or Escape asked the field page's text field to finish.
    FieldFinished(FieldEnd),
    /// The pane of the layer page moves right by [`PANE_MOVE`].
    MovePane,
    /// A row of the list page, by its key, was pressed, or Return or Space pressed on it.
    RowPressed(u64),
    /// One of the actions of a row of the list page was pressed.
    RowActionPressed(u64, ListPageRowAction),
    /// A secondary press on a row of the list page asks for its menu at a point of the app area.
    RowMenuWanted(u64, Point),
    /// Something on the animation page.
    Animation(AnimationAction),
    /// The store page's form opens, or closes, dropping its store.
    ToggleForm,
    /// A menu of the menu page opens.
    MenuOpened(OpenMenu),
    /// An item of the menu page's menu was chosen.
    MenuChose(&'static str),
    /// The menu page's menu closed.
    MenuClosed,
    /// A button of the dialog page asks this.
    DialogAsked(Asking),
    /// The dialog page's dialog answered what it asked.
    DialogAnswered(Asking, DialogAnswer),
    /// The calendar page's calendar opens, by a key or not.
    CalendarOpened {
        /// Whether a key opened it.
        by_key: bool,
    },
    /// The calendar page's calendar set this day.
    DaySet(CalendarDay),
    /// The calendar page's calendar was cancelled.
    CalendarClosed,
    /// Something on the overlay page.
    Overlay(OverlayAction),
    /// The app area is this tall.
    AreaSized(f32),
    /// The store page's form was done with this name and step, as its store sent up.
    FormDone {
        /// The form's draft.
        name: String,
        /// The form's step.
        step: u8,
    },
}

#[derive(Clone, Debug, PartialEq)]
struct ControlsModel {
    page: ControlsPage,
    pressed: Option<ViewsButton>,
    field_text: String,
    finish_words: String,
    pane_moves: u16,
    marked_row: Option<u64>,
    revealed_row: Option<RowReveal>,
    row_second_lines: BTreeMap<u64, String>,
    animation: AnimationGoals,
    form_open: bool,
    form_done_words: String,
    open_menu: Option<OpenMenu>,
    chosen: Option<&'static str>,
    area_height: f32,
    fruit_name: Option<String>,
    asking: Option<Asking>,
    day: CalendarDay,
    calendar_open: Option<bool>,
    bar: BarPageModel,
    overlay: OverlayPageModel,
}

#[derive(Clone, Copy, Debug)]
struct ControlsValues {
    page: ControlsPage,
    pressed: Reactive<Option<ViewsButton>>,
    finish_words: Reactive<String>,
    pane_offset: Reactive<f32>,
    row_second_lines: Reactive<BTreeMap<u64, String>>,
    rows: Derived<Vec<ListPageRow>>,
    marked_row: Reactive<Option<u64>>,
    revealed_row: Reactive<Option<RowReveal>>,
    animation: AnimationValues,
    form_open: Reactive<bool>,
    form_done_words: Reactive<String>,
    menu: MenuPageValues,
    dialog: DialogPageValues,
    calendar: CalendarPageValues,
    bar: BarPageValues,
    overlay: OverlayPageValues,
}

fn pane_offset(model: &ControlsModel) -> f32 {
    f32::from(model.pane_moves) * PANE_MOVE
}

fn make_values(model: &ControlsModel) -> ControlsValues {
    let row_second_lines = Reactive::new("row second lines", model.row_second_lines.clone());
    ControlsValues {
        page: model.page,
        pressed: Reactive::new("pressed button", model.pressed),
        finish_words: Reactive::new("field finish words", model.finish_words.clone()),
        pane_offset: Reactive::new("pane offset", pane_offset(model)),
        row_second_lines,
        rows: derived("list page rows", move || {
            row_second_lines.with(list_page_rows)
        }),
        marked_row: Reactive::new("marked row", model.marked_row),
        revealed_row: Reactive::new("revealed row", model.revealed_row),
        animation: AnimationValues::new(&model.animation),
        form_open: Reactive::new("form open", model.form_open),
        form_done_words: Reactive::new("form done words", model.form_done_words.clone()),
        menu: MenuPageValues {
            open: Reactive::new("open menu", model.open_menu),
            chosen: Reactive::new("chosen words", chosen_words(model.chosen)),
            area_height: Reactive::new("area height", model.area_height),
        },
        dialog: DialogPageValues {
            name: Reactive::new("fruit name", model.fruit_name.clone()),
            asking: Reactive::new("asking", model.asking),
        },
        calendar: CalendarPageValues {
            day: Reactive::new("day", model.day),
            open: Reactive::new("calendar open", model.calendar_open),
        },
        bar: BarPageValues::new(model.bar),
        overlay: OverlayPageValues::new(model.overlay),
    }
}

fn stamp_values(model: &ControlsModel, values: &ControlsValues) {
    match model.page {
        ControlsPage::Views => values.pressed.set(model.pressed),
        ControlsPage::Field => values.finish_words.set(model.finish_words.clone()),
        ControlsPage::Layer => values.pane_offset.set(pane_offset(model)),
        ControlsPage::List => {
            values.row_second_lines.set(model.row_second_lines.clone());
            values.marked_row.set(model.marked_row);
            values.revealed_row.set(model.revealed_row);
        }
        ControlsPage::Animation => values.animation.stamp(&model.animation),
        ControlsPage::Store => {
            values.form_open.set(model.form_open);
            values.form_done_words.set(model.form_done_words.clone());
        }
        ControlsPage::Menu => {
            values.menu.open.set(model.open_menu);
            values.menu.chosen.set(chosen_words(model.chosen));
            values.menu.area_height.set(model.area_height);
        }
        ControlsPage::Dialog => {
            values.dialog.name.set(model.fruit_name.clone());
            values.dialog.asking.set(model.asking);
        }
        ControlsPage::Calendar => {
            values.calendar.day.set(model.day);
            values.calendar.open.set(model.calendar_open);
        }
        ControlsPage::Bar => values.bar.stamp(model.bar),
        ControlsPage::Overlay => {
            values.overlay.stamp(model.overlay);
            values.marked_row.set(model.marked_row);
        }
    }
}

fn apply(mut model: ControlsModel, action: ControlsAction) -> ControlsModel {
    match action {
        ControlsAction::Pressed(button) => model.pressed = Some(button),
        ControlsAction::BarPressed(button) => model.bar = model.bar.apply(button),
        ControlsAction::FieldEdited(text) => model.field_text = text,
        ControlsAction::FieldFinished(end) => {
            model.finish_words = finish_words_for(end, &model.field_text);
        }
        ControlsAction::MovePane => model.pane_moves += 1,
        ControlsAction::RowPressed(key) => {
            model.marked_row = Some(key);
            let asked = model.revealed_row.map_or(0, |revealed| revealed.asked + 1);
            model.revealed_row = Some(RowReveal { key, asked });
        }
        ControlsAction::RowActionPressed(key, action) => {
            let label = match action {
                ListPageRowAction::Pin => "Pin",
                ListPageRowAction::Remove => "Remove",
                ListPageRowAction::Swipe => "Swipe",
            };
            model
                .row_second_lines
                .insert(key, format!("{label} pressed"));
        }
        ControlsAction::RowMenuWanted(key, at) => {
            model
                .row_second_lines
                .insert(key, format!("Menu wanted at {} {}", at.x, at.y));
        }
        ControlsAction::Animation(action) => model.animation = model.animation.apply(action),
        ControlsAction::ToggleForm => model.form_open = !model.form_open,
        ControlsAction::FormDone { name, step } => {
            model.form_done_words = format!("Done {name} at step {step}");
        }
        action => return apply_to_overlay_pages(model, action),
    }
    model
}

fn area_sized(model: &ControlsModel, event: &HostEvent) -> Option<ControlsAction> {
    match &event.kind {
        HostEventKind::Started(state) | HostEventKind::StateChanged(state)
            if model.page == ControlsPage::Menu =>
        {
            Some(ControlsAction::AreaSized(state.area.size.height))
        }
        _ => None,
    }
}

const fn never_kept(_: &ControlsModel) -> bool {
    false
}

fn root(values: &ControlsValues) -> View<ControlsAction> {
    match values.page {
        ControlsPage::Views => views_page(values.pressed),
        ControlsPage::Field => field_page(values.finish_words),
        ControlsPage::Layer => layer_page(values.pane_offset),
        ControlsPage::List => list_page(values.rows, values.marked_row, values.revealed_row),
        ControlsPage::Animation => animation_page(values.animation),
        ControlsPage::Store => store_page(values.form_open, values.form_done_words),
        ControlsPage::Menu => menu_page(values.menu),
        ControlsPage::Dialog => dialog_page(values.dialog),
        ControlsPage::Calendar => calendar_page(values.calendar),
        ControlsPage::Bar => bar_page(values.bar),
        ControlsPage::Overlay => overlay_page(values.overlay, values.rows, values.marked_row),
    }
}

/// An app that shows one page of the interface kit's controls and holds no Notebook type, for each control's scripts.
///
/// It runs on the kit's app, and every page is made of views: the menu page's menus, the dialog page's dialogs and the
/// calendar page's calendar are overlays of the views they open from.
#[derive(Debug)]
pub struct ControlsApp {
    page: ControlsPage,
    kit: KitApp<ControlsModel, ControlsValues, ControlsAction>,
}

impl ControlsApp {
    /// The app showing `page`.
    #[must_use]
    pub fn new(page: ControlsPage) -> Self {
        let mut app = Self {
            page,
            kit: KitApp::new(KitParts {
                model: ControlsModel {
                    page,
                    pressed: None,
                    field_text: String::new(),
                    finish_words: "Nothing Submitted".to_owned(),
                    pane_moves: 0,
                    marked_row: None,
                    revealed_row: None,
                    row_second_lines: BTreeMap::new(),
                    animation: AnimationGoals::START,
                    form_open: true,
                    form_done_words: "Nothing Done".to_owned(),
                    open_menu: None,
                    chosen: None,
                    area_height: 0.0,
                    fruit_name: Some("Apples".to_owned()),
                    asking: None,
                    day: FIRST_CHOSEN,
                    calendar_open: None,
                    bar: BarPageModel::default(),
                    overlay: OverlayPageModel::default(),
                },
                make_values,
                stamp_values,
                root,
                apply,
                other_events: area_sized,
                keeps_last_frame: never_kept,
            }),
        };
        app.kit.keep_actions_applied();
        app
    }

    /// The page it shows.
    #[must_use]
    pub const fn page(&self) -> ControlsPage {
        self.page
    }

    /// The names of the views whose drawing ran for the last frame, in tree order.
    #[must_use]
    pub fn drawn_again(&self) -> &[String] {
        self.kit.drawn_again()
    }

    /// The actions applied for the last frame, in order, each named by the store it went to, or `app` for the page's
    /// own, as `form: Done`.
    #[must_use]
    pub fn actions_applied(&self) -> &[String] {
        self.kit.actions_applied()
    }
}

impl App for ControlsApp {
    fn handle_event(&mut self, event: HostEvent) -> EventOutcome {
        self.kit.handle_event(event)
    }

    fn draw_frame(&mut self, request: FrameRequest) -> Frame {
        self.kit.draw_frame(request)
    }

    fn text_input(&mut self) -> Option<&mut dyn TextInputDocument> {
        self.kit.text_input()
    }

    fn text_input_at(&mut self, now: HostTime) -> Option<&mut dyn TextInputDocument> {
        self.kit.text_input_at(now)
    }

    fn hit_kind(&self, point: geometry::Point) -> HitKind {
        self.kit.hit_kind(point)
    }

    fn is_bare_paper(&self, point: geometry::Point) -> bool {
        self.kit.is_bare_paper(point)
    }

    fn drain_requests(&mut self, requests: &mut Vec<HostRequest>) {
        self.kit.drain_requests(requests);
    }
}

impl DescribesControls for ControlsApp {
    fn control_descriptions(&self) -> ControlDescriptions {
        self.kit.control_descriptions()
    }
}
