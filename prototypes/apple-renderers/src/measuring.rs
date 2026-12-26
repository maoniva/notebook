//! Times each scene's frames, drawn off the screen one after another: the main thread, and the graphics card's own
//! time, as Metal gives it.
use std::path::Path;
use std::time::{Duration, Instant};

#[cfg(any(feature = "ganesh", feature = "graphite"))]
use drawing_skia::OffScreenDrawing;

use crate::command_times::{card_ms, note_commits};
use crate::scenes::Scene;
use crate::small_renderer::SmallRenderer;

const TIMES_OVER: usize = 3;

pub struct Times {
    main: Vec<f64>,
    card: Vec<f64>,
}

impl Times {
    pub fn write(mut self, scene: &str, engine: &str, more: &str) {
        let middle_and_95th = |times: &mut Vec<f64>| {
            times.sort_by(f64::total_cmp);
            (times[times.len() / 2], times[times.len() * 95 / 100])
        };
        let (main, main_95) = middle_and_95th(&mut self.main);
        let (card, card_95) = middle_and_95th(&mut self.card);
        println!(
            "{scene:26} {engine:9} main_ms={main:.3} ({main_95:.3}) card_ms={card:.3} ({card_95:.3}) {more}"
        );
    }
}

/// How the frames follow one another, which decides how fast the system runs the graphics card.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pace {
    /// Each as soon as the one before is drawn.
    Following,
    /// One each refresh of 60 a second, as in a window that scrolls.
    EachRefresh,
    /// Each after work that keeps the graphics card busy, so that it runs at its full speed.
    AfterWork,
}

struct BusyWork {
    renderer: SmallRenderer,
    target: objc2::rc::Retained<objc2::runtime::ProtocolObject<dyn objc2_metal::MTLTexture>>,
}

impl BusyWork {
    fn new() -> Self {
        let renderer = SmallRenderer::new();
        let target = renderer.target(drawing::FrameSize {
            width: 2400,
            height: 1800,
        });
        Self { renderer, target }
    }

    fn keep_busy(&mut self, scene: &Scene) {
        self.renderer
            .draw(&scene.frames[0], scene.scale, &self.target, 40, false);
        let _ = card_ms();
    }
}

/// Draws every frame of `scene` with `draw`, `TIMES_OVER` times after a time that is not counted.
pub fn times(scene: &Scene, pace: Pace, mut draw: impl FnMut(usize)) -> Times {
    let mut busy_work = (pace == Pace::AfterWork).then(BusyWork::new);
    let mut times = Times {
        main: Vec::new(),
        card: Vec::new(),
    };
    let frames = scene.frames.len();
    let least = if frames == 1 {
        100
    } else {
        frames * TIMES_OVER
    };
    for number in 0..frames + least {
        let started = Instant::now();
        draw(number % frames);
        let main = started.elapsed();
        let (card, _) = card_ms();
        if number >= frames {
            times.main.push(main.as_secs_f64() * 1e3);
            times.card.push(card);
        }
        if pace == Pace::EachRefresh {
            std::thread::sleep(Duration::from_micros(16_667).saturating_sub(started.elapsed()));
        }
        if let Some(busy_work) = &mut busy_work {
            busy_work.keep_busy(scene);
        }
    }
    times
}

pub fn time(scenes: &[Scene], pace: Pace) {
    let mut small = SmallRenderer::new();
    note_commits(&small.queue);
    for scene in scenes {
        #[cfg(any(feature = "ganesh", feature = "graphite"))]
        {
            let mut skia = OffScreenDrawing::new().expect("Skia draws");
            let mut mains = Vec::new();
            let mut skia_times = times(scene, pace, |frame| {
                let drawn = skia
                    .draw(&scene.frames[frame], scene.scale, scene.size)
                    .expect("drawn");
                mains.push(drawn.main_thread.as_secs_f64() * 1e3);
            });
            skia_times.main = mains.split_off(scene.frames.len());
            skia_times.write(scene.name, OffScreenDrawing::ENGINE, "");
        }
        let target = small.target(scene.size);
        let small_times = times(scene, pace, |frame| {
            small.draw(&scene.frames[frame], scene.scale, &target, 1, false);
        });
        let more = format!(
            "shapes={} draws={} {:?}",
            small.shape_count(),
            small.draw_calls,
            small.inexact()
        );
        small_times.write(scene.name, "small", &more);
        let mut app: Vec<f64> = scene
            .app_times
            .iter()
            .map(|time| time.as_secs_f64() * 1e3)
            .collect();
        app.sort_by(f64::total_cmp);
        if let Some(middle) = app.get(app.len() / 2) {
            println!("{:26} app part  main_ms={middle:.3}", scene.name);
        }
    }
}

/// What each more render pass costs: the same frame cut into passes that store and load the whole target between.
pub fn passes(scenes: &[Scene], pace: Pace) {
    let mut small = SmallRenderer::new();
    note_commits(&small.queue);
    for scene in scenes
        .iter()
        .filter(|scene| ["mac-notes", "iphone-notes"].contains(&scene.name))
    {
        let target = small.target(scene.size);
        for passes in [1, 2, 3, 5, 9, 17] {
            let passes_times = times(scene, pace, |frame| {
                small.draw(&scene.frames[frame], scene.scale, &target, passes, false);
            });
            passes_times.write(scene.name, "small", &format!("passes={passes}"));
        }
    }
}

/// How long the small renderer and one of Skia's engines take from nothing to their first frame drawn.
pub fn first(scenes: &[Scene]) {
    let scene = &scenes[0];
    let started = Instant::now();
    let mut small = SmallRenderer::new();
    let made = started.elapsed();
    let target = small.target(scene.size);
    for frame in ["first", "second"] {
        let started = Instant::now();
        small.draw(&scene.frames[0], scene.scale, &target, 1, false);
        let main = started.elapsed();
        let _ = small.pixels(&target);
        println!(
            "small: made in {made:?}, {frame} frame main {main:?}, with the card {:?}",
            started.elapsed()
        );
    }
    #[cfg(any(feature = "ganesh", feature = "graphite"))]
    {
        let started = Instant::now();
        let mut skia = OffScreenDrawing::new().expect("Skia draws");
        let made = started.elapsed();
        for frame in ["first", "second"] {
            let drawn = skia
                .draw(&scene.frames[0], scene.scale, scene.size)
                .expect("drawn");
            println!(
                "{}: made in {made:?}, {frame} frame {drawn:?}",
                OffScreenDrawing::ENGINE
            );
        }
    }
}

/// Every frame of every scene once, drawn by one renderer from its launch on: the slowest, which are those that meet
/// a kind of drawing for the first time.
pub fn first_use(scenes: &[Scene]) {
    let slowest = |engine: &str, made: Duration, mut frames: Vec<f64>| {
        frames.sort_by(|one, other| other.total_cmp(one));
        let over = frames.iter().filter(|ms| **ms > 8.0).count();
        println!(
            "{engine}: made in {:.1} ms, slowest {:.1?}, over 8 ms {over}",
            made.as_secs_f64() * 1e3,
            &frames[..6]
        );
    };
    #[cfg(any(feature = "ganesh", feature = "graphite"))]
    {
        let started = Instant::now();
        let mut skia = OffScreenDrawing::new().expect("Skia draws");
        let made = started.elapsed();
        let mut frames = Vec::new();
        for scene in scenes {
            for frame in &scene.frames {
                let drawn = skia.draw(frame, scene.scale, scene.size).expect("drawn");
                frames.push(drawn.main_thread.as_secs_f64() * 1e3);
            }
        }
        slowest(OffScreenDrawing::ENGINE, made, frames);
    }
    let started = Instant::now();
    let mut small = SmallRenderer::new();
    let made = started.elapsed();
    let mut frames = Vec::new();
    for scene in scenes {
        let target = small.target(scene.size);
        for frame in &scene.frames {
            let started = Instant::now();
            small.draw(frame, scene.scale, &target, 1, false);
            frames.push(started.elapsed().as_secs_f64() * 1e3);
            let _ = small.pixels(&target);
        }
    }
    slowest("small", made, frames);
}

/// Writes one frame of each scene from each renderer as a picture, and how far they are apart.
pub fn pictures(scenes: &[Scene], folder: &Path) {
    std::fs::create_dir_all(folder).expect("the folder");
    let mut small = SmallRenderer::new();
    for scene in scenes {
        let frame = &scene.frames[scene.frames.len() / 2];
        let (width, height) = (u32::from(scene.size.width), u32::from(scene.size.height));
        let target = small.target(scene.size);
        small.draw(frame, scene.scale, &target, 1, false);
        let from_small = small.pixels(&target);
        write_png(
            &folder.join(format!("{}-small.png", scene.name)),
            width,
            height,
            &from_small,
        );
        #[cfg(any(feature = "ganesh", feature = "graphite"))]
        {
            let mut skia = OffScreenDrawing::new().expect("Skia draws");
            skia.draw(frame, scene.scale, scene.size).expect("drawn");
            let image = skia.read_back().expect("read back");
            let from_skia = image.premultiplied_rgba();
            write_png(
                &folder.join(format!("{}-{}.png", scene.name, OffScreenDrawing::ENGINE)),
                width,
                height,
                from_skia,
            );
            println!(
                "{:26} against {}: {} {:?}",
                scene.name,
                OffScreenDrawing::ENGINE,
                difference(&from_small, from_skia),
                small.inexact()
            );
        }
    }
}

/// How far two pictures of the same size are apart, in levels of 255.
#[cfg(any(feature = "ganesh", feature = "graphite"))]
pub fn difference(one: &[u8], other: &[u8]) -> String {
    let (mut most, mut over_2, mut over_16) = (0, 0_usize, 0_usize);
    for (one, other) in one.chunks_exact(4).zip(other.chunks_exact(4)) {
        let apart = one
            .iter()
            .zip(other)
            .map(|(one, other)| one.abs_diff(*other))
            .max()
            .unwrap_or(0);
        most = most.max(apart);
        over_2 += usize::from(apart > 2);
        over_16 += usize::from(apart > 16);
    }
    let share = |count: usize| count as f64 * 400.0 / one.len() as f64;
    format!(
        "most apart {most}, over 2 {:.3} %, over 16 {:.3} %",
        share(over_2),
        share(over_16)
    )
}

fn write_png(file: &Path, width: u32, height: u32, pixels: &[u8]) {
    let mut encoder = png::Encoder::new(
        std::io::BufWriter::new(std::fs::File::create(file).expect("the picture")),
        width,
        height,
    );
    encoder.set_color(png::ColorType::Rgba);
    encoder
        .write_header()
        .expect("the header")
        .write_image_data(pixels)
        .expect("the pixels");
}
