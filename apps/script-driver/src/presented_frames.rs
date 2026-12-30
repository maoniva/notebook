use std::collections::VecDeque;
use std::path::{Path, PathBuf};

use host_driving::driven::PresentedImage as Image;
use notebook_test_support::{LaidArea, LaidSlots};

/// How many frames of a script are saved as they are presented. A script that presents more, such as a scroll from
/// one end of the large library to the other, keeps only its last frames.
pub const FRAMES_SAVED_AS_PRESENTED: usize = 100;
/// How many of the last frames are kept past [`FRAMES_SAVED_AS_PRESENTED`], and saved when the script ends, passed or
/// failed: enough for an expectation that compares a frame with the ones before it.
pub const LAST_FRAMES_KEPT: usize = 10;

/// The frames a driven host presented, saved as `frame-<n>.png` in a folder: the first
/// [`FRAMES_SAVED_AS_PRESENTED`] at once, and of the rest only the last [`LAST_FRAMES_KEPT`], when the script ends.
pub struct PresentedFrames {
    folder: PathBuf,
    presented: usize,
    last_frames: VecDeque<(usize, Image)>,
}

impl PresentedFrames {
    /// No frames yet, to be saved in `folder`.
    pub fn new(folder: &Path) -> Self {
        Self {
            folder: folder.to_path_buf(),
            presented: 0,
            last_frames: VecDeque::new(),
        }
    }

    /// How many frames were presented.
    pub const fn presented(&self) -> usize {
        self.presented
    }

    /// Takes the next frame presented, saving it or keeping it, and says which for the report.
    pub fn take(&mut self, image: Image) -> Result<String, String> {
        self.presented += 1;
        let number = self.presented;
        if number <= FRAMES_SAVED_AS_PRESENTED {
            let name = self.save(number, image)?;
            return Ok(format!(
                "  frame {number} presented by the host, saved as {name}"
            ));
        }
        if self.last_frames.len() == LAST_FRAMES_KEPT {
            self.last_frames.pop_front();
        }
        self.last_frames.push_back((number, image));
        Ok(format!(
            "  frame {number} presented by the host, saved at the end only if it is among the last \
             {LAST_FRAMES_KEPT}"
        ))
    }

    /// Saves the last frames kept, and says which for the report.
    pub fn save_last_frames(&mut self) -> Result<Vec<String>, String> {
        let mut lines = Vec::new();
        while let Some((number, image)) = self.last_frames.pop_front() {
            let name = self.save(number, image)?;
            lines.push(format!(
                "frame {number} saved as {name}, one of the last presented"
            ));
        }
        Ok(lines)
    }

    fn save(&self, number: usize, image: Image) -> Result<String, String> {
        let name = format!("frame-{number:04}.png");
        let path = self.folder.join(&name);
        std::fs::write(&path, image.into_png())
            .map_err(|error| format!("{} cannot be written: {error}", path.display()))?;
        Ok(name)
    }
}

pub fn slots_laid_in(frame: &host_contract::Frame) -> LaidSlots {
    let in_sheet = (frame.sheet.as_ref()).map_or_else(Vec::new, |sheet| sheet.display_list.slots());
    LaidSlots {
        in_app_area: LaidArea::on_the_main_surface_alone(frame.display_list.slots()),
        in_sheet: LaidArea::on_the_main_surface_alone(in_sheet),
    }
}
