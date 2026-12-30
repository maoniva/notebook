use std::sync::{Arc, Mutex, PoisonError};

use host_contract::{
    App, AppearanceAsked, EventOutcome, HostEventKind, HostTime, MenuBar, PointerShape, RequestId,
    ScrollEvent, ServiceRequest, TextToLookUp, WindowGrowth, WindowPlace,
};

use geometry::Size;

use super::ScrollerHost;
use super::platform_alerts::PlatformAlerts;
use super::shown_in_turn::ShownInTurn;
use host_contract::{AlertAnswer, PlatformDayPicker, PlatformMenu, ServiceResult};

use host_shared::{
    PlatformClipboard, PlatformHaptics, PlatformKeyStore, PlatformSegmentedControls,
    PlatformServices, PlatformSpellChecker, PlatformSpellingSuggester, PressesUnderShownByPlatform,
    ReplacementsAskedFor, capital_at_sentence_start, service_result,
};

#[derive(Debug, Default)]
pub(super) struct PlatformRequests {
    pub(super) services_to_answer: Vec<(RequestId, ServiceRequest)>,
    clipboard: Option<Box<dyn PlatformClipboard>>,
    haptics: Option<Box<dyn PlatformHaptics>>,
    key_store: Option<Box<dyn PlatformKeyStore>>,
    segmented_controls: Option<Box<dyn PlatformSegmentedControls>>,
    spelling: PlatformSpelling,
    late_answers: LateAnswers,
    pub(super) menus: ShownInTurn<PlatformMenu>,
    pub(super) alerts: PlatformAlerts,
    pub(super) day_pickers: ShownInTurn<PlatformDayPicker>,
    pub(super) presses: PressesUnderShownByPlatform,
    pub(super) wake_at: Option<HostTime>,
    pub(super) pointer_shape: Option<PointerShape>,
    pub(super) edit_menu_wanted: bool,
    pub(super) text_to_look_up: Option<TextToLookUp>,
    pub(super) pasted_formats: Option<Vec<String>>,
    window_place: Option<WindowPlace>,
    window_changes: Vec<WindowChange>,
    appearance: Option<AppearanceAsked>,
    menu_bar: MenuBar,
    menu_bar_changed: bool,
}

#[derive(Debug, Default)]
enum PlatformSpelling {
    #[default]
    None,
    FindsAndSuggests(Box<dyn PlatformSpellingSuggester>),
    FindsAndReplaces(Box<dyn PlatformSpellChecker>),
}

impl PlatformSpelling {
    fn suggester(&mut self) -> Option<&mut dyn PlatformSpellingSuggester> {
        match self {
            Self::None => None,
            Self::FindsAndSuggests(suggester) => Some(suggester.as_mut()),
            Self::FindsAndReplaces(checker) => Some(checker.as_mut()),
        }
    }
}

#[derive(Clone, Debug, Default)]
struct LateAnswers(Arc<Mutex<Vec<(RequestId, ServiceResult)>>>);

impl LateAnswers {
    fn keep(&self, id: RequestId, result: ServiceResult) {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((id, result));
    }

    fn take(&self) -> Vec<(RequestId, ServiceResult)> {
        std::mem::take(&mut *self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

impl PlatformRequests {
    pub(super) fn set_menu_bar(&mut self, menu_bar: MenuBar) {
        self.menu_bar = menu_bar;
        self.menu_bar_changed = true;
    }

    pub(super) fn keep_service_to_answer(&mut self, id: RequestId, service: ServiceRequest) {
        match service {
            ServiceRequest::ShowMenu(menu) => self.menus.wait_to_open(id, menu),
            ServiceRequest::ShowAlert(alert) => self.alerts.shown.wait_to_open(id, *alert),
            ServiceRequest::ShowDayPicker(picker) => self.day_pickers.wait_to_open(id, picker),
            ServiceRequest::ReadClipboard { ref formats }
            | ServiceRequest::CheckClipboard { ref formats } => {
                self.pasted_formats = Some(formats.clone());
                self.services_to_answer.push((id, service));
            }
            _ => self.services_to_answer.push((id, service)),
        }
    }

    pub(super) fn close_menu(&mut self, id: RequestId) {
        if self.menus.close_and_say_if_it_still_waited(id) {
            self.late_answers
                .keep(id, ServiceResult::MenuClosed { chosen: None });
        }
    }

    pub(super) fn close_alert(&mut self, id: RequestId) {
        if self.alerts.shown.close_and_say_if_it_still_waited(id) {
            self.late_answers
                .keep(id, ServiceResult::AlertAnswered(AlertAnswer::default()));
        }
    }

    pub(super) fn close_day_picker(&mut self, id: RequestId) {
        if self.day_pickers.close_and_say_if_it_still_waited(id) {
            self.late_answers.keep(id, ServiceResult::DayPicked(None));
        }
    }

    pub(super) const fn set_appearance(&mut self, appearance: AppearanceAsked) {
        self.appearance = Some(appearance);
    }

    pub(super) fn change_window(&mut self, change: WindowChange) {
        self.window_changes.push(change);
    }
}

/// A change to the window that the app asked for, in points, which the caller makes to a window of its own and a host
/// with no window of its own leaves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WindowChange {
    /// The least size of the window's inside. A window under it is enlarged to it, keeping its top left corner.
    LeastSize(Size),
    /// Widen the window's inside by `left` on its left and `right` on its right, keeping the rest where it is on the
    /// screen.
    Grow {
        /// How far the left edge moves out.
        left: f32,
        /// How far the right edge moves out.
        right: f32,
        /// How the app would like it made: at once, or along a spring.
        motion: host_contract::WindowGrowthMotion,
    },
    /// Draw the window's own buttons this opaque, from 0 to 1.
    ButtonsOpacity(f32),
    /// Draw the window's edge this opaque, from 0 to 1.
    EdgeOpacity(f32),
}

impl<A: App> ScrollerHost<A> {
    /// Answers the app's clipboard requests from `clipboard` from now on, in place of answering them unavailable.
    /// Haptics are played only on the haptics given to [`Self::use_haptics`].
    pub fn use_clipboard(&mut self, clipboard: Box<dyn PlatformClipboard>) {
        self.platform.clipboard = Some(clipboard);
    }

    /// Plays the app's haptics on `haptics` from now on, and answers each `HapticPlayed`, in place of answering
    /// them unavailable.
    pub fn use_haptics(&mut self, haptics: Box<dyn PlatformHaptics>) {
        self.platform.haptics = Some(haptics);
    }

    /// Answers the app's key store requests from `key_store` from now on, in place of answering them unavailable.
    pub fn use_key_store(&mut self, key_store: Box<dyn PlatformKeyStore>) {
        self.platform.key_store = Some(key_store);
    }

    /// Answers how large a segmented control of the platform's is from `segmented_controls` from now on, in place of
    /// answering that there is none.
    pub fn use_segmented_controls(
        &mut self,
        segmented_controls: Box<dyn PlatformSegmentedControls>,
    ) {
        self.platform.segmented_controls = Some(segmented_controls);
    }

    /// Has the app's requests about spelling carried out by `spell_checker` from now on, in place of answering that
    /// none is available. Each answer reaches the app when [`Self::pass_thread_wakes`] is called after it came.
    pub fn use_spell_checker(&mut self, spell_checker: Box<dyn PlatformSpellChecker>) {
        self.platform.spelling = PlatformSpelling::FindsAndReplaces(spell_checker);
    }

    /// Has `suggester` find misspelled words and suggest spellings from now on, on a platform that replaces typed text
    /// by itself. A request for capitals in text just typed is answered with the one at a sentence's start, and every
    /// other request about spelling as unavailable. Each answer reaches the app as one of [`Self::use_spell_checker`]
    /// does.
    pub fn use_spelling_suggester(&mut self, suggester: Box<dyn PlatformSpellingSuggester>) {
        self.platform.spelling = PlatformSpelling::FindsAndSuggests(suggester);
    }

    /// The time the app last asked to be woken at, if it is waiting for one.
    pub const fn wake_at(&self) -> Option<HostTime> {
        self.platform.wake_at
    }

    /// Wakes the app if the time it asked to be woken at has come by `now`.
    pub fn wake_if_due(&mut self, now: HostTime) {
        if self.platform.wake_at.is_some_and(|wake_at| wake_at <= now) {
            self.platform.wake_at = None;
            self.deliver(now, HostEventKind::Wake);
        }
    }

    /// The pointer shape the app asked for since the last call, the last of several, which the caller shows.
    pub const fn take_pointer_shape(&mut self) -> Option<PointerShape> {
        self.platform.pointer_shape.take()
    }

    /// The changes to the window the app asked for since the last call, in order, which the caller makes.
    pub fn take_window_changes(&mut self) -> Vec<WindowChange> {
        std::mem::take(&mut self.platform.window_changes)
    }

    /// Tells the app whether the window can grow, and on which side, if that changed: a window in full screen
    /// cannot.
    pub fn set_window_growth(&mut self, growth: WindowGrowth, now: HostTime) {
        if growth == self.state.abilities.window_growth {
            return;
        }
        self.state.abilities.window_growth = growth;
        self.deliver(now, HostEventKind::StateChanged(self.state.clone()));
    }

    /// Passes the app scrolling input that no scroll view of the platform's took, such as a sideways swipe over a
    /// scroll view that scrolls up and down.
    pub fn pass_on_scroll(&mut self, scroll: ScrollEvent, now: HostTime) -> EventOutcome {
        self.deliver(now, HostEventKind::Scroll(scroll))
    }

    /// The appearance the app asked the platform to draw in since the last call, the last of several, which the caller
    /// gives the window.
    pub const fn take_appearance(&mut self) -> Option<AppearanceAsked> {
        self.platform.appearance.take()
    }

    /// What the app last put in the menu bar, if it changed it since the last call, which the caller shows beside the
    /// platform's own.
    pub fn take_menu_bar(&mut self) -> Option<MenuBar> {
        std::mem::take(&mut self.platform.menu_bar_changed).then(|| self.platform.menu_bar.clone())
    }

    /// Whether the item of the menu bar that names `action` can be chosen now, which the platform asks as a menu opens
    /// and as an item's key arrives. What the clipboard holds is looked up now, and an item that turns on it can be
    /// chosen when the clipboard cannot tell, so that no paste is refused on a guess.
    pub fn menu_bar_item_is_enabled(&mut self, action: &str) -> bool {
        let PlatformRequests {
            menu_bar,
            clipboard,
            ..
        } = &mut self.platform;
        let item = menu_bar.items().find(|item| item.action == action);
        item.is_some_and(|item| {
            item.enabled.is_enabled_now(|formats| {
                clipboard
                    .as_mut()
                    .is_none_or(|clipboard| clipboard.holds(formats).unwrap_or(true))
            })
        })
    }

    /// Tells the app the person chose the item of the menu bar that names `action`.
    pub fn choose_menu_bar_item(&mut self, action: String, now: HostTime) -> EventOutcome {
        self.deliver(now, HostEventKind::MenuBarItemChosen { action })
    }

    /// Whether the app asked to show the platform's edit menu since the last call, which the caller shows.
    pub const fn take_edit_menu_wanted(&mut self) -> bool {
        std::mem::replace(&mut self.platform.edit_menu_wanted, false)
    }

    /// The text the app asked the platform to show what it knows of since the last call, which the caller shows.
    pub const fn take_text_to_look_up(&mut self) -> Option<TextToLookUp> {
        self.platform.text_to_look_up.take()
    }

    /// The formats the app last asked to read from or check the clipboard for, since the last call: those it pastes,
    /// which the platform's paste control accepts.
    pub const fn take_pasted_formats(&mut self) -> Option<Vec<String>> {
        self.platform.pasted_formats.take()
    }

    /// Tells the app where the window is, unless that is where it was last reported.
    pub fn report_window_place(&mut self, place: WindowPlace, now: HostTime) -> EventOutcome {
        if self.platform.window_place == Some(place) {
            return EventOutcome::Ignored;
        }
        self.platform.window_place = Some(place);
        self.deliver(now, HostEventKind::WindowPlaced(place))
    }

    /// Passes the driver's answer to the host service request `id` on to the app.
    pub fn answer_service(
        &mut self,
        id: RequestId,
        result: ServiceResult,
        now: HostTime,
    ) -> EventOutcome {
        self.deliver(now, HostEventKind::ServiceReply { id, result })
    }

    /// Ends a layout pass: answers each host service the app asked for since the last pass, each reply an event of
    /// its own, from the clipboard given to [`Self::use_clipboard`], or unavailable when there is none. What
    /// the checker of spelling is asked is answered once it has looked, by [`Self::pass_thread_wakes`]. A host made
    /// with [`Self::driven`] answers none, and leaves them to its driver.
    pub fn end_layout_pass(&mut self, now: HostTime) {
        if self.driven.is_some() {
            self.platform.services_to_answer.clear();
            return;
        }
        self.answer_services(now);
    }

    pub(super) fn pass_late_answers(&mut self, now: HostTime) {
        for (id, result) in self.platform.late_answers.take() {
            self.deliver(now, HostEventKind::ServiceReply { id, result });
        }
    }

    fn hand_to_spell_checker(&mut self, id: RequestId, service: &ServiceRequest) -> bool {
        let late_answers = self.platform.late_answers.clone();
        let wakes = Arc::clone(&self.thread_wakes);
        let answer = move |result| {
            late_answers.keep(id, result);
            wakes.signal_host();
        };
        match (&mut self.platform.spelling, service) {
            (
                spelling,
                ServiceRequest::FindMisspelledWords { .. }
                | ServiceRequest::SuggestSpellings { .. },
            ) => spelling
                .suggester()
                .is_some_and(|suggester| ask_spelling_suggester(suggester, service, answer)),
            (PlatformSpelling::FindsAndReplaces(spell_checker), _) => {
                ask_spell_checker(spell_checker.as_mut(), service, answer)
            }
            (
                PlatformSpelling::FindsAndSuggests(_),
                ServiceRequest::ReplaceTyped {
                    text,
                    replaceable,
                    with_capitals: true,
                    ..
                },
            ) => {
                let capital = capital_at_sentence_start(text, replaceable);
                answer(ServiceResult::TypedReplaced(capital));
                true
            }
            _ => false,
        }
    }

    fn answer_services(&mut self, now: HostTime) {
        for (id, service) in std::mem::take(&mut self.platform.services_to_answer) {
            if self.hand_to_spell_checker(id, &service) {
                continue;
            }
            let result = match (service, self.platform.haptics.as_deref_mut()) {
                (ServiceRequest::PlayHaptic(haptic), Some(haptics)) => {
                    haptics.play(haptic);
                    ServiceResult::HapticPlayed
                }
                (service, _) => service_result(
                    PlatformServices {
                        clipboard: self.platform.clipboard.as_deref_mut(),
                        key_store: self.platform.key_store.as_deref_mut(),
                        segmented_controls: self.platform.segmented_controls.as_deref_mut(),
                    },
                    service,
                ),
            };
            self.deliver(now, HostEventKind::ServiceReply { id, result });
        }
    }
}

fn ask_spelling_suggester(
    suggester: &mut dyn PlatformSpellingSuggester,
    service: &ServiceRequest,
    answer: impl FnOnce(ServiceResult) + Send + 'static,
) -> bool {
    match service {
        ServiceRequest::FindMisspelledWords { text } => suggester.find_misspelled_words(
            text.clone(),
            Box::new(move |words| answer(ServiceResult::MisspelledWordsFound(words))),
        ),
        ServiceRequest::SuggestSpellings { text, word } => suggester.suggest_spellings(
            text.clone(),
            word.clone(),
            Box::new(move |spellings| answer(ServiceResult::SpellingsSuggested(spellings))),
        ),
        _ => return false,
    }
    true
}

fn ask_spell_checker(
    spell_checker: &mut dyn PlatformSpellChecker,
    service: &ServiceRequest,
    answer: impl FnOnce(ServiceResult) + Send + 'static,
) -> bool {
    match service {
        ServiceRequest::ReplaceTyped {
            text,
            replaceable,
            corrected_words,
            with_capitals,
        } => spell_checker.replace_typed(
            text.clone(),
            replaceable.clone(),
            ReplacementsAskedFor {
                corrected_words: corrected_words.clone(),
                capitals: *with_capitals,
            },
            Box::new(move |replacements| answer(ServiceResult::TypedReplaced(replacements))),
        ),
        ServiceRequest::LearnSpelling { word } => {
            spell_checker.learn_spelling(word.clone());
            answer(ServiceResult::SpellingLearned);
        }
        ServiceRequest::FindMisspelledWords { .. }
        | ServiceRequest::SuggestSpellings { .. }
        | ServiceRequest::WriteClipboard(_)
        | ServiceRequest::ReadClipboard { .. }
        | ServiceRequest::PlayHaptic(_)
        | ServiceRequest::CheckClipboard { .. }
        | ServiceRequest::ReadSecrets { .. }
        | ServiceRequest::WriteSecret { .. }
        | ServiceRequest::DeleteSecret { .. }
        | ServiceRequest::ShowMenu(_)
        | ServiceRequest::ShowAlert(_)
        | ServiceRequest::ShowDayPicker(_)
        | ServiceRequest::MeasureSegmentedControl { .. } => return false,
    }
    true
}
