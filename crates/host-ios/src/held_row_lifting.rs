use std::cell::{Cell, RefCell};
use std::ptr::NonNull;
use std::rc::Rc;

use block2::RcBlock;
use geometry::{Point, Rect, pixels_from_f64};
use host_apple::ScrollerHost;
use host_contract::{HeldRow, HeldRowId};
use objc2::rc::{Retained, Weak};
use objc2::runtime::ProtocolObject;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_core_foundation::CGPoint;
use objc2_foundation::{NSArray, NSCopying, NSObject, NSObjectProtocol};
use objc2_quartz_core::kCACornerCurveContinuous;
use objc2_ui_kit::{
    UIBezierPath, UIContextMenuConfiguration, UIContextMenuInteraction,
    UIContextMenuInteractionAnimating, UIContextMenuInteractionDelegate, UIImage, UIImageView,
    UIMenu, UIMenuElement, UIPreviewParameters, UITargetedPreview, UIView,
};

use crate::platform_menu::new_platform_menu;
use crate::scroll_view::{HostScrollView, moved_rect};

#[derive(Clone)]
struct PictureOfRow {
    id: HeldRowId,
    held_at: Point,
    place: Rect,
    corner_radius: f64,
    view: Retained<UIView>,
    carrier: Retained<UIView>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Lift {
    NotTold,
    MenuOpen,
    MenuClosed,
    RowBack,
}

pub struct HeldRowLiftingIvars {
    scroll_view: Weak<HostScrollView>,
    interaction: RefCell<Weak<UIContextMenuInteraction>>,
    picture: RefCell<Option<PictureOfRow>>,
    lift: Cell<Lift>,
    chosen: Rc<Cell<Option<usize>>>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "HostHeldRowLifting"]
    #[ivars = HeldRowLiftingIvars]
    pub struct HeldRowLifting;

    unsafe impl NSObjectProtocol for HeldRowLifting {}

    unsafe impl UIContextMenuInteractionDelegate for HeldRowLifting {
        #[unsafe(method_id(contextMenuInteraction:configurationForMenuAtLocation:))]
        fn configuration_for_menu(
            &self,
            _interaction: &UIContextMenuInteraction,
            location: CGPoint,
        ) -> Option<Retained<UIContextMenuConfiguration>> {
            self.follow_row_held_at(location)
        }

        #[unsafe(method_id(contextMenuInteraction:configuration:highlightPreviewForItemWithIdentifier:))]
        fn highlight_preview(
            &self,
            _interaction: &UIContextMenuInteraction,
            _configuration: &UIContextMenuConfiguration,
            _identifier: &ProtocolObject<dyn NSCopying>,
        ) -> Option<Retained<UITargetedPreview>> {
            self.preview_where_held()
        }

        #[unsafe(method_id(contextMenuInteraction:configuration:dismissalPreviewForItemWithIdentifier:))]
        fn dismissal_preview(
            &self,
            _interaction: &UIContextMenuInteraction,
            _configuration: &UIContextMenuConfiguration,
            _identifier: &ProtocolObject<dyn NSCopying>,
        ) -> Option<Retained<UITargetedPreview>> {
            self.preview_going_back()
        }

        #[unsafe(method(contextMenuInteraction:willEndForConfiguration:animator:))]
        fn will_end(
            &self,
            _interaction: &UIContextMenuInteraction,
            _configuration: &UIContextMenuConfiguration,
            animator: Option<&ProtocolObject<dyn UIContextMenuInteractionAnimating>>,
        ) {
            self.tell_menu_closed();
            let lifting = Weak::from(self);
            let ended = self.ivars().picture.borrow().clone();
            let put_back = RcBlock::new(move || {
                if let (Some(lifting), Some(ended)) = (lifting.load(), &ended) {
                    lifting.end_lift_of(ended);
                }
            });
            if let Some(animator) = animator {
                animator.addCompletion(&put_back);
            } else {
                put_back.call(());
            }
        }
    }
);

impl HeldRowLifting {
    /// Has the platform lift the row of the app's a finger is held on anywhere on `root`, the view of the app area, and
    /// open its menu beside it, for the app `scroll_view` runs.
    pub fn on(
        root: &UIView,
        scroll_view: &HostScrollView,
        mtm: MainThreadMarker,
    ) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(HeldRowLiftingIvars {
            scroll_view: Weak::from(scroll_view),
            interaction: RefCell::default(),
            picture: RefCell::default(),
            lift: Cell::new(Lift::NotTold),
            chosen: Rc::default(),
        });
        // SAFETY: `init` is NSObject's designated initialiser, and takes no arguments.
        let lifting: Retained<Self> = unsafe { msg_send![super(this), init] };
        let interaction = UIContextMenuInteraction::initWithDelegate(
            UIContextMenuInteraction::alloc(mtm),
            ProtocolObject::from_ref(&*lifting),
        );
        *lifting.ivars().interaction.borrow_mut() = Weak::from_retained(&interaction);
        root.addInteraction(ProtocolObject::from_ref(&*interaction));
        lifting
    }

    /// Whether the menu of a lifted row is open.
    pub fn menu_is_open(&self) -> bool {
        self.ivars().lift.get() == Lift::MenuOpen
    }

    /// Closes the menu of the lifted row, with nothing chosen.
    pub fn close_menu(&self) {
        if let Some(interaction) = self.ivars().interaction.borrow().load() {
            interaction.dismissMenu();
        }
    }

    /// The row whose picture lies over its place, for [`Self::carry_row_to`].
    pub fn row_carried(&self) -> Option<HeldRowId> {
        self.ivars()
            .picture
            .borrow()
            .as_ref()
            .map(|picture| picture.id)
    }

    /// Moves the picture of the row, and with it what UIKit shows of the row on its way back, to where the row lies now, or
    /// puts it out of sight when the row has left its list.
    pub fn carry_row_to(&self, place: Option<Rect>) {
        let Some(picture) = self.ivars().picture.borrow().clone() else {
            return;
        };
        let Some(place) = place else {
            put_behind_the_app(&picture);
            return;
        };
        let mut frame = picture.carrier.frame();
        frame.origin = CGPoint::new(
            f64::from(place.origin.x) - f64::from(picture.place.origin.x),
            f64::from(place.origin.y) - f64::from(picture.place.origin.y),
        );
        if picture.carrier.frame() != frame {
            picture.carrier.setFrame(frame);
        }
    }

    fn follow_row_held_at(
        &self,
        location: CGPoint,
    ) -> Option<Retained<UIContextMenuConfiguration>> {
        if self.ivars().lift.get() == Lift::MenuOpen {
            return None;
        }
        self.end_last_lift();
        let scroll_view = self.ivars().scroll_view.load()?;
        let (row, image) = scroll_view.held_row_with_its_picture()?;
        let root = scroll_view.superview()?;
        let picture = self.picture_of(&row, &image, location);
        picture.carrier.setFrame(root.bounds());
        root.addSubview(&picture.carrier);
        self.ivars().picture.replace(Some(picture));
        let lifting = Weak::from(self);
        let menu_beside_row = RcBlock::new(move |_suggested: NonNull<NSArray<UIMenuElement>>| {
            lifting
                .load()
                .and_then(|lifting| lifting.lift_and_open_menu())
                .map_or(std::ptr::null_mut(), Retained::autorelease_ptr)
        });
        // SAFETY: the preview provider may be null, and the action provider is a valid block of the type UIKit calls,
        // which gives an autoreleased menu or null, and which the configuration copies.
        Some(unsafe {
            UIContextMenuConfiguration::configurationWithIdentifier_previewProvider_actionProvider(
                None,
                std::ptr::null_mut(),
                RcBlock::as_ptr(&menu_beside_row),
                self.mtm(),
            )
        })
    }

    fn picture_of(&self, row: &HeldRow, image: &UIImage, held_at: CGPoint) -> PictureOfRow {
        let view = UIImageView::initWithImage(UIImageView::alloc(self.mtm()), Some(image));
        view.setFrame(moved_rect(row.rect, CGPoint::ZERO));
        view.layer().setCornerRadius(f64::from(row.corner_radius));
        // SAFETY: `kCACornerCurveContinuous` is a constant string that Core Animation defines and never frees.
        let continuous = unsafe { kCACornerCurveContinuous };
        view.layer().setCornerCurve(continuous);
        view.layer().setMasksToBounds(true);
        let carrier = UIView::new(self.mtm());
        carrier.setUserInteractionEnabled(false);
        carrier.addSubview(&view);
        PictureOfRow {
            id: row.id,
            held_at: Point::new(pixels_from_f64(held_at.x), pixels_from_f64(held_at.y)),
            place: row.rect,
            corner_radius: f64::from(row.corner_radius),
            view: Retained::into_super(view),
            carrier,
        }
    }

    fn preview(&self, picture: &PictureOfRow) -> Retained<UITargetedPreview> {
        let mtm = self.mtm();
        let parameters = UIPreviewParameters::new(mtm);
        parameters.setVisiblePath(Some(&UIBezierPath::bezierPathWithRoundedRect_cornerRadius(
            moved_rect(
                Rect::new(Point::new(0.0, 0.0), picture.place.size),
                CGPoint::ZERO,
            ),
            picture.corner_radius,
        )));
        UITargetedPreview::initWithView_parameters(
            UITargetedPreview::alloc(mtm),
            &picture.view,
            &parameters,
        )
    }

    fn preview_where_held(&self) -> Option<Retained<UITargetedPreview>> {
        let picture = self.ivars().picture.borrow().clone()?;
        Some(self.preview(&picture))
    }

    fn lift_and_open_menu(&self) -> Option<Retained<UIMenu>> {
        let picture = self.ivars().picture.borrow().clone()?;
        let scroll_view = self.ivars().scroll_view.load()?;
        self.ivars().chosen.set(None);
        let menu = scroll_view
            .with_host(|host, now| host.lift_held_row(picture.id, picture.held_at, now))
            .flatten();
        let Some(menu) = menu else {
            put_behind_the_app(&picture);
            return None;
        };
        self.ivars().lift.set(Lift::MenuOpen);
        Some(new_platform_menu(self.mtm(), &menu, &self.ivars().chosen))
    }

    fn preview_going_back(&self) -> Option<Retained<UITargetedPreview>> {
        self.tell_menu_closed();
        if self.ivars().lift.get() == Lift::NotTold {
            return self.preview_where_held();
        }
        let picture = self.ivars().picture.borrow().clone()?;
        let scroll_view = self.ivars().scroll_view.load()?;
        put_behind_the_app(&picture);
        self.tell_row_back();
        let place = scroll_view
            .with_host(|host, now| host.place_of_row_now(picture.id, now))
            .flatten();
        self.carry_row_to(place);
        place?;
        let view = UIView::new(self.mtm());
        view.setFrame(moved_rect(picture.place, CGPoint::ZERO));
        picture.carrier.addSubview(&view);
        Some(self.preview(&PictureOfRow { view, ..picture }))
    }

    fn tell_menu_closed(&self) {
        if self.ivars().lift.get() != Lift::MenuOpen {
            return;
        }
        self.ivars().lift.set(Lift::MenuClosed);
        if let Some(scroll_view) = self.ivars().scroll_view.load() {
            let chosen = self.ivars().chosen.take();
            scroll_view.platform_menu_closed(chosen);
        }
    }

    fn tell_row_back(&self) {
        if self.ivars().lift.get() != Lift::MenuClosed {
            return;
        }
        self.ivars().lift.set(Lift::RowBack);
        if let Some(scroll_view) = self.ivars().scroll_view.load() {
            if (scroll_view.with_host(ScrollerHost::lifted_row_back)).is_none() {
                eprintln!("notebook: the app was not told a lifted row is back: the host was busy");
            }
            scroll_view.lay_out_now();
        }
    }

    fn end_last_lift(&self) {
        self.tell_row_back();
        self.leave_last_picture_to_fade_or_remove_it();
        self.ivars().lift.set(Lift::NotTold);
    }

    fn leave_last_picture_to_fade_or_remove_it(&self) {
        let Some(picture) = self.ivars().picture.take() else {
            return;
        };
        if self.ivars().lift.get() == Lift::NotTold {
            picture.carrier.removeFromSuperview();
        } else {
            put_behind_the_app(&picture);
        }
    }

    fn end_lift_of(&self, ended: &PictureOfRow) {
        ended.carrier.removeFromSuperview();
        let is_the_last = (self.ivars().picture.borrow().as_ref())
            .is_some_and(|picture| picture.carrier == ended.carrier);
        if is_the_last {
            self.ivars().picture.take();
            self.end_last_lift();
        }
    }
}

fn put_behind_the_app(picture: &PictureOfRow) {
    if let Some(root) = picture.carrier.superview() {
        root.sendSubviewToBack(&picture.carrier);
    }
}
