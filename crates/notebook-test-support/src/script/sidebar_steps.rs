use geometry::{Point, Rect, Size};
use host_contract::WindowGrowth;
use notebook_editor::Sidebar;

use crate::script::steps::{ReadStep, Step};
use crate::script::window_steps::app_area_size;
use crate::script::words::Values;

/// A step about the sidebars and the window's room for them: input or an expectation.
#[derive(Clone, Debug, PartialEq)]
pub enum SidebarStep {
    /// The host reports that it can grow its window on these sides from now on.
    WindowGrowth(WindowGrowth),
    /// The widest the app area may grow to when the app asks.
    WidestAppArea(f32),
    /// Where a sidebar shows and how far it is open.
    ExpectSidebar {
        sidebar: Sidebar,
        shown: Rect,
        progress: f32,
    },
    /// Where the text column lies.
    ExpectTextColumn(Rect),
    /// How far right the strip of a phone's sidebars and notebook view lies of where the notebook view fills the
    /// screen.
    ExpectStripOffset(f32),
    /// The window's least size the app last asked for.
    ExpectLeastWindowSize(Size),
    /// The growths of the window the app asked for since the last such expectation, each its left and its right.
    ExpectWindowGrowths(Vec<(f32, f32)>),
}

const GROWTHS: &[(&str, WindowGrowth)] = &[
    ("on either side", WindowGrowth::EitherSide),
    ("on the right only", WindowGrowth::RightSide),
    ("never", WindowGrowth::Never),
];

/// The steps about the sidebars, read beside the others.
pub const SIDEBAR_STEPS: &[(&str, ReadStep)] = &[
    ("window grows", |values| {
        let growth = values.one_of("on either side, on the right only or never", GROWTHS)?;
        Ok(Step::Sidebar(SidebarStep::WindowGrowth(growth)))
    }),
    ("widest app area", |values| {
        Ok(Step::Sidebar(SidebarStep::WidestAppArea(
            values.number("a width in pixels")?,
        )))
    }),
    ("expect notes sidebar shown", |values| {
        read_sidebar_shown(values, Sidebar::Notes)
    }),
    ("expect info sidebar shown", |values| {
        read_sidebar_shown(values, Sidebar::Info)
    }),
    ("expect text column", |values| {
        Ok(Step::Sidebar(SidebarStep::ExpectTextColumn(rect(values)?)))
    }),
    ("expect strip offset", |values| {
        Ok(Step::Sidebar(SidebarStep::ExpectStripOffset(
            values.number("an offset in pixels")?,
        )))
    }),
    ("expect least window size", |values| {
        Ok(Step::Sidebar(SidebarStep::ExpectLeastWindowSize(
            app_area_size(values)?,
        )))
    }),
    ("expect window growths", read_window_growths),
];

fn read_sidebar_shown(values: &mut Values, sidebar: Sidebar) -> Result<Step, String> {
    let shown = rect(values)?;
    values.exactly("progress")?;
    let progress = values.number("how far open, from 0 to 1")?;
    Ok(Step::Sidebar(SidebarStep::ExpectSidebar {
        sidebar,
        shown,
        progress,
    }))
}

fn rect(values: &mut Values) -> Result<Rect, String> {
    let x = values.number("an x in pixels")?;
    let y = values.number("a y in pixels")?;
    let size = app_area_size(values)?;
    Ok(Rect::new(Point::new(x, y), size))
}

fn read_window_growths(values: &mut Values) -> Result<Step, String> {
    let mut growths = Vec::new();
    if values.next_is("none") {
        values.exactly("none")?;
        return Ok(Step::Sidebar(SidebarStep::ExpectWindowGrowths(growths)));
    }
    loop {
        let left = values.number("pixels on the left")?;
        values.exactly("left")?;
        let right = values.number("pixels on the right")?;
        values.exactly("right")?;
        growths.push((left, right));
        if !values.next_is(",") {
            return Ok(Step::Sidebar(SidebarStep::ExpectWindowGrowths(growths)));
        }
        values.exactly(",")?;
    }
}

/// A rectangle as a script writes it, to a hundredth of a pixel.
pub fn rect_words(rect: Rect) -> String {
    format!(
        "{} {} {} by {}",
        hundredths(rect.origin.x),
        hundredths(rect.origin.y),
        hundredths(rect.size.width),
        hundredths(rect.size.height)
    )
}

/// A length to a hundredth, as a script writes it.
pub fn hundredths(length: f32) -> String {
    let text = format!("{length:.2}");
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}
