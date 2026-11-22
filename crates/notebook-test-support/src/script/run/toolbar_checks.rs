use geometry::{Rect, Scaling};

use super::ScriptRun;
use crate::script::toolbar_steps::{ExpectedControl, ExpectedSelectionCover, ToolbarStep};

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
            ToolbarStep::PlatformAsksForEditMenu { after_tap_in_place } => {
                self.host.ask_for_edit_menu(after_tap_in_place)?
            }
            ToolbarStep::PlatformDragsSelection { started } => {
                self.host.drag_selection_by_platform(started)?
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
            ToolbarStep::ExpectSelectionCover(expected) => {
                return self.check_selection_cover(expected);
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

    fn check_toolbar_animation(&self, step: &ToolbarStep) -> Result<(), String> {
        let app = self.host.app();
        match *step {
            ToolbarStep::ExpectChosenHeading(expected) => {
                let drawn = app.drawn_chosen_heading();
                if drawn == expected {
                    Ok(())
                } else {
                    Err(format!(
                        "expected the chosen heading's raised fill at {expected:?}, but the last frame drew it at {drawn:?}"
                    ))
                }
            }
            ToolbarStep::ExpectToolbarOpacity(expected) => {
                let drawn = app.drawn_toolbar_opacity();
                if drawn == expected {
                    Ok(())
                } else {
                    Err(format!(
                        "expected the toolbar drawn at an opacity of {expected}, but the last frame drew it at {drawn}"
                    ))
                }
            }
            ToolbarStep::ExpectToolbarScaling(expected) => {
                let drawn = app.drawn_toolbar_scaling();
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

    fn check_selection_cover(
        &self,
        expected: Option<ExpectedSelectionCover>,
    ) -> Result<(), String> {
        let named = self.host.last_selection_cover()?;
        let said = |cover: Option<ExpectedSelectionCover>| {
            cover.map_or_else(
                || "no selection cover".to_owned(),
                |cover| {
                    let rect = cover.rect;
                    format!(
                        "a selection cover at {} {} {} by {}, at an opacity of {}, at {}",
                        rect.origin.x,
                        rect.origin.y,
                        rect.size.width,
                        rect.size.height,
                        cover.opacity,
                        said_scaling(cover.scaling)
                    )
                },
            )
        };
        let named = named.map(|cover| ExpectedSelectionCover {
            rect: cover.rect,
            opacity: cover.opacity,
            scaling: cover.scaling,
        });
        let matches = match (named, expected) {
            (None, None) => true,
            (Some(named), Some(expected)) => {
                named.rect == expected.rect
                    && named.opacity == expected.opacity
                    && scalings_match(named.scaling, expected.scaling)
            }
            _ => false,
        };
        if matches {
            Ok(())
        } else {
            Err(format!(
                "expected {}, but the last frame named {}",
                said(expected),
                said(named)
            ))
        }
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
        if !self.host.has_drawn_frame() {
            return Err(format!(
                "expected {}, but no frame has been drawn",
                said(expected)
            ));
        }
        let drawn = self.host.app().drawn_toolbar().map(|(rect, _)| rect);
        if drawn == expected {
            return Ok(());
        }
        Err(format!(
            "expected {}, but the last frame drew {}",
            said(expected),
            said(drawn)
        ))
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
