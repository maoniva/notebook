use crate::view_tree::node::Node;
use crate::view_tree::sent::Sent;
use crate::view_tree::view::PageBehindSheet;

/// The platform sheet the views want shown: the path of the overlay whose views lie in it, and the height it asks for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SheetWanted {
    pub path: u64,
    pub height: f32,
}

impl<A: Clone + 'static> Node<A> {
    /// The first platform sheet, in tree order, whose value is true, whether or not its views are set up yet.
    pub fn sheet_wanted(&self) -> Option<SheetWanted> {
        let mut wanted = None;
        self.visit_overlays(&mut |overlay| {
            if let Some(sheet) = overlay.sheet().filter(|_| wanted.is_none())
                && overlay.is_wanted()
            {
                wanted = Some(SheetWanted {
                    path: overlay.path(),
                    height: sheet.height,
                });
            }
        });
        wanted
    }

    /// The action that closes the platform sheet at `path`, or `None` once its value turned false.
    pub fn closing_action_of_sheet_at(&self, path: u64) -> Option<Sent<A>> {
        let mut close = None;
        self.visit_overlays(&mut |overlay| {
            if overlay.path() == path && overlay.is_wanted() {
                close = overlay.closing_action();
            }
        });
        close
    }

    /// Whether the topmost open overlay is the platform sheet itself, rather than an overlay over it.
    pub fn sheet_is_topmost(&self) -> bool {
        self.topmost_open()
            .is_some_and(|topmost| topmost.sheet().is_some())
    }

    /// What the person can do on the page behind the platform sheet that shows or is wanted, or `None` without one.
    pub fn page_behind_the_sheet(&self) -> Option<PageBehindSheet> {
        let mut page_behind = None;
        self.visit_overlays(&mut |overlay| {
            if (overlay.open().is_some() || overlay.is_wanted())
                && let Some(sheet) = overlay.sheet()
            {
                page_behind = Some(sheet.page_behind);
            }
        });
        page_behind
    }

    /// Whether this overlay lies in the platform sheet, as the sheet's own views and the overlays they open do.
    pub const fn lies_in_sheet(&self) -> bool {
        self.lies_in_sheet
    }
}
