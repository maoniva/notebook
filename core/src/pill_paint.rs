use vello::Scene;
use vello::kurbo::{Affine, Rect as Area, RoundedRect};
use vello::peniko::{Color, Fill};

use crate::geometry::Rect;
use crate::layout::TextLayout;
use crate::paint::{Painter, Placement};
use crate::pill::{Look, Pill};

const DEBUG_PILL: Color = Color::from_rgb8(0, 0, 255);
const SEPARATOR_INSET: f64 = 10.0;
const SHADOW_BLUR: f64 = 10.0;
const SHADOW_DROP: f64 = 3.0;
const ON_RADIUS: f64 = 8.0;

impl Painter {
    pub fn paint_pill(&mut self, scene: &mut Scene, pill: &Pill, look: Look, labels: &[TextLayout], at: Placement) {
        let content = Affine::IDENTITY;
        let px = |rect: Rect| {
            let x0 = (rect.x * at.scale + at.content_x).round();
            let y0 = (rect.y * at.scale + at.content_y).round();
            Area::new(x0, y0, x0 + (rect.width * at.scale).round(), y0 + (rect.height * at.scale).round())
        };
        let body = px(pill.rect);
        let radius = body.height() / 2.0;
        let palette = self.palette;
        let fill = if look.debug { DEBUG_PILL } else { palette.pill };
        if !look.debug {
            let drop = Affine::translate((0.0, SHADOW_DROP * at.scale));
            scene.draw_blurred_rounded_rect(content * drop, body, palette.pill_shadow, radius, SHADOW_BLUR * at.scale);
        }
        scene.fill(Fill::NonZero, content, fill, None, &RoundedRect::from_rect(body, radius));
        for slot in &pill.slots[1..] {
            let x = (slot.x * at.scale + at.content_x).round();
            let line = Area::new(x, body.y0 + SEPARATOR_INSET * at.scale, x + 1.0, body.y1 - SEPARATOR_INSET * at.scale);
            scene.fill(Fill::NonZero, content, palette.separator, None, &line);
        }
        if let Some(pressed) = look.pressed.filter(|slot| *slot < 3) {
            let area = px(pill.slots[pressed]);
            scene.fill(Fill::NonZero, content, palette.pressed, None, &RoundedRect::from_rect(area, ON_RADIUS * at.scale));
        }
        if look.bold_on {
            let area = px(pill.slots[0]).inset(-2.0 * at.scale);
            scene.fill(Fill::NonZero, content, palette.marked, None, &RoundedRect::from_rect(area, ON_RADIUS * at.scale));
        }
        for (index, label) in labels.iter().enumerate().take(3) {
            let slot = px(pill.slots[index]);
            let x = (slot.x0 + (slot.width() - f64::from(label.width())) / 2.0).round();
            let y = (slot.y0 + (slot.height() - f64::from(label.height())) / 2.0).round();
            let color = if index == 0 && look.bold_on { palette.pill } else { palette.text };
            self.glyphs.draw(scene, label, color, false, content * Affine::translate((x, y)));
        }
    }
}
