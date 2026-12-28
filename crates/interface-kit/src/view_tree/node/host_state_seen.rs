use std::rc::Rc;

use geometry::{Rect, Size};
use host_contract::{AppArea, HostState, SheetArea};

use crate::view_tree::node::SheetWanted;

/// The host's state, once the host has started the app, the platform sheet the kit asked the host for, and how many
/// times either has changed, which tells two apart.
///
/// The views in the platform sheet see the state with the sheet area as their app area.
#[derive(Clone, Debug, Default)]
pub struct HostStateSeen {
    seen: Rc<Seen>,
    lies_in_sheet: bool,
    changes: u64,
}

#[derive(Clone, Debug, Default)]
struct Seen {
    state: Option<HostState>,
    state_in_sheet: Option<HostState>,
    sheet_asked: Option<SheetWanted>,
}

impl PartialEq for HostStateSeen {
    fn eq(&self, other: &Self) -> bool {
        self.changes == other.changes && self.lies_in_sheet == other.lies_in_sheet
    }
}

impl HostStateSeen {
    pub fn state(&self) -> Option<&HostState> {
        if self.lies_in_sheet {
            self.seen.state_in_sheet.as_ref()
        } else {
            self.seen.state.as_ref()
        }
    }

    pub fn area(&self) -> Option<AppArea> {
        self.state().map(|state| state.area)
    }

    pub fn follow(&mut self, state: HostState) {
        self.seen = Rc::new(Seen {
            state_in_sheet: state.sheet.map(|sheet| seen_in(sheet, &state)),
            state: Some(state),
            sheet_asked: self.seen.sheet_asked,
        });
        self.changes += 1;
    }

    pub fn sheet(&self) -> Option<SheetArea> {
        self.state()?.sheet
    }

    /// How far in from the foot of the sheet area the platform covers it, an on-screen keyboard over the sheet
    /// included, as the views in the platform sheet see it: none for the views over the app area, which keep clear of
    /// what covers that by themselves.
    fn covered_foot_of_sheet(&self) -> f32 {
        self.area()
            .filter(|_| self.lies_in_sheet)
            .map_or(0.0, |area| area.covered.bottom)
    }

    /// The part of `area`, the whole area the views lie in, above what covers the foot of the sheet.
    pub fn above_covered_foot(&self, area: Rect) -> Rect {
        let height = (area.size.height - self.covered_foot_of_sheet()).max(0.0);
        Rect::new(area.origin, Size::new(area.size.width, height))
    }

    /// How much of the height of `region`, a part of the sheet area, lies under what covers the foot of the sheet.
    pub fn height_under_covered_foot(&self, region: Rect) -> f32 {
        let covered_foot = self.covered_foot_of_sheet();
        let foot_of_area = (self.area()).map_or(0.0, |area| SheetArea::CORNER.y + area.size.height);
        let foot_of_region = region.origin.y + region.size.height;
        (foot_of_region - (foot_of_area - covered_foot))
            .clamp(0.0, covered_foot.min(region.size.height))
    }

    pub fn sheet_asked(&self) -> Option<SheetWanted> {
        self.seen.sheet_asked
    }

    pub fn note_sheet_asked(&mut self, asked: Option<SheetWanted>) {
        Rc::make_mut(&mut self.seen).sheet_asked = asked;
        self.changes += 1;
    }

    /// The state as the views in the platform sheet see it, or `None` while the host shows no sheet.
    pub fn in_sheet(&self) -> Option<Self> {
        self.sheet().map(|_| Self {
            lies_in_sheet: true,
            ..self.clone()
        })
    }

    /// The state as the views of the overlay at `path` see it when they lie in the platform sheet, or `None` while the
    /// host shows no sheet asked for them.
    pub fn in_sheet_asked_for(&self, path: u64) -> Option<Self> {
        self.sheet_asked()
            .filter(|asked| asked.path == path)
            .and_then(|_| self.in_sheet())
    }

    /// Whether it is the state as the views in the platform sheet see it.
    pub const fn lies_in_sheet(&self) -> bool {
        self.lies_in_sheet
    }
}

fn seen_in(sheet: SheetArea, state: &HostState) -> HostState {
    HostState {
        area: AppArea {
            size: sheet.size,
            scale: state.area.scale,
            covered: sheet.covered,
            keyboard: None,
            window_buttons: None,
        },
        sheet: None,
        ..state.clone()
    }
}
