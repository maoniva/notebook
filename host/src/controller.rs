use std::cell::{Cell, OnceCell, RefCell};
use std::ffi::c_void;

use nb_core::editor::Editor;
use nb_core::ffi::{self, NbFrameTimes, NbPill, NbViewport};
use objc2::rc::{Retained, Weak};
use objc2::runtime::AnyClass;
use objc2::{ClassType, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::{NSArray, NSObject};
use objc2_quartz_core::CAMetalLayer;
use objc2_ui_kit::{
    NSLayoutConstraint, UIColor, UIResponder, UIScrollView, UIScrollViewContentInsetAdjustmentBehavior,
    UIScrollViewKeyboardDismissMode, UITraitEnvironment, UIUserInterfaceStyle, UIView, UIViewController,
};

use crate::content_view::EditorContentView;
use crate::core::Core;
use crate::inspection::{self, Inspected};

pub const PARAGRAPH_COUNT: u32 = 5000;

define_class!(
    #[unsafe(super(UIView, UIResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "NBMetalView"]
    pub struct MetalView;

    impl MetalView {
        #[unsafe(method(layerClass))]
        fn layer_class() -> &'static AnyClass {
            CAMetalLayer::class()
        }
    }
);

impl MetalView {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this: Retained<Self> = unsafe { msg_send![Self::alloc(mtm), init] };
        this.setUserInteractionEnabled(false);
        let layer = this.metal_layer();
        layer.setOpaque(true);
        layer.setPresentsWithTransaction(true);
        this
    }

    fn metal_layer(&self) -> Retained<CAMetalLayer> {
        self.layer().downcast::<CAMetalLayer>().expect("layerClass is CAMetalLayer")
    }
}

pub struct ScrollIvars {
    controller: RefCell<Option<Weak<EditorViewController>>>,
}

define_class!(
    #[unsafe(super(UIScrollView, UIView, UIResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "NBEditorScrollView"]
    #[ivars = ScrollIvars]
    pub struct EditorScrollView;

    impl EditorScrollView {
        #[unsafe(method(layoutSubviews))]
        fn layout_subviews(&self) {
            let _: () = unsafe { msg_send![super(self), layoutSubviews] };
            let controller = self.ivars().controller.borrow().as_ref().and_then(Weak::load);
            if let Some(controller) = controller {
                controller.render_if_needed();
            }
        }
    }
);

impl EditorScrollView {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(ScrollIvars { controller: RefCell::new(None) });
        unsafe { msg_send![super(this), init] }
    }
}

#[derive(Default)]
pub struct ControllerIvars {
    metal_view: OnceCell<Retained<MetalView>>,
    scroll_view: OnceCell<Retained<EditorScrollView>>,
    content_view: OnceCell<Retained<EditorContentView>>,
    keyboard_spacer: OnceCell<Retained<UIView>>,
    editor: Cell<Option<*mut Editor>>,
    attached: Cell<bool>,
    attach_tried: Cell<bool>,
    laid_out_size: Cell<(f64, f64)>,
    rendered_offset: Cell<(f64, f64)>,
    content_dirty: Cell<bool>,
}

define_class!(
    #[unsafe(super(UIViewController, UIResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "NBEditorViewController"]
    #[ivars = ControllerIvars]
    pub struct EditorViewController;

    impl EditorViewController {
        #[unsafe(method(loadView))]
        fn load_view(&self) {
            let mtm = self.mtm();
            let root = UIView::new(mtm);
            root.setBackgroundColor(Some(&UIColor::systemBackgroundColor()));
            let metal_view = MetalView::new(mtm);
            metal_view.setBackgroundColor(Some(&UIColor::systemBackgroundColor()));
            let scroll_view = EditorScrollView::new(mtm);
            *scroll_view.ivars().controller.borrow_mut() = Some(Weak::from(self));
            scroll_view.setBackgroundColor(Some(&UIColor::clearColor()));
            scroll_view.setAlwaysBounceVertical(true);
            scroll_view.setContentInsetAdjustmentBehavior(UIScrollViewContentInsetAdjustmentBehavior::Always);
            scroll_view.setKeyboardDismissMode(UIScrollViewKeyboardDismissMode::Interactive);
            let content_view = EditorContentView::new(mtm);
            *content_view.ivars().controller.borrow_mut() = Some(Weak::from(self));
            scroll_view.addSubview(&content_view);
            root.addSubview(&metal_view);
            root.addSubview(&scroll_view);
            let spacer = install_keyboard_spacer(&root);
            self.setView(Some(&root));
            let ivars = self.ivars();
            let _ = ivars.metal_view.set(metal_view);
            let _ = ivars.scroll_view.set(scroll_view);
            let _ = ivars.content_view.set(content_view);
            let _ = ivars.keyboard_spacer.set(spacer);
            ivars.content_dirty.set(true);
        }

        #[unsafe(method(viewDidLayoutSubviews))]
        fn view_did_layout_subviews(&self) {
            let _: () = unsafe { msg_send![super(self), viewDidLayoutSubviews] };
            self.lay_out();
        }
    }
);

pub fn install_keyboard_spacer(root: &UIView) -> Retained<UIView> {
    let spacer = UIView::new(root.mtm());
    spacer.setHidden(true);
    spacer.setUserInteractionEnabled(false);
    spacer.setTranslatesAutoresizingMaskIntoConstraints(false);
    root.addSubview(&spacer);
    let guide = root.keyboardLayoutGuide();
    let constraints = [
        spacer.leadingAnchor().constraintEqualToAnchor(&root.leadingAnchor()),
        spacer.trailingAnchor().constraintEqualToAnchor(&root.trailingAnchor()),
        spacer.topAnchor().constraintEqualToAnchor(&guide.topAnchor()),
        spacer.bottomAnchor().constraintEqualToAnchor(&root.bottomAnchor()),
    ];
    NSLayoutConstraint::activateConstraints(&NSArray::from_retained_slice(&constraints), root.mtm());
    spacer
}

pub fn apply_keyboard_spacer(spacer: &UIView, scroll_view: &UIScrollView, root: &UIView) {
    let bottom = root.bounds().origin.y + root.bounds().size.height;
    let keyboard = (bottom - spacer.frame().origin.y - root.safeAreaInsets().bottom).max(0.0);
    let mut inset = scroll_view.contentInset();
    if inset.bottom == keyboard {
        return;
    }
    inset.bottom = keyboard;
    scroll_view.setContentInset(inset);
    let mut indicator = scroll_view.verticalScrollIndicatorInsets();
    indicator.bottom = keyboard;
    scroll_view.setVerticalScrollIndicatorInsets(indicator);
}

impl EditorViewController {
    pub fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(ControllerIvars::default());
        unsafe { msg_send![super(this), init] }
    }

    fn scroll_view(&self) -> &EditorScrollView {
        self.ivars().scroll_view.get().expect("loadView ran")
    }

    fn content_view(&self) -> &EditorContentView {
        self.ivars().content_view.get().expect("loadView ran")
    }

    fn lay_out(&self) {
        let Some(view) = self.view() else { return };
        let bounds = view.bounds();
        if bounds.size.width <= 0.0 || bounds.size.height <= 0.0 {
            return;
        }
        let ivars = self.ivars();
        let metal_view = ivars.metal_view.get().expect("loadView ran");
        metal_view.setFrame(bounds);
        self.scroll_view().setFrame(bounds);
        let scale = view
            .window()
            .and_then(|window| window.windowScene())
            .map_or(3.0, |scene| scene.screen().scale());
        metal_view.metal_layer().setContentsScale(scale);
        let width_px = (bounds.size.width * scale).round() as u32;
        let height_px = (bounds.size.height * scale).round() as u32;
        if ivars.editor.get().is_none() {
            self.open_editor(scale, bounds.size.width);
        }
        let Some(editor) = ivars.editor.get() else { return };
        let size = (bounds.size.width, bounds.size.height);
        if !ivars.attach_tried.get() {
            ivars.attach_tried.set(true);
            let layer = metal_view.metal_layer();
            let pointer = Retained::as_ptr(&layer) as *mut c_void;
            let attached =
                unsafe { ffi::nb_editor_attach(editor, pointer, width_px, height_px, false, std::ptr::null_mut()) };
            ivars.attached.set(attached);
        } else if ivars.attached.get() && size != ivars.laid_out_size.get() {
            ffi::nb_editor_resize(editor, width_px, height_px, bounds.size.width as f32);
        }
        if size != ivars.laid_out_size.get() {
            ivars.laid_out_size.set(size);
            self.update_content_size(ffi::nb_editor_content_height(editor));
        }
        apply_keyboard_spacer(ivars.keyboard_spacer.get().expect("loadView ran"), self.scroll_view(), &view);
        self.set_needs_render();
    }

    fn open_editor(&self, scale: f64, width: f64) {
        let dark = unsafe { self.traitCollection().userInterfaceStyle() } == UIUserInterfaceStyle::Dark;
        let editor = ffi::nb_editor_open(PARAGRAPH_COUNT, scale as f32, width as f32, dark, std::ptr::null_mut());
        self.ivars().editor.set(Some(editor));
        let content_view = self.content_view();
        content_view.ivars().core.set(Some(Core { handle: editor }));
        content_view.install_interaction();
        inspection::install(Inspected::Editor(Weak::from(content_view), Weak::from(self)));
    }

    pub fn text_did_edit(&self) {
        let Some(editor) = self.ivars().editor.get() else { return };
        self.update_content_size(ffi::nb_editor_content_height(editor));
        self.reveal_caret();
        self.set_needs_render();
    }

    pub fn selection_did_move(&self, reveal: bool) {
        if reveal
            && let Some(core) = self.content_view().core()
            && core.selected_range().is_empty()
        {
            self.reveal_caret();
        }
        self.set_needs_render();
    }

    pub fn focus_changed(&self, _focused: bool) {
        self.set_needs_render();
    }

    pub fn reveal_caret(&self) {
        let Some(editor) = self.ivars().editor.get() else { return };
        if !self.content_view().isFirstResponder() {
            return;
        }
        let scroll_view = self.scroll_view();
        let inset = scroll_view.adjustedContentInset();
        let current = scroll_view.contentOffset().y;
        let bounds = scroll_view.bounds();
        let viewport = NbViewport {
            x: 0.0,
            y: current,
            width: bounds.size.width,
            height: bounds.size.height,
            inset_top: inset.top,
            inset_bottom: inset.bottom,
            settle_y: current,
        };
        let target = ffi::nb_editor_reveal_target(editor, viewport, scroll_view.contentSize().height);
        if (target - current).abs() > 0.25 {
            scroll_view.setContentOffset(CGPoint::new(scroll_view.contentOffset().x, target));
        }
    }

    pub fn reveal_offset(&self, offset: usize, y: f64) {
        let Some(core) = self.content_view().core() else { return };
        let scroll_view = self.scroll_view();
        let caret = core.caret_rect(offset, false);
        scroll_view.setContentOffset(CGPoint::new(scroll_view.contentOffset().x, caret.origin.y - y));
    }

    fn set_needs_render(&self) {
        self.ivars().content_dirty.set(true);
        if let Some(scroll_view) = self.ivars().scroll_view.get() {
            scroll_view.setNeedsLayout();
        }
    }

    fn update_content_size(&self, height: f64) {
        let scroll_view = self.scroll_view();
        let width = scroll_view.bounds().size.width;
        let current = scroll_view.contentSize();
        if (current.height - height).abs() <= 0.25 && current.width == width {
            return;
        }
        let size = CGSize::new(width, height);
        scroll_view.setContentSize(size);
        self.content_view().setFrame(CGRect::new(CGPoint::new(0.0, 0.0), size));
    }

    pub fn render_if_needed(&self) {
        let ivars = self.ivars();
        let Some(scroll_view) = ivars.scroll_view.get() else { return };
        let offset = scroll_view.contentOffset();
        if !ivars.content_dirty.get() && (offset.x, offset.y) == ivars.rendered_offset.get() {
            return;
        }
        self.render();
    }

    fn render(&self) {
        let ivars = self.ivars();
        let Some(editor) = ivars.editor.get() else { return };
        if !ivars.attached.get() {
            return;
        }
        let scroll_view = self.scroll_view();
        let offset = scroll_view.contentOffset();
        let bounds = scroll_view.bounds();
        let inset = scroll_view.adjustedContentInset();
        ivars.rendered_offset.set((offset.x, offset.y));
        ivars.content_dirty.set(false);
        let viewport = NbViewport {
            x: offset.x,
            y: offset.y,
            width: bounds.size.width,
            height: bounds.size.height,
            inset_top: inset.top,
            inset_bottom: inset.bottom,
            settle_y: offset.y,
        };
        let mut times = NbFrameTimes::default();
        let mut pill = NbPill::default();
        let height = ffi::nb_editor_render(editor, viewport, &mut times, &mut pill);
        self.update_content_size(height);
    }
}
