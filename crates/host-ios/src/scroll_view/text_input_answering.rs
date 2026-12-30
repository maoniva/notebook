use host_apple::ScrollerHost;
use host_contract::{App, TextInputRequest};
use objc2::rc::Retained;
use objc2::{DefinedClass, Message};

use super::HostScrollView;
use crate::text_input_place::{TextInputAnswering, TextInputPlace};
use crate::text_input_view::TextInputView;

pub(super) const fn place_of_text_input(host: &ScrollerHost<Box<dyn App>>) -> TextInputPlace {
    if host.text_input_lies_in_sheet() {
        TextInputPlace::SheetArea
    } else {
        TextInputPlace::AppArea
    }
}

impl HostScrollView {
    /// Where the text input view lies that answers the platform now.
    pub fn text_input_place(&self) -> TextInputPlace {
        self.ivars().text_input_answering.get().place()
    }

    /// The text input view that answers the platform now: the one in this scroll view's content, or the platform
    /// sheet's while the text lies there.
    pub fn answering_text_input_view(&self) -> Option<Retained<TextInputView>> {
        self.text_input_view_at(self.text_input_place())
    }

    pub(super) fn has_text_input_with_the_keys(&self) -> bool {
        [TextInputPlace::AppArea, TextInputPlace::SheetArea]
            .into_iter()
            .filter_map(|place| self.text_input_view_at(place))
            .any(|view| view.isFirstResponder())
    }

    fn text_input_view_at(&self, place: TextInputPlace) -> Option<Retained<TextInputView>> {
        match place {
            TextInputPlace::AppArea => self.text_input_view().map(Message::retain),
            TextInputPlace::SheetArea => {
                (self.sheet_view()).and_then(|sheet| sheet.text_input_view().map(Message::retain))
            }
        }
    }

    pub(super) fn follow_text_input(&self, requests: Vec<TextInputRequest>, place: TextInputPlace) {
        let starts_or_stops = requests.iter().any(|request| {
            matches!(
                request,
                TextInputRequest::Start { .. } | TextInputRequest::Stop
            )
        });
        if !starts_or_stops {
            if let Some(view) = self.answering_text_input_view() {
                view.follow(requests);
            }
            return;
        }
        let answered = self.answering_text_input_view();
        let has_keyboard = (answered.as_ref()).is_some_and(|view| view.isFirstResponder());
        let handover =
            self.change_answering(|answering| answering.follow_text_input_to(place, has_keyboard));
        let left = answered.filter(|_| handover.is_some());
        if let Some(left) = &left {
            left.stop_answering();
        }
        if let Some(view) = self.answering_text_input_view() {
            view.follow(requests);
            if handover.is_some_and(|handover| handover.with_keyboard) && !view.isFirstResponder() {
                view.becomeFirstResponder();
            }
        }
        if let Some(left) = left
            && left.isFirstResponder()
        {
            left.resignFirstResponder();
        }
        if let Some(handover) = handover {
            self.start_following_keyboard();
            self.note_happening(
                "text input passed on",
                &format!("{handover:?} to={place:?}"),
            );
        }
    }

    fn change_answering<R>(&self, change: impl FnOnce(&mut TextInputAnswering) -> R) -> R {
        let mut answering = self.ivars().text_input_answering.get();
        let answer = change(&mut answering);
        self.ivars().text_input_answering.set(answering);
        answer
    }

    /// Notes that the platform took the keyboard from the sheet's text input view as it moves the sheet away.
    pub fn note_keyboard_left_with_the_sheet(&self) {
        self.change_answering(TextInputAnswering::note_keyboard_left_with_the_sheet);
    }

    /// Notes that a text input view took the keyboard.
    pub fn note_keyboard_came_up(&self) {
        self.change_answering(TextInputAnswering::note_keyboard_came_up);
    }

    /// Tells the app the platform ended text input, once a sheet the person dragged away went back without the
    /// keyboard.
    pub fn end_text_input_if_the_sheet_kept_no_keyboard(&self) {
        let ends = self.change_answering(TextInputAnswering::end_if_the_sheet_kept_no_keyboard);
        self.note_happening("sheet went back", &format!("text_input_ends={ends}"));
        if ends {
            self.tell_text_input_ended();
        }
    }

    /// Tells the app the platform ended text input.
    pub fn tell_text_input_ended(&self) {
        self.note_happening("text input ended", "");
        self.with_host(ScrollerHost::send_text_input_ended);
    }
}
