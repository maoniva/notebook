use host_apple::Utf16Range;
use host_ios::AppScene;
use objc2_core_foundation::CGPoint;
use objc2_ui_kit::{UIScrollView, UIView};

use super::super::plan::Step;
use super::pass::State;

impl State {
    pub(super) fn take_at_once(&mut self, step: Step, scene: &AppScene) {
        match step {
            Step::Footprint(label) => self.note_footprint(label),
            Step::KeepFrame(part) => match scene.frame_on_screen() {
                Some(frame) => self.kept_frames.push(frame),
                None => self.problems.push(format!(
                    "No frame was on screen to keep as {}.",
                    part.words()
                )),
            },
            Step::PlaceCaret => self.place_caret(scene),
            Step::PutKeyboardAway => scene.unfocus(),
            Step::TapCaretInPlace => {
                self.records.note_cause("driven tap on the caret");
                scene.tap_caret_in_place();
            }
            Step::BeginLayerScenario { name, kind } => {
                self.records.begin_section(name, kind);
                self.one_section_for_every_step = true;
            }
            Step::EndLayerScenario => {
                self.one_section_for_every_step = false;
                self.records.keep_section();
            }
            Step::PostSoFar => self.post_so_far(scene),
            Step::Rest(_)
            | Step::Pan { .. }
            | Step::ScrollNotebookView(_)
            | Step::ScrollNoteList(_)
            | Step::Type(_)
            | Step::TurnShape(_)
            | Step::Redraw(_) => {}
        }
    }

    fn place_caret(&mut self, scene: &AppScene) {
        scene.focus();
        let caret = scene
            .scroll_view()
            .map(|view| caret_point_in_middle(&view))
            .and_then(|point| scene.units_at_screen_point(point));
        match caret {
            Some(units) => scene.select(Utf16Range {
                start: units,
                end: units,
            }),
            None => self
                .problems
                .push("No place for the caret was found to type at.".to_owned()),
        }
    }
}

fn caret_point_in_middle(view: &UIScrollView) -> CGPoint {
    let shown: &UIView = view;
    let bounds = shown.bounds();
    let middle = CGPoint::new(
        bounds.size.width.mul_add(0.5, bounds.origin.x),
        bounds.size.height.mul_add(0.4, bounds.origin.y),
    );
    shown.convertPoint_toView(middle, None)
}
