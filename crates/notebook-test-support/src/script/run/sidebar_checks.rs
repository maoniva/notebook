use geometry::Size;
use host_contract::HostRequest;
use notebook_editor::{ChromeRegion, Sidebar};

use super::ScriptRun;
use crate::script::sidebar_steps::{CHROME_REGION_NAMES, SidebarStep, hundredths, rect_words};

impl ScriptRun {
    pub(super) fn take_sidebar_step(&mut self, step: &SidebarStep) -> Result<(), String> {
        match step {
            SidebarStep::WindowGrowth(growth) => {
                let outcome = self.host.set_window_growth(*growth)?;
                self.last_outcome = Some(outcome);
                Ok(())
            }
            SidebarStep::FullScreen(entered) => {
                let outcome = self.host.set_full_screen(*entered)?;
                self.last_outcome = Some(outcome);
                Ok(())
            }
            SidebarStep::WidestAppArea(widest) => self.host.set_widest_area(*widest),
            SidebarStep::ExpectSidebar {
                sidebar,
                shown,
                progress,
            } => self.check_sidebar(*sidebar, *shown, *progress),
            SidebarStep::ExpectTextColumn(expected) => {
                let column = self
                    .host
                    .app()
                    .text_column_rect()
                    .ok_or("expected a text column, but the app has not started")?;
                if rect_words(column) == rect_words(*expected) {
                    return Ok(());
                }
                Err(format!(
                    "expected the text column at {}, but it lies at {}",
                    rect_words(*expected),
                    rect_words(column)
                ))
            }
            SidebarStep::ExpectStripOffset(expected) => {
                let offset = self
                    .host
                    .app()
                    .strip_offset()
                    .ok_or("expected the strip, but the sidebars lie beside the notebook view on this host")?;
                if hundredths(offset) == hundredths(*expected) {
                    return Ok(());
                }
                Err(format!(
                    "expected the strip at {}, but it lies at {}",
                    hundredths(*expected),
                    hundredths(offset)
                ))
            }
            SidebarStep::ExpectLeastWindowSize(expected) => self.check_least_window_size(*expected),
            SidebarStep::ExpectChromeOpacities(expected) => self.check_chrome_opacities(expected),
            SidebarStep::ExpectWindowChromeOpacities(expected) => {
                self.check_window_chrome_opacities(expected)
            }
            SidebarStep::ExpectWindowGrowths(expected) => self.check_window_growths(expected),
        }
    }

    fn check_window_chrome_opacities(&mut self, expected: &[f32]) -> Result<(), String> {
        let asked = std::mem::take(&mut self.window_chrome_opacities);
        if opacities_asked_words(&asked) == opacities_asked_words(expected) {
            return Ok(());
        }
        Err(format!(
            "expected the window chrome opacities {}, but the app asked for {}",
            opacities_asked_words(expected),
            opacities_asked_words(&asked)
        ))
    }

    fn check_window_growths(&mut self, expected: &[(f32, f32)]) -> Result<(), String> {
        let asked = std::mem::take(&mut self.window_growths);
        if growths_words(&asked) == growths_words(expected) {
            return Ok(());
        }
        Err(format!(
            "expected the window growths {}, but the app asked for {}",
            growths_words(expected),
            growths_words(&asked)
        ))
    }

    fn check_sidebar(
        &self,
        sidebar: Sidebar,
        shown: geometry::Rect,
        progress: f32,
    ) -> Result<(), String> {
        let name = match sidebar {
            Sidebar::Notes => "notes sidebar",
            Sidebar::Info => "info sidebar",
        };
        let app = self.host.app();
        let place = match sidebar {
            Sidebar::Notes => app.notes_sidebar_place(),
            Sidebar::Info => app.info_sidebar_place(),
        }
        .ok_or_else(|| format!("expected the {name}, but the app has none on this host"))?;
        let said =
            |rect, progress| format!("{} progress {}", rect_words(rect), hundredths(progress));
        if said(place.shown, place.progress) == said(shown, progress) {
            return Ok(());
        }
        Err(format!(
            "expected the {name} shown at {}, but it is shown at {}",
            said(shown, progress),
            said(place.shown, place.progress)
        ))
    }

    fn check_chrome_opacities(&self, expected: &[(ChromeRegion, f32)]) -> Result<(), String> {
        let app = self.host.app();
        let mut drawn = Vec::new();
        for (region, _) in expected {
            let opacity = app
                .chrome_opacity(*region)
                .ok_or("expected the chrome's opacity, but the app has no sidebars on this host")?;
            drawn.push((*region, opacity));
        }
        if opacities_words(&drawn) == opacities_words(expected) {
            return Ok(());
        }
        Err(format!(
            "expected the opacity of {}, but it is drawn at {}",
            opacities_words(expected),
            opacities_words(&drawn)
        ))
    }

    fn check_least_window_size(&self, expected: Size) -> Result<(), String> {
        let asked = self
            .requests
            .iter()
            .rev()
            .find_map(|request| match request {
                HostRequest::SetMinimumWindowSize(size) => Some(*size),
                _ => None,
            });
        if asked == Some(expected) {
            return Ok(());
        }
        let said = |size: Option<Size>| {
            size.map_or_else(
                || "none".to_owned(),
                |size| format!("{} by {}", size.width, size.height),
            )
        };
        Err(format!(
            "expected the least window size {}, but the app last asked for {}",
            said(Some(expected)),
            said(asked)
        ))
    }
}

fn growths_words(growths: &[(f32, f32)]) -> String {
    if growths.is_empty() {
        return "none".to_owned();
    }
    growths
        .iter()
        .map(|(left, right)| format!("{} left {} right", hundredths(*left), hundredths(*right)))
        .collect::<Vec<_>>()
        .join(", ")
}

fn opacities_asked_words(opacities: &[f32]) -> String {
    if opacities.is_empty() {
        return "none".to_owned();
    }
    opacities
        .iter()
        .map(|opacity| hundredths(*opacity))
        .collect::<Vec<_>>()
        .join(", ")
}

fn opacities_words(opacities: &[(ChromeRegion, f32)]) -> String {
    opacities
        .iter()
        .map(|(region, opacity)| {
            let name = CHROME_REGION_NAMES
                .iter()
                .find(|(_, named)| named == region)
                .map_or("a region", |(name, _)| name);
            format!("{name} {}", hundredths(*opacity))
        })
        .collect::<Vec<_>>()
        .join(", ")
}
