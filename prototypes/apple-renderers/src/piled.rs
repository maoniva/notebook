//! Each renderer at the graphics card's full speed: many frames are queued at once, so that the system's choice of a
//! clock for a light load does not hide what a frame costs.
use std::time::Instant;

use drawing::FrameRenderer;
use drawing_skia::{MetalTexture, RendererPreparation};
use objc2::Message;

use crate::command_times::{card_ms, note_commits};
use crate::scenes::Scene;
use crate::small_renderer::SmallRenderer;

/// The graphics card's time for one frame when many are queued at once, so that it runs at its full speed for every
/// renderer alike, and what each kind of shape adds to the small renderer's.
pub fn piled(scenes: &[Scene]) {
    const PILE: usize = 12;
    let mut skia = RendererPreparation::start().finish().expect("Skia draws");
    let mut small = SmallRenderer::on(skia.device().retain(), skia.command_queue().retain());
    note_commits(&small.queue);
    for scene in scenes {
        let texture = small.target(scene.size);
        let mut target = MetalTexture::new(texture.clone());
        let frame = &scene.frames[scene.frames.len() / 2];
        let mut mains = Vec::new();
        let mut middle = |draw: &mut dyn FnMut()| {
            let mut times: Vec<f64> = (0..40)
                .map(|_| {
                    let started = Instant::now();
                    (0..PILE).for_each(|_| draw());
                    mains.push(started.elapsed().as_secs_f64() * 1e3 / PILE as f64);
                    card_ms().0 / PILE as f64
                })
                .skip(10)
                .collect();
            times.sort_by(f64::total_cmp);
            let mut recorded = mains.split_off(mains.len() - 30);
            recorded.sort_by(f64::total_cmp);
            (times[times.len() / 2], recorded[recorded.len() / 2])
        };
        let (whole, main) = middle(&mut || {
            skia.draw_frame(frame, scene.scale, &mut target)
                .expect("drawn")
        });
        print!("{:26} Skia {whole:.3} main {main:.3}", scene.name);
        for (name, left_out) in [
            ("small", vec![]),
            ("no solid", vec![5]),
            ("no glyphs", vec![6]),
            ("no other masks", vec![3]),
            ("no fades", vec![1, 7]),
            ("no edges", vec![0]),
            ("no rounded", vec![2]),
            ("nothing", vec![0, 1, 2, 3, 4, 5, 6, 7]),
        ] {
            small.left_out = left_out;
            let (time, main) = middle(&mut || small.draw(frame, scene.scale, &texture, 1, false));
            print!(" | {name} {time:.3} main {main:.3}");
        }
        small.left_out.clear();
        println!();
    }
}
