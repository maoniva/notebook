use geometry::Point;
use host_contract::{
    App, EventOutcome, Frame, FrameRequest, HitKind, HostEvent, HostEventKind, HostRequest,
    HostTime, TextInputDocument,
};
use interface_kit::{
    CalendarDay, ControlDescriptions, DescribesControls, DialogAnswer, FieldEnd, Goal, KitApp,
    KitParts, LayersOff, RowReveal, SliderChange, View,
};
use reactive_values::{Derived, Reactive, Readable, derived};
use std::collections::BTreeMap;

use crate::animation_page::{AnimationAction, AnimationGoals, AnimationValues, animation_page};
use crate::bar_page::{BarPageButton, BarPageModel, BarPageValues, bar_page};
use crate::calendar_page::{CalendarPageValues, FIRST_CHOSEN, calendar_page};
use crate::controls_page::ControlsPage;
use crate::dialog_page::{Asking, DialogPageValues, dialog_page};
use crate::fade_page::{fade_page, fading_card_goal};
use crate::field_page::{field_page, finish_words_for};
use crate::form_page::{FormPageModel, FormPageValues, form_page};
use crate::leaf_page::{LeafPageButton, LeafPageModel, LeafPageValues, leaf_page};
use crate::list_page::{ListPageRow, ListPageRowAction, list_page, list_page_rows};
use crate::menu_page::{MenuPageValues, OpenMenu, chosen_words, menu_page};
mod applying_overlay_pages;

use crate::overlay_page::{
    MenuAndDialogValues, OverlayAction, OverlayPageModel, OverlayPageValues, overlay_page,
};
use crate::panel_page::{PanelAction, PanelPageModel, PanelPageValues, panel_page};
use crate::spinner_page::{spinner_goal, spinner_page};
use crate::store_page::store_page;
use crate::views_page::{PANE_MOVE, ViewsButton, layer_page, views_page};
use applying_overlay_pages::apply_to_overlay_pages;

/// What the pages of controls do.
///
/// Each page is made of views: the page of views, the layer page, the leaf page, the spinner page, the fade page, the field
/// page, the list page, the animation page, the store page, the menu page, the dialog page, the calendar page, the bar
/// page, the form page, the overlay page and the panel page.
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
    /// A button of the leaf page was pressed.
    LeafPagePressed(LeafPageButton),
    /// The spinner page's spinner goes once round.
    Spin,
    /// The fade page's card fades out, or in again.
    FadeCard,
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
    /// The form page's text field "Name" holds this text after an edit.
    NameEdited(String),
    /// The form page's text field "Pattern" holds this text after an edit.
    PatternEdited(String),
    /// A button of the form page stores this pattern.
    PatternPut(&'static str),
    /// The form page's row "Nickname" shows, or hides.
    ToggleNickname,
    /// The form page's choice "Size" chose its segment of this index.
    SizeChosen(usize),
    /// The form page's slider "Amount" asks for this change.
    AmountSet(SliderChange),
    /// The form page's menu row "Colour" chose its value of this index.
    ColourChosen(usize),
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
    /// Something on the panel page.
    Panel(PanelAction),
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
    leaf: LeafPageModel,
    spinner_rounds: u16,
    fading_card_out: bool,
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
    panel: PanelPageModel,
    form: FormPageModel,
}

#[derive(Clone, Copy, Debug)]
struct ControlsValues {
    page: ControlsPage,
    pressed: Reactive<Option<ViewsButton>>,
    finish_words: Reactive<String>,
    pane_offset: Reactive<f32>,
    leaf: LeafPageValues,
    spinner_goal: Reactive<Goal>,
    fading_card_goal: Reactive<Goal>,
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
    panel: PanelPageValues,
    form: FormPageValues,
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
        leaf: LeafPageValues::new(model.leaf),
        spinner_goal: Reactive::new("spinner goal", spinner_goal(model.spinner_rounds)),
        fading_card_goal: Reactive::new(
            "fading card goal",
            fading_card_goal(model.fading_card_out),
        ),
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
        overlay: OverlayPageValues::new(&model.overlay),
        panel: PanelPageValues::new(model.panel),
        form: FormPageValues::new(&model.form),
    }
}

fn stamp_menu(model: &ControlsModel, values: MenuPageValues) {
    values.open.set(model.open_menu);
    values.chosen.set(chosen_words(model.chosen));
    values.area_height.set(model.area_height);
}

fn stamp_dialog(model: &ControlsModel, values: DialogPageValues) {
    values.name.set(model.fruit_name.clone());
    values.asking.set(model.asking);
}

fn stamp_values(model: &ControlsModel, values: &ControlsValues) {
    match model.page {
        ControlsPage::Views => values.pressed.set(model.pressed),
        ControlsPage::Field => values.finish_words.set(model.finish_words.clone()),
        ControlsPage::Layer => values.pane_offset.set(pane_offset(model)),
        ControlsPage::Leaf => values.leaf.stamp(model.leaf),
        ControlsPage::Spinner => (values.spinner_goal).set(spinner_goal(model.spinner_rounds)),
        ControlsPage::Fade => values
            .fading_card_goal
            .set(fading_card_goal(model.fading_card_out)),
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
        ControlsPage::Menu => stamp_menu(model, values.menu),
        ControlsPage::Dialog => stamp_dialog(model, values.dialog),
        ControlsPage::Calendar => {
            values.calendar.day.set(model.day);
            values.calendar.open.set(model.calendar_open);
        }
        ControlsPage::Bar => values.bar.stamp(model.bar),
        ControlsPage::Overlay => {
            values.overlay.stamp(&model.overlay);
            stamp_menu(model, values.menu);
            stamp_dialog(model, values.dialog);
            values.marked_row.set(model.marked_row);
        }
        ControlsPage::Panel => {
            values.panel.stamp(model.panel);
            values.marked_row.set(model.marked_row);
        }
        ControlsPage::Form => values.form.stamp(&model.form),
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
        ControlsAction::LeafPagePressed(button) => model.leaf = model.leaf.apply(button),
        ControlsAction::Spin => model.spinner_rounds += 1,
        ControlsAction::FadeCard => model.fading_card_out = !model.fading_card_out,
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
        ControlsAction::NameEdited(name) => model.form.name = name,
        ControlsAction::PatternEdited(typed) => model.form.edit_pattern(typed),
        ControlsAction::PatternPut(pattern) => model.form.put_pattern(pattern),
        ControlsAction::ToggleNickname => model.form.nickname_shown = !model.form.nickname_shown,
        ControlsAction::SizeChosen(index) => model.form.size_chosen = index,
        ControlsAction::AmountSet(change) => model.form.amount = change.value,
        ControlsAction::ColourChosen(index) => model.form.colour_chosen = index,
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
        ControlsPage::Leaf => leaf_page(values.leaf),
        ControlsPage::Spinner => spinner_page(values.spinner_goal),
        ControlsPage::Fade => fade_page(values.fading_card_goal),
        ControlsPage::List => list_page(values.rows, values.marked_row, values.revealed_row),
        ControlsPage::Animation => animation_page(values.animation),
        ControlsPage::Store => store_page(values.form_open, values.form_done_words),
        ControlsPage::Menu => menu_page(values.menu),
        ControlsPage::Dialog => dialog_page(values.dialog),
        ControlsPage::Calendar => calendar_page(values.calendar),
        ControlsPage::Bar => bar_page(values.bar),
        ControlsPage::Overlay => overlay_page(
            values.overlay,
            MenuAndDialogValues {
                menu: values.menu,
                dialog: values.dialog,
            },
            values.rows,
            values.marked_row,
        ),
        ControlsPage::Panel => panel_page(values.panel, values.rows, values.marked_row),
        ControlsPage::Form => form_page(values.form),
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
                    leaf: LeafPageModel::default(),
                    spinner_rounds: 0,
                    fading_card_out: false,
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
                    panel: PanelPageModel::default(),
                    form: FormPageModel::default(),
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

    /// The app with the kinds of layer `layers_off` off, asked for before a host starts it.
    ///
    /// A frame shows the same either way, except that a view inside an off layer may lie a device pixel away while the
    /// layer is moved by part of a device pixel, so this is for a script and a measurement to compare the two.
    #[must_use]
    pub fn with_layers_off(self, layers_off: LayersOff) -> Self {
        Self {
            kit: self.kit.with_layers_off(layers_off),
            ..self
        }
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

    /// The name of the view that declares the layer of `key`, or `None` when no view does.
    ///
    /// A layer group carries only its key, so the script runner's layer checks name the one at fault through this.
    #[must_use]
    pub fn name_of_layer(&self, key: u64) -> Option<String> {
        self.kit.name_of_layer(key)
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

    fn takes_keys_before_text_input(&self) -> bool {
        self.kit.takes_keys_before_text_input()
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
