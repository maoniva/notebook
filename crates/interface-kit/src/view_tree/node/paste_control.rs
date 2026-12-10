use drawing::ClippedPlace;
use geometry::Rect;
use host_contract::PlatformPasteControl;
use reactive_values::Readable;

use crate::view_tree::node::Node;

#[derive(Clone, Copy, Default)]
struct AroundPasteControl {
    clip: Option<Clip>,
    out_of_reach: bool,
}

#[derive(Clone, Copy)]
struct Clip {
    rect: Rect,
    corner_radius: f32,
}

impl<A: Clone + 'static> Node<A> {
    /// The platform paste control of the first view, in tree order, that places one or lies under one, where the
    /// last frame drew that view.
    pub fn paste_control(&self) -> Option<PlatformPasteControl> {
        self.paste_control_within(AroundPasteControl::default())
    }

    fn paste_control_within(&self, around: AroundPasteControl) -> Option<PlatformPasteControl> {
        let around = AroundPasteControl {
            out_of_reach: around.out_of_reach || self.reach.is_out_of_reach(),
            ..around
        };
        if let Some(control) = self.leaf.as_ref().and_then(|leaf| leaf.paste_control()) {
            return Some(PlatformPasteControl {
                takes_presses: control.takes_presses && !around.out_of_reach,
                ..control
            });
        }
        if let Some(control) = self.paste_control_over_own_place(around) {
            return Some(control);
        }
        let inside = if self.clips_children() {
            AroundPasteControl {
                clip: Some(Clip {
                    rect: self.drawn_rect(),
                    corner_radius: self.clip_corner_radius(),
                }),
                ..around
            }
        } else {
            around
        };
        self.children
            .iter()
            .find_map(|child| child.paste_control_within(inside))
    }

    fn paste_control_over_own_place(
        &self,
        around: AroundPasteControl,
    ) -> Option<PlatformPasteControl> {
        let look = self.paste_control_look?.get()?;
        let rect = self.drawn_rect();
        let clip = around.clip.unwrap_or(Clip {
            rect,
            corner_radius: 0.0,
        });
        rect.overlap(clip.rect)?;
        Some(PlatformPasteControl {
            place: ClippedPlace {
                rect,
                clip: clip.rect,
                clip_corner_radius: clip.corner_radius,
            },
            ink: look.ink,
            fill: look.fill,
            opacity: look.opacity,
            scaling: look.scaling,
            takes_presses: look.takes_presses && !around.out_of_reach,
        })
    }

    const fn drawn_rect(&self) -> Rect {
        Rect::new(self.drawn_place, self.rect.size)
    }
}
