//! A GPUI app that draws note text on the iPhone and times each frame, beside Notebook's own measuring build.
//! It is a throwaway measurement: `docs/research/gpui-on-the-iphone.md` says what it measured.

mod device;
mod measuring_view;
mod note_blocks;
mod posting;
mod records;
mod text_field;

use gpui::{AppContext, Bounds, WindowBounds, WindowOptions, point, px, size};
use std::borrow::Cow;

fn main() {
    let since_process_start_ms = device::milliseconds_since_process_start();
    let media_time_at_start_s = device::media_time_s();
    gpui::frame_timing::set_recording(true);
    gpui_platform::application().run(move |cx| {
        cx.text_system()
            .add_fonts(vec![
                Cow::Borrowed(include_bytes!("../../../assets/fonts/Inter-Latin.ttf").as_slice()),
                Cow::Borrowed(include_bytes!("../../../assets/fonts/Inter-LatinExt.ttf").as_slice()),
            ])
            .expect("the fonts load");
        let origin = std::env::var("MEASURING_GPUI_WINDOW_ORIGIN").ok().and_then(|origin| {
            let (x, y) = origin.split_once(',')?;
            Some(point(px(x.parse().ok()?), px(y.parse().ok()?)))
        });
        let options = if cfg!(target_os = "ios") {
            WindowOptions::default()
        } else {
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                    origin.unwrap_or_default(),
                    size(px(375.0), px(812.0)),
                ))),
                ..WindowOptions::default()
            }
        };
        cx.open_window(options, |_, cx| {
            cx.new(|cx| measuring_view::MeasuringView::new(media_time_at_start_s, since_process_start_ms, cx))
        })
        .expect("the window opens");
        cx.activate(true);
    });
}
