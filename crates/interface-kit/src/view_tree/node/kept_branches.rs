use std::cell::Cell;
use std::rc::Rc;

use drawing::Group;
use geometry::{Point, Rect, Size};
use reactive_values::{GatheredReads, Readable, revision};
use taffy::NodeId;

use crate::view_tree::layer::{FrameDrawing, LayerContent, LayerTotals, ROOT_PATH};
use crate::view_tree::node::{Layouts, Node, ParentPlace};
use crate::view_tree::view::View;

/// What the views of a branch of the view tree were last laid out, drawn or shown from: what its own views read, and
/// what the branches inside it did.
#[derive(Default)]
pub struct BranchReads {
    own: GatheredReads,
    inside: Vec<Rc<Self>>,
    moves_by_itself: bool,
    may_miss_some: bool,
    holds_paste_control: bool,
    newest_stamp_at_revision: Cell<Option<(u64, u64)>>,
}

impl BranchReads {
    fn changed_after(&self, stamp: u64) -> bool {
        self.moves_by_itself || self.newest_stamp() > stamp
    }

    fn newest_stamp(&self) -> u64 {
        let now = revision();
        if let Some((at, newest)) = self.newest_stamp_at_revision.get()
            && at == now
        {
            return newest;
        }
        let newest = (self.inside.iter())
            .map(|inside| inside.newest_stamp())
            .fold(self.own.newest_stamp(), u64::max);
        self.newest_stamp_at_revision.set(Some((now, newest)));
        newest
    }
}

#[derive(Clone, PartialEq)]
struct BranchPlace {
    parent: ParentPlace,
    laid_out_at: Point,
    size: Size,
}

#[derive(Clone, Copy, PartialEq)]
struct BranchSurroundings {
    frame: FrameDrawing,
    parent_in_layer: Point,
    layer_drawn: Point,
}

struct BranchDrawing {
    surroundings: BranchSurroundings,
    group: Group,
    totals: LayerTotals,
}

/// What a branch of the view tree last drew, and what that covered in its layer.
pub struct LastDrawnBranch<'branch> {
    pub group: &'branch Group,
    pub covered: Option<Rect>,
}

/// What the view at the head of a branch of the tree keeps of it, so that the frame's walks leave the branch out
/// while nothing it is laid out or drawn from changes.
pub struct KeptBranch {
    reads: Rc<BranchReads>,
    visited_since_drawn: bool,
    updated_at: u64,
    placed_at: u64,
    drawn_at: u64,
    reads_gathered_at: Option<u64>,
    place: Option<BranchPlace>,
    drawing: Option<BranchDrawing>,
    drawing_reused: bool,
}

pub const fn keeps_branch<A>(view: &View<A>, path: u64) -> bool {
    !view.scope_owners.is_empty() || (path != ROOT_PATH && !view.children.is_empty())
}

impl KeptBranch {
    pub fn boxed() -> Box<Self> {
        Box::new(Self {
            reads: Rc::default(),
            visited_since_drawn: true,
            updated_at: 0,
            placed_at: 0,
            drawn_at: 0,
            reads_gathered_at: None,
            place: None,
            drawing: None,
            drawing_reused: false,
        })
    }

    fn changed_after(&self, stamp: u64) -> bool {
        self.visited_since_drawn || self.reads.changed_after(stamp)
    }

    fn visit_to_update(&mut self) -> bool {
        if !self.changed_after(self.updated_at) {
            return false;
        }
        self.updated_at = revision();
        self.visited_since_drawn = true;
        true
    }

    fn visit_to_place(&mut self, place: BranchPlace) -> bool {
        if self.place.as_ref() == Some(&place) && !self.changed_after(self.placed_at) {
            return false;
        }
        self.place = Some(place);
        self.placed_at = revision();
        self.visited_since_drawn = true;
        true
    }

    fn reads_may_differ(&self) -> bool {
        self.reads.may_miss_some
            || (self.reads_gathered_at).is_none_or(|stamp| self.reads.changed_after(stamp))
    }

    fn reads_unchanged_after(&self, stamp: u64) -> bool {
        !self.reads.may_miss_some
            && !self.reads.holds_paste_control
            && !self.visited_since_drawn
            && !self.reads.changed_after(stamp)
    }

    fn kept_drawing(&self, surroundings: BranchSurroundings) -> Option<&BranchDrawing> {
        (self.drawing.as_ref())
            .filter(|drawing| drawing.surroundings == surroundings)
            .filter(|_| !self.changed_after(self.drawn_at))
    }
}

impl<A: Clone + 'static> Node<A> {
    pub(super) fn left_out_of_layout_update(&mut self) -> Option<NodeId> {
        let id = self.layout_id?;
        let branch = self.kept_branch.as_mut()?;
        (!branch.visit_to_update()).then_some(id)
    }

    pub(super) fn left_out_of_placing(&mut self, layouts: &Layouts, parent: &ParentPlace) -> bool {
        let (Some(branch), Some(id)) = (&mut self.kept_branch, self.layout_id) else {
            return false;
        };
        let layout = layouts
            .layout(id)
            .expect("a mounted view's layout node is in the layout tree");
        !branch.visit_to_place(BranchPlace {
            parent: parent.clone(),
            laid_out_at: Point::new(layout.location.x, layout.location.y),
            size: Size::new(layout.size.width, layout.size.height),
        })
    }

    pub(super) fn group_of_branch(
        &mut self,
        frame: &FrameDrawing,
        parent_in_layer: Point,
        content: &mut LayerContent,
        draw: impl FnOnce(&mut Self, &mut LayerContent) -> Group,
    ) -> Group {
        let Some(branch) = &mut self.kept_branch else {
            return draw(self, content);
        };
        let surroundings = BranchSurroundings {
            frame: *frame,
            parent_in_layer,
            layer_drawn: content.place,
        };
        if let Some(kept) = branch.kept_drawing(surroundings) {
            content.take_in_totals(kept.totals);
            let group = kept.group.clone();
            branch.drawing_reused = true;
            return group;
        }
        let drawn_at = revision();
        let totals_before = std::mem::take(&mut content.totals);
        let group = draw(self, content);
        let totals = content.totals;
        content.take_in_totals(totals_before);
        self.gather_branch_reads_that_may_differ();
        if let Some(branch) = &mut self.kept_branch {
            branch.visited_since_drawn = false;
            branch.drawn_at = drawn_at;
            branch.drawing_reused = false;
            branch.drawing = Some(BranchDrawing {
                surroundings,
                group: group.clone(),
                totals,
            });
        }
        group
    }

    pub(super) fn branch_last_drawn(&self) -> Option<LastDrawnBranch<'_>> {
        let drawing = self.kept_branch.as_ref()?.drawing.as_ref()?;
        Some(LastDrawnBranch {
            group: &drawing.group,
            covered: drawing.totals.covered,
        })
    }

    pub(super) fn branch_reads_unchanged_after(&self, stamp: u64) -> bool {
        (self.kept_branch.as_ref()).is_some_and(|branch| branch.reads_unchanged_after(stamp))
    }

    pub(super) fn last_frame_left_branch_out(&self) -> bool {
        (self.kept_branch.as_ref()).is_some_and(|branch| branch.drawing_reused)
    }

    pub(super) fn bring_layout_values_up_to_date(&self) {
        let _size = self.measured.map(|measured| measured.get());
        let _style = self.styled.map(|styled| styled.get());
        self.layering.bring_group_numbers_up_to_date();
    }

    fn gather_branch_reads_that_may_differ(&mut self) {
        let Some(branch) = (self.kept_branch.as_ref()).filter(|branch| branch.reads_may_differ())
        else {
            return;
        };
        let mut reads = BranchReads {
            own: GatheredReads::with_room_of(&branch.reads.own),
            inside: Vec::with_capacity(branch.reads.inside.len()),
            ..BranchReads::default()
        };
        self.gather_branch_reads(&mut reads);
        if let Some(branch) = &mut self.kept_branch {
            branch.reads = Rc::new(reads);
            branch.reads_gathered_at = Some(branch.updated_at);
        }
    }

    fn gather_branch_reads(&self, reads: &mut BranchReads) {
        self.gather_own_reads(&mut reads.own);
        reads.moves_by_itself |= self.moves_by_itself();
        reads.may_miss_some |= self.scroller.is_some() || !self.layering.is_in_drawn_area();
        reads.holds_paste_control |= self.paste_control_look.is_some();
        for child in &self.children {
            match &child.kept_branch {
                Some(inside) => {
                    reads.moves_by_itself |= inside.reads.moves_by_itself;
                    reads.may_miss_some |= inside.reads.may_miss_some;
                    reads.holds_paste_control |= inside.reads.holds_paste_control;
                    reads.inside.push(Rc::clone(&inside.reads));
                }
                None => child.gather_branch_reads(reads),
            }
        }
    }

    fn gather_own_reads(&self, reads: &mut GatheredReads) {
        reads.gather(self.drawing);
        if let Some(measured) = self.measured {
            reads.gather(measured);
        }
        if let Some(styled) = self.styled {
            reads.gather(styled);
        }
        if let Some(shown_when) = &self.shown_when {
            reads.gather(shown_when.shown);
        }
        for overlay in &self.overlays {
            overlay.gather_reads(reads);
        }
        self.reach.gather_reads(reads);
        self.layering.gather_reads(reads);
        if let Some(scroller) = &self.scroller {
            scroller.gather_reads(reads);
        }
        if let Some(keyed) = &self.keyed {
            reads.gather(keyed.keys);
        }
        if let Some(rows) = &self.rows {
            rows.gather_reads(reads);
        }
    }

    fn moves_by_itself(&self) -> bool {
        self.overlays
            .iter()
            .any(|overlay| overlay.mounted().is_some())
            || (self.scroller.as_ref()).is_some_and(|scroller| !scroller.is_settled())
            || self
                .rows
                .as_ref()
                .is_some_and(|rows| rows.glides_at(self.frame.time.get_untracked_for_kit()))
    }
}
