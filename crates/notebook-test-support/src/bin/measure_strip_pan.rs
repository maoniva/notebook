//! Pans the strip of the app on a library file, drawn on the graphics card off the screen at an iPhone's size:
//! `measure-strip-pan <library-file>`.
//!
//! It writes a frame log to standard output: for each frame the app's part and the drawing, the main thread and the
//! graphics card together. The frames measured lie between the lines `scenario started` and `scenario stopped`.

use std::path::Path;
use std::process::ExitCode;
use std::time::Instant;

use drawing_skia::{CardChoice, OffScreenDrawing};
use host_shared::FrameLog;
use notebook_app::program_words_or_usage;
use notebook_test_support::draw_strip_pans;

const USAGE: &str = "usage: measure-strip-pan <library-file>";
const PASSES: u16 = 4;

fn main() -> ExitCode {
    let arguments = match program_words_or_usage(std::env::args().skip(1), &[], USAGE) {
        Ok(arguments) => arguments,
        Err(code) => return code,
    };
    let [library_file] = arguments.as_slice() else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    match draw_on_the_graphics_card(Path::new(library_file)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("measure-strip-pan: {message}");
            ExitCode::FAILURE
        }
    }
}

fn draw_on_the_graphics_card(library_file: &Path) -> Result<(), String> {
    let mut drawing = OffScreenDrawing::new(CardChoice::GraphicsCard)?;
    let mut frame_log = FrameLog::writing_to(Instant::now(), Box::new(std::io::stdout()));
    frame_log.happening(
        "graphics card",
        &format!("device={:?}", drawing.device_name()),
    );
    draw_strip_pans(
        library_file,
        PASSES,
        &mut |display_list, scale, size| drawing.draw(display_list, scale, size).map(|_| ()),
        &mut frame_log,
    )
}
