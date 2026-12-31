use host_contract::{PLAIN_TEXT_FORMAT, SlotKey};
use objc2::rc::Retained;
use objc2::runtime::{ProtocolObject, Sel};
use objc2::{DefinedClass, MainThreadOnly, sel};
use objc2_core_foundation::CGPoint;
use objc2_foundation::{NSArray, NSString};
use objc2_ui_kit::{
    UICommand, UIEditMenuConfiguration, UIEditMenuInteraction, UIMenu, UIMenuElement,
    UIPasteConfiguration, UIPasteConfigurationSupporting, UITextInput,
};

use super::TextInputView;
use host_apple::ScrollerHost;
use host_apple::pasteboard_type;

impl TextInputView {
    pub(super) fn take_edit_menu_and_paste(&self) {
        let delegate = ProtocolObject::from_ref(self);
        let interaction = UIEditMenuInteraction::initWithDelegate(
            UIEditMenuInteraction::alloc(self.mtm()),
            Some(delegate),
        );
        self.addInteraction(ProtocolObject::from_ref(&*interaction));
        let _ = self.ivars().edit_menu.set(interaction);
        self.accept_pasted_formats(&[PLAIN_TEXT_FORMAT.to_owned()]);
    }

    /// Has the platform's paste control and paste command take what the clipboard holds in `formats`, the formats
    /// the app pastes, and plain text as other apps write it.
    pub fn accept_pasted_formats(&self, formats: &[String]) {
        let types: Vec<Retained<NSString>> = formats
            .iter()
            .map(|format| pasteboard_type(format))
            .chain([NSString::from_str("public.plain-text")])
            .collect();
        let configuration = UIPasteConfiguration::initWithAcceptableTypeIdentifiers(
            UIPasteConfiguration::alloc(self.mtm()),
            &NSArray::from_retained_slice(&types),
        );
        self.setPasteConfiguration(Some(&configuration));
    }

    /// Has the platform's paste take what it takes in `other`, as a view made after the app said which formats it
    /// pastes.
    pub fn accept_the_formats_of(&self, other: &Self) {
        self.setPasteConfiguration(other.pasteConfiguration().as_deref());
    }

    /// Shows the platform's edit menu at the top of the selection's first line, as the app asked, or as a tap
    /// on the caret of a field in the platform sheet does.
    pub fn show_edit_menu(&self) {
        let (Some(interaction), Some(range)) =
            (self.ivars().edit_menu.get(), self.selectedTextRange())
        else {
            return;
        };
        let line = self.firstRectForRange(&range);
        let point = CGPoint::new(line.origin.x + line.size.width / 2.0, line.origin.y);
        // SAFETY: a configuration with no identifier, at a point in this view's coordinates, as UIKit takes it.
        let configuration = unsafe {
            UIEditMenuConfiguration::configurationWithIdentifier_sourcePoint(
                None,
                point,
                self.mtm(),
            )
        };
        interaction.presentEditMenuWithConfiguration(&configuration);
    }

    pub(super) fn menu_beside_selection(&self) -> Option<Retained<UIMenu>> {
        let dropped = self.reason_to_show_no_menu();
        if let Some(reason) = dropped {
            if let Some(scroll_view) = self.ivars().scroll_view.load() {
                scroll_view.note_happening("edit menu wanted", reason);
            }
        } else if self.place().host_shows_edit_menu_by_itself() {
            return None;
        } else {
            self.tell_edit_menu_wanted();
        }
        Some(UIMenu::menuWithChildren(&NSArray::new(), self.mtm()))
    }

    fn reason_to_show_no_menu(&self) -> Option<&'static str> {
        let watch = self.ivars().tap_watch.get();
        let caret = self
            .with_document(|document| document.selected_range())
            .is_some_and(|selected| selected.start == selected.end);
        if watch.is_some_and(|watch| watch.after_caret_tap()) {
            Some("asked already after the caret tap")
        } else if caret && watch.is_some_and(|watch| watch.after_tap_that_moved_selection()) {
            Some("a tap that moved the caret shows nothing")
        } else {
            None
        }
    }

    fn tell_edit_menu_wanted(&self) {
        let watch = self.ivars().tap_watch.get();
        let after_tap_in_place = watch.is_some_and(|watch| watch.after_tap_in_place());
        if let Some(scroll_view) = self.ivars().scroll_view.load() {
            scroll_view.note_happening(
                "edit menu wanted",
                &format!("after_tap_in_place={after_tap_in_place}"),
            );
            scroll_view.with_host(|host, now| host.send_edit_menu_wanted(after_tap_in_place, now));
        }
    }

    pub(super) fn tell_caret_tapped(&self) {
        if let Some(scroll_view) = self.ivars().scroll_view.load() {
            scroll_view.note_happening("edit menu wanted", "after a tap on the caret");
            if self.place().host_shows_edit_menu_by_itself() {
                self.show_edit_menu();
                return;
            }
            scroll_view.with_host(|host, now| host.send_edit_menu_wanted(true, now));
        }
    }

    pub(super) fn menu_asked_for(&self, suggested: &NSArray<UIMenuElement>) -> Retained<UIMenu> {
        if self.place().host_shows_edit_menu_by_itself() {
            return UIMenu::menuWithChildren(suggested, self.mtm());
        }
        UIMenu::menuWithChildren(&without_toolbar_actions(suggested), self.mtm())
    }

    pub(super) fn paste_from_paste_control(&self) {
        if let Some(scroll_view) = self.ivars().scroll_view.load() {
            scroll_view.with_host(ScrollerHost::send_platform_paste_control_press);
        }
    }

    /// Tells the app that the person chose `segment` in the platform's segmented control at the slot `control`.
    pub fn choose_platform_segment(&self, control: SlotKey, segment: usize) {
        if let Some(scroll_view) = self.ivars().scroll_view.load() {
            scroll_view.with_host(|host, now| host.choose_platform_segment(control, segment, now));
        }
    }

    /// Asks for the host's layout pass, which lays the platform's views as the app last said.
    pub fn need_layout_of_host(&self) {
        if let Some(scroll_view) = self.ivars().scroll_view.load() {
            scroll_view.need_layout();
        }
    }
}

fn toolbar_actions() -> [Sel; 7] {
    [
        sel!(cut:),
        sel!(copy:),
        sel!(paste:),
        sel!(selectAll:),
        sel!(toggleBoldface:),
        sel!(toggleItalics:),
        sel!(toggleUnderline:),
    ]
}

fn without_toolbar_actions(elements: &NSArray<UIMenuElement>) -> Retained<NSArray<UIMenuElement>> {
    let kept: Vec<Retained<UIMenuElement>> = elements
        .iter()
        .filter_map(|element| {
            if let Some(menu) = element.downcast_ref::<UIMenu>() {
                let children = without_toolbar_actions(&menu.children());
                return (!children.is_empty())
                    .then(|| Retained::into_super(menu.menuByReplacingChildren(&children)));
            }
            if let Some(command) = element.downcast_ref::<UICommand>() {
                // SAFETY: a command's action is a selector UIKit set, read on the main thread.
                let action = unsafe { command.action() };
                if toolbar_actions().contains(&action) {
                    return None;
                }
            }
            Some(element)
        })
        .collect();
    NSArray::from_retained_slice(&kept)
}
