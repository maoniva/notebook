use std::rc::Rc;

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
