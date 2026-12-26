//! A prototype for `docs/research/apple-renderers.md`, never part of the app.
mod counts;
mod scenes;

#[cfg(any(target_os = "macos", target_os = "ios"))]
mod command_times;
#[cfg(any(target_os = "macos", target_os = "ios"))]
mod measuring;
#[cfg(feature = "mixed")]
mod mixed;
#[cfg(any(feature = "mixed", feature = "graphite-window"))]
mod piled;
#[cfg(any(target_os = "macos", target_os = "ios"))]
mod shapes;
#[cfg(any(target_os = "macos", target_os = "ios"))]
mod small_renderer;
#[cfg(any(target_os = "macos", target_os = "ios"))]
mod tiles;
#[cfg(any(target_os = "macos", target_os = "ios"))]
#[path = "../../../crates/drawing-skia/src/typefaces.rs"]
mod typefaces;

fn main() {
    let mut arguments = std::env::args().skip(1);
    let (Some(what), Some(library)) = (arguments.next(), arguments.next()) else {
        eprintln!(
            "usage: apple-renderers-prototype count|time|paced|busy|passes|passes-paced|first|first-use|pictures|mixed|piled|dear <a copy of a generated library>"
        );
        std::process::exit(2);
    };
    let library = std::path::PathBuf::from(library);
    if !notebook_store::app_data_folders_holding(&library).is_empty() {
        eprintln!("refused: that is a protected data folder");
        std::process::exit(2);
    }
    let scenes = scenes::scenes(&library).unwrap_or_else(|error| {
        eprintln!("{error}");
        std::process::exit(1);
    });
    match what.as_str() {
        "count" => counts::write(&scenes),
        #[cfg(any(target_os = "macos", target_os = "ios"))]
        "time" => measuring::time(&scenes, measuring::Pace::Following),
        #[cfg(any(target_os = "macos", target_os = "ios"))]
        "paced" => measuring::time(&scenes, measuring::Pace::EachRefresh),
        #[cfg(any(target_os = "macos", target_os = "ios"))]
        "busy" => measuring::time(&scenes, measuring::Pace::AfterWork),
        #[cfg(any(target_os = "macos", target_os = "ios"))]
        "passes" => measuring::passes(&scenes, measuring::Pace::AfterWork),
        #[cfg(any(target_os = "macos", target_os = "ios"))]
        "passes-paced" => measuring::passes(&scenes, measuring::Pace::EachRefresh),
        #[cfg(any(target_os = "macos", target_os = "ios"))]
        "first" => measuring::first(&scenes),
        #[cfg(any(target_os = "macos", target_os = "ios"))]
        "first-use" => measuring::first_use(&scenes),
        #[cfg(any(target_os = "macos", target_os = "ios"))]
        "pictures" => measuring::pictures(&scenes, &library.with_extension("pictures")),
        #[cfg(feature = "mixed")]
        "mixed" => mixed::mixed(&scenes),
        #[cfg(feature = "mixed")]
        "dear" => mixed::dear(&scenes),
        #[cfg(any(feature = "mixed", feature = "graphite-window"))]
        "piled" => piled::piled(&scenes),
        _ => eprintln!("nothing is called {what} here"),
    }
}
