//! The same frame drawn by Skia and the small renderer in turns onto one texture, on one device and queue: what each
//! switch between the two costs, and whether the picture stays the same.
use drawing::{DisplayItem, DisplayList, FrameRenderer, Group};
use drawing_skia::{MetalTexture, RendererPreparation};
use objc2::Message;

use crate::command_times::{card_ms, note_commits};
use crate::measuring::{Pace, difference, times};
use crate::scenes::Scene;
use crate::small_renderer::SmallRenderer;

fn count(items: &[DisplayItem]) -> usize {
    items
        .iter()
        .map(|item| match item {
            DisplayItem::Clip { items, .. } => count(items.items()),
            DisplayItem::Group(group) if group.opacity == u8::MAX => count(group.items.items()),
            _ => 1,
        })
        .sum()
}

/// The items numbered from `first` up to `last`, inside the clips and groups they were in.
fn between(items: &[DisplayItem], number: &mut usize, first: usize, last: usize) -> DisplayList {
    let mut part = DisplayList::new();
    for item in items {
        match item {
            DisplayItem::Clip {
                rect,
                corner_radius,
                items,
            } => {
                let items = between(items.items(), number, first, last);
                if !items.items().is_empty() {
                    part.push(DisplayItem::Clip {
                        rect: *rect,
                        corner_radius: *corner_radius,
                        items,
                    });
                }
            }
            DisplayItem::Group(group) if group.opacity == u8::MAX => {
                let items = between(group.items.items(), number, first, last);
                if !items.items().is_empty() {
                    part.push(DisplayItem::Group(Group {
                        items,
                        ..group.clone()
                    }));
                }
            }
            item => {
                if (first..last).contains(number) {
                    part.push(item.clone());
                }
                *number += 1;
            }
        }
    }
    part
}

fn cut(list: &DisplayList, parts: usize) -> Vec<DisplayList> {
    let all = count(list.items());
    (0..parts)
        .map(|part| {
            between(
                list.items(),
                &mut 0,
                all * part / parts,
                all * (part + 1) / parts,
            )
        })
        .collect()
}

fn innermost(list: &DisplayList) -> &DisplayItem {
    match &list.items()[0] {
        DisplayItem::Clip { items, .. } => innermost(items),
        DisplayItem::Group(group) if group.opacity == u8::MAX => innermost(&group.items),
        item => item,
    }
}

/// The items without which Skia's frame takes the graphics card much less time, found by leaving out one at a time.
pub fn dear(scenes: &[Scene]) {
    const PILE: usize = 12;
    let mut skia = RendererPreparation::start().finish().expect("Skia draws");
    let small = SmallRenderer::on(skia.device().retain(), skia.command_queue().retain());
    note_commits(&small.queue);
    for scene in scenes {
        let mut target = MetalTexture::new(small.target(scene.size));
        let frame = &scene.frames[scene.frames.len() / 2];
        let mut time = |list: &DisplayList| {
            let mut times: Vec<f64> = (0..9)
                .map(|_| {
                    (0..PILE).for_each(|_| {
                        skia.draw_frame(list, scene.scale, &mut target)
                            .expect("drawn");
                    });
                    card_ms().0 / PILE as f64
                })
                .collect();
            times.sort_by(f64::total_cmp);
            times[times.len() / 2]
        };
        let whole = time(frame);
        let all = count(frame.items());
        println!("{:26} whole {whole:.3} of {all} items", scene.name);
        for left_out in 0..all {
            let mut without = between(frame.items(), &mut 0, 0, left_out);
            for item in between(frame.items(), &mut 0, left_out + 1, all).items() {
                without.push(item.clone());
            }
            let less = time(&without);
            if less < whole * 0.8 {
                let alone = between(frame.items(), &mut 0, left_out, left_out + 1);
                println!(
                    "  without item {left_out}: {less:.3}: {:.600}",
                    format!("{:?}", alone.items())
                );
            }
        }
    }
}

pub fn mixed(scenes: &[Scene]) {
    let mut skia = RendererPreparation::start().finish().expect("Skia draws");
    let mut small = SmallRenderer::on(skia.device().retain(), skia.command_queue().retain());
    note_commits(&small.queue);
    for scene in scenes
        .iter()
        .filter(|scene| ["mac-notes", "mac-emoji", "iphone-notes"].contains(&scene.name))
    {
        let texture = small.target(scene.size);
        let mut target = MetalTexture::new(texture.clone());
        let frame = &scene.frames[0];
        skia.draw_frame(frame, scene.scale, &mut target)
            .expect("drawn");
        let whole = small.pixels(&texture);
        for parts in [1, 2, 3, 5, 9] {
            let cut = cut(frame, parts);
            let mut draw = |_: usize| {
                skia.draw_frame(&cut[0], scene.scale, &mut target)
                    .expect("drawn");
                for (number, part) in cut.iter().enumerate().skip(1) {
                    if number % 2 == 1 {
                        small.draw(part, scene.scale, &texture, 1, true);
                    } else {
                        skia.draw_over(part, scene.scale, &target);
                    }
                }
            };
            for pace in [Pace::AfterWork, Pace::EachRefresh] {
                let drawn = times(scene, pace, &mut draw);
                drawn.write(
                    scene.name,
                    "mixed",
                    &format!("switches={} {pace:?}", parts - 1),
                );
            }
            println!(
                "{:26} switches={} {}",
                scene.name,
                parts - 1,
                difference(&small.pixels(&texture), &whole)
            );
        }
    }
}
