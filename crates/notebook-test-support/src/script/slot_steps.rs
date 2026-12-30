use drawing_skia::SplitOntoSurfaces;
use geometry::{Point, Rect};
use host_contract::{App, LaidPlatformView, PlatformView};
use host_test::TestHost;

use crate::script::drawn_in_steps::{read_rect, written_rect};
use crate::script::paste_control_steps::{ExpectedPasteControl, check_paste_control};
use crate::script::steps::{Expectation, ReadStep, Step};
use crate::script::words::Values;

/// The area of a frame whose platform view slots a step is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotsIn {
    AppArea,
    Sheet,
}

/// Reads whether a step is about the slots in the platform sheet, which it says with "in sheet", or the app area's.
pub fn read_slots_in(values: &mut Values<'_>) -> Result<SlotsIn, String> {
    if !values.next_is("in") {
        return Ok(SlotsIn::AppArea);
    }
    values.exactly("in")?;
    values.exactly("sheet")?;
    Ok(SlotsIn::Sheet)
}

/// A platform view slot as a script expects it: which of the platform's views it is for, and the rectangle it gives
/// that view in its area.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ExpectedSlot {
    pub view: SlotView,
    pub rect: Rect,
}

/// Which of the platform's views a slot is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotView {
    SelectionViews,
    PasteControl,
}

/// An upper surface as a script expects it: where it lies in its area, and the view of the platform's it lies right
/// over.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ExpectedSurface {
    pub rect: Rect,
    pub over: SlotView,
}

impl SlotView {
    const fn of(view: PlatformView) -> Self {
        match view {
            PlatformView::SelectionViews => Self::SelectionViews,
            PlatformView::PasteControl(_) => Self::PasteControl,
        }
    }

    const fn words(self) -> &'static str {
        match self {
            Self::SelectionViews => "selection views",
            Self::PasteControl => "paste control",
        }
    }
}

/// What a script expects of the platform's views the last frame lays.
#[derive(Clone, Debug, PartialEq)]
pub enum PlatformViewsExpectation {
    Slots(SlotsIn, Vec<ExpectedSlot>),
    PasteControl(ExpectedPasteControl),
    Finger(ExpectedFinger),
    Surfaces(SlotsIn, Vec<ExpectedSurface>),
}

/// The platform's views at the slots of a frame as a host laid them, and the surfaces it draws the frame onto.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LaidSlots {
    /// Those of the app area.
    pub in_app_area: LaidArea,
    /// Those of the platform sheet, each from the sheet's own top left corner.
    pub in_sheet: LaidArea,
}

/// The platform's views at the slots of one area, and the surfaces the area's drawing goes onto beside the main one.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LaidArea {
    /// The views, from back to front.
    pub views: Vec<LaidPlatformView>,
    /// The upper surfaces, from back to front, without what is drawn onto them.
    pub upper_surfaces: Vec<LaidUpperSurface>,
}

/// An upper surface as a host lays it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LaidUpperSurface {
    /// Where it lies in its area.
    pub rect: Rect,
    /// How many of the area's views, counted from the back, it lies over.
    pub views_under: usize,
}

impl LaidArea {
    /// The area of a host that lays `views` and draws onto one surface.
    #[must_use]
    pub const fn on_the_main_surface_alone(views: Vec<LaidPlatformView>) -> Self {
        Self {
            views,
            upper_surfaces: Vec::new(),
        }
    }

    fn split_onto(split: &SplitOntoSurfaces) -> Self {
        Self {
            views: split.views.clone(),
            upper_surfaces: (split.upper.iter())
                .map(|surface| LaidUpperSurface {
                    rect: surface.rect,
                    views_under: surface.views_under,
                })
                .collect(),
        }
    }
}

impl LaidSlots {
    /// The views and surfaces of one area.
    #[must_use]
    pub const fn of(&self, slots_in: SlotsIn) -> &LaidArea {
        match slots_in {
            SlotsIn::AppArea => &self.in_app_area,
            SlotsIn::Sheet => &self.in_sheet,
        }
    }
}

/// The platform's views at the slots of the last frame `host` drew.
///
/// # Errors
///
/// Returns that it has drawn none.
pub fn laid_by<A: App>(host: &TestHost<A>) -> Result<LaidSlots, String> {
    if host.last_frame().is_none() {
        return Err("no frame has been drawn".to_owned());
    }
    Ok(LaidSlots {
        in_app_area: LaidArea::split_onto(host.last_surfaces()),
        in_sheet: LaidArea::split_onto(host.last_surfaces_in_sheet()),
    })
}

/// Who a script expects a finger at a point goes to, where a view of the platform's lies.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ExpectedFinger {
    pub at: Point,
    pub slots_in: SlotsIn,
    pub left_to_platform_view: bool,
}

fn read_finger(values: &mut Values<'_>) -> Result<Step, String> {
    let at = crate::script::words::point(values)?;
    let slots_in = read_slots_in(values)?;
    let left_to_platform_view = values.one_of(
        "left to platform view or taken by app",
        &[("left", true), ("taken", false)],
    )?;
    let rest = if left_to_platform_view {
        ["to", "platform", "view"].as_slice()
    } else {
        ["by", "app"].as_slice()
    };
    for word in rest {
        values.exactly(word)?;
    }
    Ok(expecting(PlatformViewsExpectation::Finger(
        ExpectedFinger {
            at,
            slots_in,
            left_to_platform_view,
        },
    )))
}

fn check_finger(app: &impl App, expected: &ExpectedFinger) -> Result<(), String> {
    let at = expected.slots_in.in_app_area_coordinates(expected.at);
    if app.leaves_finger_to_platform_view(at) == expected.left_to_platform_view {
        return Ok(());
    }
    let said = |left_to_platform_view| {
        if left_to_platform_view {
            "left to the platform's view"
        } else {
            "taken by the app"
        }
    };
    Err(format!(
        "expected a finger at {} {} {}, but it is {}",
        expected.at.x,
        expected.at.y,
        said(expected.left_to_platform_view),
        said(!expected.left_to_platform_view)
    ))
}

const fn expecting(expected: PlatformViewsExpectation) -> Step {
    Step::Expect(Expectation::PlatformViews(expected))
}

/// The steps that say where the last frame's platform view slots sit, and the surfaces it is drawn onto.
pub const SLOT_STEPS: &[(&str, ReadStep)] = &[
    ("expect slots", read_slots),
    ("expect no slot", |values| {
        let slots_in = read_slots_in(values)?;
        Ok(expecting(PlatformViewsExpectation::Slots(
            slots_in,
            Vec::new(),
        )))
    }),
    ("expect finger at", read_finger),
    ("expect surfaces", read_surfaces),
];

fn read_view(values: &mut Values<'_>) -> Result<SlotView, String> {
    if values.next_is("selection") {
        values.exactly("selection")?;
        values.exactly("views")?;
        return Ok(SlotView::SelectionViews);
    }
    values.exactly("paste")?;
    values.exactly("control")?;
    Ok(SlotView::PasteControl)
}

fn read_surfaces(values: &mut Values<'_>) -> Result<Step, String> {
    let slots_in = read_slots_in(values)?;
    values.exactly("main")?;
    let upper = if values.next_is("alone") {
        values.exactly("alone")?;
        Vec::new()
    } else {
        values.exactly(",")?;
        values.list(read_upper_surface)?
    };
    Ok(expecting(PlatformViewsExpectation::Surfaces(
        slots_in, upper,
    )))
}

fn read_upper_surface(values: &mut Values<'_>) -> Result<ExpectedSurface, String> {
    values.exactly("upper")?;
    values.exactly("at")?;
    let rect = read_rect(values)?;
    values.exactly("over")?;
    let over = read_view(values)?;
    Ok(ExpectedSurface { rect, over })
}

fn said_surfaces(upper: &[ExpectedSurface]) -> String {
    if upper.is_empty() {
        return "main alone".to_owned();
    }
    let said = upper.iter().map(|surface| {
        format!(
            ", upper at {} over {}",
            written_rect(surface.rect),
            surface.over.words()
        )
    });
    format!("main{}", said.collect::<String>())
}

fn read_slots(values: &mut Values<'_>) -> Result<Step, String> {
    let slots_in = read_slots_in(values)?;
    let mut slots = Vec::new();
    loop {
        let view = read_view(values)?;
        values.exactly("at")?;
        slots.push(ExpectedSlot {
            view,
            rect: read_rect(values)?,
        });
        if values.rest_is_empty() {
            return Ok(expecting(PlatformViewsExpectation::Slots(slots_in, slots)));
        }
        values.exactly(",")?;
    }
}

fn said_slots(slots: &[ExpectedSlot]) -> String {
    if slots.is_empty() {
        return "no slot".to_owned();
    }
    let said: Vec<String> = slots
        .iter()
        .map(|slot| format!("{} at {}", slot.view.words(), written_rect(slot.rect)))
        .collect();
    format!("slots {}", said.join(", "))
}

/// Checks the platform's views of the last frame, as the host laid them, and who `app` says a finger there goes to,
/// against what a script expects of them.
///
/// # Errors
///
/// Returns how they differ.
pub fn check_platform_views(
    app: &impl App,
    laid: &LaidSlots,
    expected: &PlatformViewsExpectation,
) -> Result<(), String> {
    match expected {
        PlatformViewsExpectation::Slots(slots_in, expected) => {
            check_slots(&laid.of(*slots_in).views, expected)
        }
        PlatformViewsExpectation::PasteControl(expected) => check_paste_control(laid, expected),
        PlatformViewsExpectation::Finger(expected) => check_finger(app, expected),
        PlatformViewsExpectation::Surfaces(slots_in, expected) => {
            check_surfaces(laid.of(*slots_in), expected)
        }
    }
}

fn check_surfaces(laid: &LaidArea, expected: &[ExpectedSurface]) -> Result<(), String> {
    let found: Vec<ExpectedSurface> = (laid.upper_surfaces.iter())
        .map(|surface| ExpectedSurface {
            rect: surface.rect,
            over: SlotView::of(laid.views[surface.views_under - 1].view),
        })
        .collect();
    if found == expected {
        return Ok(());
    }
    Err(format!(
        "expected surfaces {}, but the last frame is drawn onto {}",
        said_surfaces(expected),
        said_surfaces(&found)
    ))
}

fn check_slots(laid: &[LaidPlatformView], expected: &[ExpectedSlot]) -> Result<(), String> {
    let found: Vec<ExpectedSlot> = laid
        .iter()
        .map(|slot| ExpectedSlot {
            view: SlotView::of(slot.view),
            rect: slot.place.rect,
        })
        .collect();
    if found == expected {
        return Ok(());
    }
    Err(format!(
        "expected {}, but the last frame holds {}",
        said_slots(expected),
        said_slots(&found)
    ))
}
