use geometry::{Size, pixels_from_whole};
use host_contract::{ScreenPosition, WindowPlace};
use notebook_store::{RequestNumber, StorageAnswer, StorageRequest};
use notebook_store_sqlite::start_storage_thread;

use super::ScriptRun;
use crate::script::steps::Step;
use crate::script::window_steps::window_place_words;

impl ScriptRun {
    pub(super) fn check_window(&self, step: &Step) -> Result<(), String> {
        match step {
            Step::ExpectWindowOpens(expected) => self.check_window_opens(*expected),
            Step::ExpectSavedWindowPlace(expected) => self.check_saved_window_place(*expected),
            _ => unreachable!("only the window's expectations are checked here"),
        }
    }

    fn check_window_opens(&self, expected: Option<WindowPlace>) -> Result<(), String> {
        let answered = self.host.window_place_at_open();
        if answered == expected {
            return Ok(());
        }
        let said = |place: Option<WindowPlace>| {
            place.map_or_else(
                || "where the host chooses".to_owned(),
                |place| format!("at {}", window_place_words(Some(place))),
            )
        };
        Err(format!(
            "expected the window to open {}, but the app answered {}",
            said(expected),
            said(answered)
        ))
    }

    fn check_saved_window_place(&self, expected: Option<WindowPlace>) -> Result<(), String> {
        let saved = self.read_saved_window_place()?;
        if saved == expected {
            return Ok(());
        }
        Err(format!(
            "expected the saved window place {}, but the library file holds {}",
            window_place_words(expected),
            window_place_words(saved)
        ))
    }

    fn read_saved_window_place(&self) -> Result<Option<WindowPlace>, String> {
        let storage = start_storage_thread()
            .map_err(|error| format!("the storage thread cannot start: {error}"))?;
        let requests = [
            StorageRequest::Open(self.library_path.clone()),
            StorageRequest::ReadWindowPlace,
            StorageRequest::Close,
        ];
        let mut place = None;
        for (number, request) in (1..).zip(requests) {
            storage
                .send(RequestNumber(number), request)
                .map_err(|_ended| "the storage thread ended".to_owned())?;
            let reply = storage.wait_for_reply().ok_or("the storage thread ended")?;
            match reply.answer {
                Ok(StorageAnswer::WindowPlace(saved)) => place = saved,
                Ok(_) => {}
                Err(error) => return Err(format!("the library file cannot be read: {error}")),
            }
        }
        Ok(place.map(|saved| WindowPlace {
            size: Size::new(
                pixels_from_whole(i32::try_from(saved.width).unwrap_or(i32::MAX)),
                pixels_from_whole(i32::try_from(saved.height).unwrap_or(i32::MAX)),
            ),
            position: saved.position.map(|(x, y)| ScreenPosition { x, y }),
            maximised: saved.maximised,
        }))
    }
}
