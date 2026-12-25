use drawing::Colour;
use geometry::{Point, Rect};
use host_contract::{Appearance, Frame};
use interface_kit::{DescribesControls, SidebarPlace};
use notebook_app::NotebookApp;
use notebook_drawing::{TypeSettings, Typography};
use notebook_editor::{ChromeRegion, Sidebar};
use notebook_toolbar::{FINGER_CONTROLS, MOUSE_CONTROLS};

use super::ScriptRun;
use super::control_checks::TOOLBAR_CONTROL;
use super::drawn_checks::block_top_of;
use crate::drawn_items::{DrawnItem, DrawnShape, SAME_PLACE_SLACK, laid_out_items};
use crate::layer_checks::KeptImageDrawnAgain;
use crate::script::drawn_blocks::{BlockCorner, DrawnBlockTexts};
use crate::script::drawn_fills::{carets_of, fills_of, toolbars_of};
use crate::script::drawn_in_steps::{themes, written_rect};
use crate::script::kept_image_steps::check_kept_images_drawn_again;
use crate::script::sidebar_steps::hundredths;
use crate::script::slot_steps::check_laid_slots;
use crate::script::steps::Expectation;

impl ScriptRun {
    pub(super) fn check_slots_laid(&self, step: &Expectation) -> Result<(), String> {
        check_laid_slots(&self.host.slots_laid()?, step)
    }

    pub(super) fn check_layers(&mut self) -> Result<(), String> {
        let Some(layer_checks) = &mut self.layer_checks else {
            return Ok(());
        };
        let app = self.host.app();
        layer_checks.check_while_switched_on(self.host.last_frame(), &|key| app.name_of_layer(key))
    }

    pub(super) fn check_kept_images(&self, expected: &[KeptImageDrawnAgain]) -> Result<(), String> {
        check_kept_images_drawn_again(self.layer_checks.as_ref(), expected)
    }

    pub(super) fn check_records_against_frame(&self) -> Result<(), String> {
        let Some(frame) = self.host.last_frame() else {
            return Ok(());
        };
        let app = self.host.app();
        let appearance = self.appearance_drawn_in();
        let laid_out = laid_out_items(frame);
        let colours = RecordColours::of(appearance);
        check_block_tops_against_frame(frame, app)?;
        check_caret_against_frame(app, &laid_out, colours.ink)?;
        check_toolbar_against_frame(frame, app, &laid_out, colours)?;
        check_sidebars_against_frame(app, &laid_out, colours.paper)
    }
}

#[derive(Clone, Copy)]
struct RecordColours {
    ink: Colour,
    paper: Colour,
    row_fill: Colour,
    row_shadow: Colour,
}

impl RecordColours {
    const fn of(appearance: Appearance) -> Self {
        let (notebook, kit) = themes(appearance);
        Self {
            ink: notebook.ink,
            paper: notebook.paper,
            row_fill: kit.row_fill,
            row_shadow: kit.row_shadow,
        }
    }
}

fn disagreement(record: &str, drawn: &str) -> String {
    format!("the app records {record}, but the frame it drew {drawn}")
}

fn check_block_tops_against_frame(frame: &Frame, app: &NotebookApp) -> Result<(), String> {
    let texts = DrawnBlockTexts::of(frame);
    let viewport_offset = app.drawn_viewport_offset();
    let bounce = app.drawn_bounce();
    for (block_number, placed) in (1..).zip(app.drawn_blocks()) {
        let drawn_away = app
            .blocks_drawn_at()
            .iter()
            .find(|(block, _)| *block == placed.block)
            .is_some_and(|(_, recorded_at)| {
                block_top_of(recorded_at.y, viewport_offset, bounce) != placed.block_top
            });
        if drawn_away {
            continue;
        }
        let record = format!(
            "block {block_number} of the frame at the block top {}",
            placed.block_top
        );
        match texts.corner_of(app, placed.block, Point::default()) {
            BlockCorner::Read(corner) => {
                let drawn_top = block_top_of(corner.y, viewport_offset, bounce);
                if drawn_top != placed.block_top {
                    return Err(disagreement(
                        &record,
                        &format!("draws its glyphs at the block top {drawn_top}"),
                    ));
                }
            }
            BlockCorner::Recorded(_) => {}
            BlockCorner::NotDrawn if bounce != 0 => {}
            BlockCorner::NotDrawn => {
                return Err(disagreement(&record, "draws none of its glyphs"));
            }
        }
    }
    Ok(())
}

fn check_caret_against_frame(
    app: &NotebookApp,
    laid_out: &[DrawnItem],
    ink: Colour,
) -> Result<(), String> {
    let Some(caret) = app.drawn_caret() else {
        return Ok(());
    };
    let caret_width =
        f32::from(Typography::of(TypeSettings::at_text_size(app.text_size())).caret_width);
    let carets = carets_of(laid_out, ink, caret_width);
    if carets.contains(&caret) {
        return Ok(());
    }
    Err(disagreement(
        &format!("the caret at {}", written_rect(caret)),
        &format!("fills a caret in the ink {}", written_rects(&carets)),
    ))
}

fn check_toolbar_against_frame(
    frame: &Frame,
    app: &NotebookApp,
    laid_out: &[DrawnItem],
    colours: RecordColours,
) -> Result<(), String> {
    let Some((toolbar, _)) = app.drawn_toolbar() else {
        return Ok(());
    };
    if app.drawn_toolbar_opacity() == 0 {
        return Ok(());
    }
    let toolbars = toolbars_of(laid_out, colours.row_fill, colours.row_shadow);
    if !toolbars.contains(&toolbar) {
        return Err(disagreement(
            &format!("the toolbar at {}", written_rect(toolbar)),
            &format!(
                "draws a rounded rectangle with its shadow {}",
                written_rects(&toolbars)
            ),
        ));
    }
    let host_draws = frame
        .display_list
        .paste_control_slot()
        .map(|control| control.place.rect);
    let toolbar_items: Vec<&DrawnItem> = laid_out
        .iter()
        .filter(|item| !is_toolbar_background(item, toolbar, colours))
        .collect();
    let descriptions = app.control_descriptions();
    for described in descriptions.as_slice() {
        let control = described.rect;
        let in_the_toolbar = described
            .parent
            .is_some_and(|parent| parent.control == TOOLBAR_CONTROL && parent.part == 0);
        let cut_to_the_bar = control.origin.x <= toolbar.origin.x
            || control.origin.x + control.size.width >= toolbar.origin.x + toolbar.size.width;
        if !in_the_toolbar || cut_to_the_bar {
            continue;
        }
        if !toolbar.holds_within(control, SAME_PLACE_SLACK) || host_draws == Some(control) {
            continue;
        }
        if toolbar_items
            .iter()
            .any(|item| control.holds_within(item.bounds, SAME_PLACE_SLACK))
        {
            continue;
        }
        return Err(disagreement(
            &format!(
                "the toolbar's control for \"{}\" at {}",
                toolbar_control_name(&described.label),
                written_rect(control)
            ),
            "draws nothing inside it",
        ));
    }
    Ok(())
}

fn toolbar_control_name(label: &str) -> &str {
    FINGER_CONTROLS
        .iter()
        .chain(MOUSE_CONTROLS)
        .find(|control| control.label == label)
        .map_or(label, |control| control.name)
}

fn is_toolbar_background(item: &DrawnItem, toolbar: Rect, colours: RecordColours) -> bool {
    item.bounds == toolbar
        && match item.shape {
            DrawnShape::Shadow { .. } => item.colour == colours.row_shadow,
            DrawnShape::RoundedRect { .. } => item.colour == colours.row_fill,
            _ => false,
        }
}

const PANE_ROUNDED_WITHIN: f32 = 0.5 + SAME_PLACE_SLACK;

fn check_sidebars_against_frame(
    app: &NotebookApp,
    laid_out: &[DrawnItem],
    paper: Colour,
) -> Result<(), String> {
    let strip_offset = app.strip_offset();
    for (sidebar, name, place) in [
        (Sidebar::Notes, "notes sidebar", app.notes_sidebar_place()),
        (Sidebar::Info, "info sidebar", app.info_sidebar_place()),
    ] {
        let Some(place) = place else {
            continue;
        };
        if !sidebar_drawn(app, sidebar, place, strip_offset.is_some()) {
            continue;
        }
        let paper_fills = fills_of(laid_out, paper);
        let filled = place.content;
        if paper_fills
            .iter()
            .any(|fill| fill.near(filled, PANE_ROUNDED_WITHIN))
        {
            continue;
        }
        let record = strip_offset.map_or_else(
            || {
                format!(
                    "the {name} shown at {}, which it lays out at {}",
                    written_rect(place.shown),
                    written_rect(place.content)
                )
            },
            |offset| {
                format!(
                    "the strip at {}, which lays the {name} out at {}",
                    hundredths(offset),
                    written_rect(place.content)
                )
            },
        );
        let same_height: Vec<Rect> = paper_fills
            .into_iter()
            .filter(|fill| (fill.size.height - filled.size.height).abs() < SAME_PLACE_SLACK)
            .collect();
        return Err(disagreement(
            &record,
            &format!(
                "fills the paper as tall as it {}",
                written_rects(&same_height)
            ),
        ));
    }
    Ok(())
}

fn sidebar_drawn(app: &NotebookApp, sidebar: Sidebar, place: SidebarPlace, on_strip: bool) -> bool {
    if on_strip {
        return place.shown.size.width > 0.0;
    }
    let chrome_opacity = app
        .chrome_opacity(ChromeRegion::Sidebar(sidebar))
        .unwrap_or(1.0);
    place.shows() && geometry::opacity_nearest(f64::from(chrome_opacity) * 255.0) > 0
}

fn written_rects(rects: &[Rect]) -> String {
    if rects.is_empty() {
        return "nowhere".to_owned();
    }
    let written = rects
        .iter()
        .map(|rect| written_rect(*rect))
        .collect::<Vec<_>>()
        .join(", ");
    format!("at {written}")
}
