use std::cell::OnceCell;

use nb_core::ffi;
use objc2::rc::{Retained, Weak};
use objc2::runtime::AnyObject;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_foundation::{NSDictionary, NSMutableAttributedString, NSObject, NSRange, NSString};
use objc2_ui_kit::{
    NSFontAttributeName, NSForegroundColorAttributeName, NSMutableParagraphStyle, NSParagraphStyleAttributeName,
    UIColor, UIEdgeInsets, UIFont, UIResponder, UIScrollViewContentInsetAdjustmentBehavior,
    UIScrollViewKeyboardDismissMode, UITextView, UIView, UIViewController,
};

use crate::controller::{PARAGRAPH_COUNT, apply_keyboard_spacer, install_keyboard_spacer};
use crate::inspection::{self, Inspected};

pub const LINE_HEIGHT: f64 = 22.0;

#[derive(Default)]
pub struct ReferenceIvars {
    text_view: OnceCell<Retained<UITextView>>,
    keyboard_spacer: OnceCell<Retained<UIView>>,
}

define_class!(
    #[unsafe(super(UIViewController, UIResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "NBReferenceViewController"]
    #[ivars = ReferenceIvars]
    pub struct ReferenceViewController;

    impl ReferenceViewController {
        #[unsafe(method(loadView))]
        fn load_view(&self) {
            let mtm = self.mtm();
            let root = UIView::new(mtm);
            root.setBackgroundColor(Some(&UIColor::systemBackgroundColor()));
            let text_view = UITextView::new(mtm);
            text_view.setBackgroundColor(Some(&UIColor::systemBackgroundColor()));
            text_view.setTextContainerInset(UIEdgeInsets { top: 8.0, left: 20.0, bottom: 40.0, right: 20.0 });
            text_view.textContainer().setLineFragmentPadding(0.0);
            text_view.setContentInsetAdjustmentBehavior(UIScrollViewContentInsetAdjustmentBehavior::Always);
            text_view.setAlwaysBounceVertical(true);
            text_view.setKeyboardDismissMode(UIScrollViewKeyboardDismissMode::Interactive);
            root.addSubview(&text_view);
            let spacer = install_keyboard_spacer(&root);
            self.setView(Some(&root));
            let _ = self.ivars().text_view.set(text_view);
            let _ = self.ivars().keyboard_spacer.set(spacer);
        }

        #[unsafe(method(viewDidLoad))]
        fn view_did_load(&self) {
            let _: () = unsafe { msg_send![super(self), viewDidLoad] };
            let text_view = self.ivars().text_view.get().expect("loadView ran");
            let editor = ffi::nb_editor_open(PARAGRAPH_COUNT, 3.0, 375.0, false, std::ptr::null_mut());
            text_view.setAttributedText(Some(&attributed_note(editor)));
            unsafe { text_view.setTypingAttributes(&attributes(false)) };
            ffi::nb_editor_close(editor);
            text_view.setSelectedRange(NSRange::new(0, 0));
            inspection::install(Inspected::Reference(Weak::from(&**text_view)));
        }

        #[unsafe(method(viewDidLayoutSubviews))]
        fn view_did_layout_subviews(&self) {
            let _: () = unsafe { msg_send![super(self), viewDidLayoutSubviews] };
            let Some(root) = self.view() else { return };
            let text_view = self.ivars().text_view.get().expect("loadView ran");
            text_view.setFrame(root.bounds());
            apply_keyboard_spacer(self.ivars().keyboard_spacer.get().expect("loadView ran"), text_view, &root);
        }
    }
);

impl ReferenceViewController {
    pub fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(ReferenceIvars::default());
        unsafe { msg_send![super(this), init] }
    }
}

fn attributes(bold: bool) -> Retained<NSDictionary<NSString, AnyObject>> {
    let style = NSMutableParagraphStyle::new();
    style.setMinimumLineHeight(LINE_HEIGHT);
    style.setMaximumLineHeight(LINE_HEIGHT);
    let font = if bold { UIFont::boldSystemFontOfSize(17.0) } else { UIFont::systemFontOfSize(17.0) };
    let color = UIColor::labelColor();
    let keys: [&NSString; 3] = unsafe { [NSFontAttributeName, NSParagraphStyleAttributeName, NSForegroundColorAttributeName] };
    let values: [&AnyObject; 3] = [font.as_ref(), style.as_ref(), color.as_ref()];
    NSDictionary::from_slices(&keys, &values)
}

fn attributed_note(editor: *mut nb_core::editor::Editor) -> Retained<NSMutableAttributedString> {
    let count = ffi::nb_editor_paragraph_count(editor);
    let mut texts = Vec::with_capacity(count);
    let mut bold = Vec::new();
    let mut base = 0usize;
    for index in 0..count {
        let length = unsafe { ffi::nb_editor_paragraph_text(editor, index, std::ptr::null_mut(), 0) };
        let mut bytes = vec![0u8; length];
        unsafe { ffi::nb_editor_paragraph_text(editor, index, bytes.as_mut_ptr(), length) };
        let text = String::from_utf8_lossy(&bytes).into_owned();
        let mut unit = base;
        for (byte, character) in text.char_indices() {
            let width = character.len_utf16();
            if ffi::nb_editor_paragraph_is_bold(editor, index, byte) {
                bold.push(NSRange::new(unit, width));
            }
            unit += width;
        }
        texts.push(text);
        base = unit + 1;
    }
    let whole = NSString::from_str(&texts.join("\n"));
    let result = NSMutableAttributedString::from_nsstring(&whole);
    unsafe { result.addAttributes_range(&attributes(false), NSRange::new(0, whole.length())) };
    let bold_attributes = attributes(true);
    for range in bold {
        unsafe { result.addAttributes_range(&bold_attributes, range) };
    }
    result
}
