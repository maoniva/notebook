use geometry::{Rect, Scaling};

use super::ScriptRun;
use crate::drawn_items::{DrawnRow, first_row_drawn, laid_out_items};
use crate::script::drawn_fills::{chosen_segments_of, same_place, toolbars_of};
use crate::script::drawn_in_steps::themes;
use crate::script::toolbar_steps::{ExpectedControl, ToolbarStep};

impl ScriptRun {
    pub(super) fn take_toolbar_step(&mut self, step: &ToolbarStep) -> Result<(), String> {
        let outcome = match *step {
            ToolbarStep::Covered(covered) => {
                let keyboard = self.host.state().area.keyboard;
                self.host.cover_app_area(covered, keyboard)?
            }
            ToolbarStep::Keyboard(height) => {
                let state = self.host.state();
                let size = state.area.size;
                let keyboard = height.map(|height| {
                    Rect::new(
                        geometry::Point::new(0.0, size.height - height),
                        geometry::Size::new(size.width, height),
                    )
                });
                self.host.cover_app_area(state.area.covered, keyboard)?
            }
            ToolbarStep::PlatformSelects(selection) => self.host.select_by_platform(selection)?,
            ToolbarStep::PlatformSendsSelectAll => self.host.select_all_by_platform()?,
            ToolbarStep::PlatformAsksForEditMenu { after_tap_in_place } => {
                self.host.ask_for_edit_menu(after_tap_in_place)?
            }
            ToolbarStep::PlatformDragsSelection { started } => {
                self.host.drag_selection_by_platform(started)?
            }
            ToolbarStep::KeyboardFloatsCaret { started } => {
                self.host.float_caret_by_keyboard(started)?
            }
            ToolbarStep::ExpectToolbar(expected) => return self.check_toolbar(expected),
            ToolbarStep::ExpectChosenHeading(_)
            | ToolbarStep::ExpectToolbarOpacity(_)
            | ToolbarStep::ExpectToolbarScaling(_) => {
                return self.check_toolbar_animation(step);
            }
            ToolbarStep::ExpectControls(ref expected) => {
                return self.check_toolbar_controls(expected);
            }
            ToolbarStep::PressPlatformPasteControl => self.host.press_platform_paste_control()?,
            ToolbarStep::ExpectPasteControl(_)
            | ToolbarStep::ExpectPasteControlColours { .. }
            | ToolbarStep::ExpectPasteControlOpacity { .. }
            | ToolbarStep::ExpectPasteControlScaling(_) => {
                return self.check_paste_control(step);
            }
            ToolbarStep::ExpectEditMenusShown(expected) => {
                return match self.host.edit_menus_shown() {
                    Some(shown) if shown == expected => Ok(()),
                    Some(shown) => Err(format!(
                        "expected the app to have asked for the platform's edit menu {expected} times, but it asked {shown} times"
                    )),
                    None => Err(
                        "this host cannot tell when the app asks for the platform's edit menu"
                            .to_owned(),
                    ),
                };
            }
        };
        self.last_outcome = Some(outcome);
        Ok(())
    }

    fn drawn_toolbar_row(&self) -> Option<DrawnRow> {
        let frame = self.host.last_frame()?;
        let (_, kit) = themes(self.host.state().preferences.appearance);
        first_row_drawn(frame, kit.row_fill, kit.row_shadow)
    }

    fn chosen_heading_drawn(&self) -> Option<Rect> {
        let frame = self.host.last_frame()?;
        let state = self.host.state();
        let (_, kit) = themes(state.preferences.appearance);
        let theme = kit.for_pointer(state.abilities.primary_pointer);
        chosen_segments_of(&laid_out_items(frame), &theme)
            .first()
            .copied()
    }

    fn check_toolbar_animation(&self, step: &ToolbarStep) -> Result<(), String> {
        match *step {
            ToolbarStep::ExpectChosenHeading(expected) => {
                let drawn = self.chosen_heading_drawn();
                let as_expected = match (drawn, expected) {
                    (Some(drawn), Some(expected)) => same_place(drawn, expected),
                    (None, None) => true,
                    _ => false,
                };
                if as_expected {
                    Ok(())
                } else {
                    Err(format!(
                        "expected the chosen heading's raised fill at {expected:?}, but the last frame drew it at {drawn:?}"
                    ))
                }
            }
            ToolbarStep::ExpectToolbarOpacity(expected) => {
                let drawn = self.drawn_toolbar_row().map_or(0, |row| row.opacity);
                if drawn == expected {
                    Ok(())
                } else {
                    Err(format!(
                        "expected the toolbar drawn at an opacity of {expected}, but the last frame drew it at {drawn}"
                    ))
                }
            }
            ToolbarStep::ExpectToolbarScaling(expected) => {
                let Some(drawn) = self.drawn_toolbar_row().map(|row| row.scaling) else {
                    return Err(format!(
                        "expected the toolbar drawn at {}, but the last frame drew no toolbar",
                        said_scaling(expected)
                    ));
                };
                if scalings_match(drawn, expected) {
                    Ok(())
                } else {
                    Err(format!(
                        "expected the toolbar drawn at {}, but the last frame drew it at {}",
                        said_scaling(expected),
                        said_scaling(drawn)
                    ))
                }
            }
            _ => Ok(()),
        }
    }

    fn check_paste_control(&self, step: &ToolbarStep) -> Result<(), String> {
        let named = self.host.last_paste_control()?;
        match *step {
            ToolbarStep::ExpectPasteControl(expected) => {
                let place = named.map(|control| control.place);
                if place == expected {
                    Ok(())
                } else {
                    Err(format!(
                        "expected the paste control at {expected:?}, but the last frame named {place:?}"
                    ))
                }
            }
            ToolbarStep::ExpectPasteControlColours { ink, fill } => {
                let colours = named.map(|control| (control.ink, control.fill));
                if colours == Some((ink, fill)) {
                    Ok(())
                } else {
                    Err(format!(
                        "expected the paste control's word in {ink:?} on {fill:?}, but the last frame named {colours:?}"
                    ))
                }
            }
            ToolbarStep::ExpectPasteControlOpacity {
                opacity,
                takes_presses,
            } => {
                let named = named.map(|control| (control.opacity, control.takes_presses));
                if named == Some((opacity, takes_presses)) {
                    Ok(())
                } else {
                    Err(format!(
                        "expected the paste control at an opacity of {opacity}, taking presses {takes_presses}, but the last frame named {named:?}"
                    ))
                }
            }
            ToolbarStep::ExpectPasteControlScaling(expected) => {
                let scaling = named.map(|control| control.scaling);
                if scaling.is_some_and(|scaling| scalings_match(scaling, expected)) {
                    Ok(())
                } else {
                    Err(format!(
                        "expected the paste control at {}, but the last frame named {}",
                        said_scaling(expected),
                        scaling.map_or_else(|| "none".to_owned(), said_scaling)
                    ))
                }
            }
            _ => Ok(()),
        }
    }

    pub(super) fn check_over_selection_like(&mut self, name: &str) -> Result<(), String> {
        if !self.host.has_drawn_frame() {
            return Err(format!(
                "expected what goes over the selection like {name}, but no frame has been drawn"
            ));
        }
        if self.host.skip_stored_image(name) {
            return Ok(());
        }
        let image = self
            .host
            .last_over_selection_image()
            .map_err(|why| format!("expected what goes over the selection like {name}, but {why}"))?
            .ok_or_else(|| {
                format!(
                    "expected what goes over the selection like {name}, but no frame has been drawn"
                )
            })?;
        self.compare_with_stored_image(name, image)
    }

    fn check_toolbar(&self, expected: Option<Rect>) -> Result<(), String> {
        let said = |rect: Option<Rect>| {
            rect.map_or_else(
                || "no toolbar".to_owned(),
                |rect| {
                    format!(
                        "the toolbar at {} {} {} by {}",
                        rect.origin.x, rect.origin.y, rect.size.width, rect.size.height
                    )
                },
            )
        };
        let Some(frame) = self.host.last_frame() else {
            return Err(format!(
                "expected {}, but no frame has been drawn",
                said(expected)
            ));
        };
        let Some(expected_rect) = expected else {
            return self.check_no_toolbar_placed();
        };
        let appearance = self.host.state().preferences.appearance;
        let (_, kit) = themes(appearance);
        let toolbars = toolbars_of(&laid_out_items(frame), kit.row_fill, kit.row_shadow);
        if toolbars.contains(&expected_rect) {
            return Ok(());
        }
        let app = self.host.app();
        let placed_unseen = app.drawn_toolbar_opacity() == 0;
        let drawn = if toolbars.is_empty() && placed_unseen {
            let recorded = app.drawn_toolbar().map(|(rect, _)| rect);
            if recorded == expected {
                return Ok(());
            }
            recorded
        } else {
            toolbars.first().copied()
        };
        Err(format!(
            "expected {}, but the last frame drew {}",
            said(expected),
            said(drawn)
        ))
    }

    fn check_no_toolbar_placed(&self) -> Result<(), String> {
        match self.host.app().drawn_toolbar() {
            None => Ok(()),
            Some((rect, _)) => Err(format!(
                "expected no toolbar, but the last frame drew the toolbar at {} {} {} by {}",
                rect.origin.x, rect.origin.y, rect.size.width, rect.size.height
            )),
        }
    }

    fn check_toolbar_controls(&self, expected: &[ExpectedControl]) -> Result<(), String> {
        let said = |controls: &[ExpectedControl]| {
            controls
                .iter()
                .map(|control| {
                    let state = if control.on {
                        " on"
                    } else if control.enabled {
                        ""
                    } else {
                        " disabled"
                    };
                    format!("{}{state}", control.action_name)
                })
                .collect::<Vec<_>>()
                .join(", ")
        };
        let Some((_, controls)) = self.host.app().drawn_toolbar() else {
            return Err(format!(
                "expected the toolbar controls {}, but the last frame drew no toolbar",
                said(expected)
            ));
        };
        let drawn: Vec<ExpectedControl> = controls
            .iter()
            .map(|control| ExpectedControl {
                action_name: control.action_name.to_owned(),
                on: control.on,
                enabled: control.enabled,
            })
            .collect();
        if drawn == expected {
            return Ok(());
        }
        Err(format!(
            "expected the toolbar controls {}, but the last frame drew {}",
            said(expected),
            said(&drawn)
        ))
    }
}

fn scalings_match(drawn: Scaling, expected: Scaling) -> bool {
    (drawn.factor - expected.factor).abs() <= SCALE_WRITTEN_TO_FOUR_PLACES
        && drawn.about == expected.about
}

fn said_scaling(scaling: Scaling) -> String {
    format!(
        "a scale of {:.4} about {} {}",
        scaling.factor, scaling.about.x, scaling.about.y
    )
}

const SCALE_WRITTEN_TO_FOUR_PLACES: f32 = 0.000_05;
