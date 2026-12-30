use std::cell::Cell;
use std::sync::Arc;

use drawing::{DisplayList, SegmentedControlContent};
use geometry::{Point, Rect, Size};
use host_contract::{
    Appearance, EventOutcome, HitKind, HostEvent, HostEventKind, HostState, RequestId,
    ServiceRequest, ServiceResult,
};
use reactive_values::{Derived, Reactive, Readable, derived_for_kit};

use crate::describing::{
    ControlDescription, ControlDescriptions, ControlId, ControlState, ControlStates, Role,
};
use crate::form::host_theme_at_form_row_sizes;
use crate::segmented_control::{FormSegment, actions_of, one_tab_stop, segment_widths, words_of};
use crate::view_tree::{DrawContext, Leaf, LeafContext, Property, Style, View, column, leaf};

struct PlatformSegmentedControl<A> {
    segments: Vec<FormSegment<A>>,
    chosen: Derived<Option<usize>>,
    laid_out: Cell<Size>,
    size: SizeOfPlatformControl,
}

struct SizeOfPlatformControl {
    drawn: Derived<Size>,
    natural: Reactive<Option<Size>>,
    measured_in: Cell<Option<MeasuredIn>>,
    wants_measuring: Cell<bool>,
    asked: Cell<Option<RequestId>>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct MeasuredIn {
    appearance: Appearance,
    body_text_size: u16,
}

impl<A: Clone + 'static> Leaf<A> for PlatformSegmentedControl<A> {
    fn measure(&self) -> Size {
        let SizeOfPlatformControl { natural, drawn, .. } = &self.size;
        natural.get().unwrap_or_else(|| drawn.get())
    }

    fn draw(&self, _: &DrawContext, _: &mut DisplayList) {}

    fn sized(&self, size: Size) {
        self.laid_out.set(size);
    }

    fn describe(&self, descriptions: &mut ControlDescriptions) {
        let Size { width, height } = self.laid_out.get();
        let segment_count = u16::try_from(self.segments.len()).unwrap_or(u16::MAX);
        let segment_size = Size::new(width / f32::from(segment_count), height);
        let mut across = 0.0;
        for (index, segment) in self.segments.iter().enumerate() {
            descriptions.push(ControlDescription {
                id: ControlId::new(segment.name, 0),
                parent: None,
                role: Role::Segment,
                label: segment.words.to_owned(),
                value: None,
                rect: Rect::new(Point::new(across, 0.0), segment_size),
                states: ControlStates::NONE
                    .with_if(ControlState::On, self.chosen.get() == Some(index)),
                place_in_set: None,
                steps: None,
                problem: None,
            });
            across += segment_size.width;
        }
    }

    fn follow_host(&self, state: &HostState) {
        let measured_in = Some(MeasuredIn {
            appearance: state.preferences.appearance,
            body_text_size: state.preferences.body_text_size,
        });
        if self.size.measured_in.replace(measured_in) != measured_in {
            self.size.wants_measuring.set(true);
        }
    }

    fn ask_unprompted(&self, ask: &mut dyn FnMut(ServiceRequest) -> RequestId) {
        if self.size.wants_measuring.take() {
            let id = ask(ServiceRequest::MeasureSegmentedControl {
                segments: words_of(&self.segments),
            });
            self.size.asked.set(Some(id));
        }
    }

    fn reply(&self, id: RequestId, result: &ServiceResult, _: &mut LeafContext<'_, A>) {
        if self.size.asked.get() == Some(id)
            && let ServiceResult::SegmentedControlMeasured(size) = result
        {
            self.size.natural.set(Some(*size));
        }
    }

    fn platform_event(&self, event: &HostEvent, context: &mut LeafContext<'_, A>) -> EventOutcome {
        let HostEventKind::PlatformSegmentChosen { segment, .. } = event.kind else {
            return EventOutcome::Ignored;
        };
        let Some(segment) = self.segments.get(segment) else {
            return EventOutcome::Ignored;
        };
        context.send(segment.action.clone());
        EventOutcome::Handled
    }
}

/// The platform's version of a [`crate::segmented_control`], for the adaptive component alone.
pub fn platform_segmented_control<A: Clone + 'static>(
    name: &'static str,
    label: &'static str,
    chosen: impl Property<Option<usize>> + Copy,
    segments: Vec<FormSegment<A>>,
) -> View<A> {
    let (theme, follower) = host_theme_at_form_row_sizes("platform segmented control theme");
    let widths = segment_widths(theme, words_of(&segments));
    let drawn = derived_for_kit("drawn segmented control size", move || {
        let height = theme.with(|theme| f32::from(theme.sizes.control_size));
        Size::new(
            widths.with(|widths| widths.iter().copied().map(f32::from).sum()),
            height,
        )
    });
    let words = words_of(&segments);
    let segment_count = segments.len();
    let chosen_segment = derived_for_kit("segment chosen in the platform's control", move || {
        chosen.read_with(|chosen| chosen.filter(|index| *index < segment_count))
    });
    let content = derived_for_kit("platform segmented control content", move || {
        Some(Arc::new(SegmentedControlContent {
            label,
            segments: words.clone(),
            chosen: chosen_segment.get(),
        }))
    });
    let actions = actions_of(&segments);
    let control = leaf(
        "platform segmented control",
        PlatformSegmentedControl {
            segments,
            chosen: chosen_segment,
            laid_out: Cell::new(Size::new(0.0, 0.0)),
            size: SizeOfPlatformControl {
                drawn,
                natural: Reactive::new_for_kit("platform segmented control natural size", None),
                measured_in: Cell::new(None),
                wants_measuring: Cell::new(false),
                asked: Cell::new(None),
            },
        },
    )
    .style(Style {
        shrink: 0.0,
        ..Style::COLUMN
    })
    .hit_kind(HitKind::ControlLettingPans)
    .platform_segmented_control_over(content);
    one_tab_stop(column((follower, control)), name, label, chosen, actions)
}
