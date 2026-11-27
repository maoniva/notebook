//! Turns what GPUI's frame timing patch recorded into the sections of a post, each with its ticks and a summary.

use gpui::frame_timing::{Recorded, Tick};
use serde_json::{Value, json};
use std::collections::HashMap;

/// A section of a pass: the ticks whose frames the app drew under one label.
pub struct SectionLabel {
    pub id: u32,
    pub label: String,
    pub waiting_for_graphics_card: bool,
}

fn rounded(value: f64) -> f64 {
    (value * 1000.0).round() / 1000.0
}

fn spread(values: &[f64]) -> Value {
    if values.is_empty() {
        return Value::Null;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let at = |part: f64| sorted[((sorted.len() - 1) as f64 * part).round() as usize];
    json!({
        "median": rounded(at(0.5)),
        "95_in_100": rounded(at(0.95)),
        "99_in_100": rounded(at(0.99)),
        "slowest": rounded(sorted[sorted.len() - 1]),
        "count": sorted.len(),
    })
}

fn median(values: &[f64]) -> Option<f64> {
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    sorted.get(sorted.len() / 2).copied()
}

/// Refreshes that passed between two presented frames with no frame shown, when a frame was wanted at each.
fn refreshes_missed(times: &[f64], refresh_s: f64) -> usize {
    times
        .windows(2)
        .map(|pair| (((pair[1] - pair[0]) / refresh_s).round() as usize).saturating_sub(1))
        .sum()
}

pub const TICK_COLUMNS: [&str; 16] = [
    "began_ms",
    "main_thread_ms",
    "draw_ms",
    "present_ms",
    "next_drawable_ms",
    "encode_ms",
    "commit_ms",
    "wait_for_graphics_card_ms",
    "graphics_card_ms",
    "kernel_ms",
    "finished_after_commit_ms",
    "display_link_timestamp_s",
    "display_link_target_s",
    "presented_time_s",
    "glyphs",
    "quads",
];

fn section(label: &SectionLabel, ticks: &[&Tick], recorded: &Recorded) -> Value {
    let finished: HashMap<u64, _> = recorded.finished.iter().map(|finished| (finished.frame, finished)).collect();
    let presented: HashMap<u64, f64> =
        recorded.presented.iter().map(|presented| (presented.frame, presented.presented_time_s)).collect();
    let number = |value: Option<f64>| value.map_or(Value::Null, |value| json!(rounded(value)));
    let mut rows = Vec::new();
    let (mut main_thread, mut draw, mut present, mut next_drawable, mut encode, mut commit) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let (mut wait, mut graphics_card, mut kernel, mut finished_after, mut whole) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let (mut link_times, mut link_lengths, mut presented_times, mut glyphs, mut quads) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let (mut frames, mut never_presented, mut no_handler) = (0usize, 0usize, 0usize);
    for tick in ticks {
        let frame_finished = tick.frame.and_then(|frame| finished.get(&frame));
        let frame_presented = tick.frame.and_then(|frame| presented.get(&frame).copied());
        let main_thread_ms = (tick.ended_s - tick.began_s) * 1000.0 - tick.wait_ms.unwrap_or(0.0);
        let finished_after_commit =
            frame_finished.zip(tick.committed_s).map(|(finished, committed)| (finished.completed_s - committed) * 1000.0);
        rows.push(json!([
            rounded(tick.began_s * 1000.0),
            rounded(main_thread_ms),
            number(tick.draw_ms),
            number(tick.present_ms.map(|present| present - tick.wait_ms.unwrap_or(0.0))),
            number(tick.next_drawable_ms),
            number(tick.encode_ms),
            number(tick.commit_ms),
            number(tick.wait_ms),
            number(frame_finished.map(|finished| finished.graphics_card_ms)),
            number(frame_finished.map(|finished| finished.kernel_ms)),
            number(finished_after_commit),
            tick.display_link_timestamp_s,
            tick.display_link_target_s,
            frame_presented,
            tick.glyphs,
            tick.quads,
        ]));
        if let (Some(timestamp), Some(target)) = (tick.display_link_timestamp_s, tick.display_link_target_s) {
            link_times.push(timestamp);
            link_lengths.push(target - timestamp);
        }
        if tick.present_ms.is_none() {
            continue;
        }
        frames += 1;
        main_thread.push(main_thread_ms);
        draw.extend(tick.draw_ms);
        present.extend(tick.present_ms.map(|present| present - tick.wait_ms.unwrap_or(0.0)));
        next_drawable.extend(tick.next_drawable_ms);
        encode.extend(tick.encode_ms);
        commit.extend(tick.commit_ms);
        wait.extend(tick.wait_ms);
        glyphs.push(tick.glyphs as f64);
        quads.push(tick.quads as f64);
        if let Some(finished) = frame_finished {
            graphics_card.push(finished.graphics_card_ms);
            kernel.push(finished.kernel_ms);
            whole.push(main_thread_ms + finished.graphics_card_ms);
        }
        finished_after.extend(finished_after_commit);
        match frame_presented {
            Some(time) if time > 0.0 => presented_times.push(time),
            Some(_) => never_presented += 1,
            None => no_handler += 1,
        }
    }
    presented_times.sort_by(f64::total_cmp);
    let presented_gaps: Vec<f64> = presented_times.windows(2).map(|pair| pair[1] - pair[0]).collect();
    let refresh_s = median(&link_lengths).filter(|length| *length > 0.0).or_else(|| median(&presented_gaps));
    let tick_gaps: Vec<f64> = ticks.windows(2).map(|pair| (pair[1].began_s - pair[0].began_s) * 1000.0).collect();
    let seconds = ticks.first().zip(ticks.last()).map_or(0.0, |(first, last)| last.ended_s - first.began_s);
    json!({
        "label": label.label,
        "waiting_for_graphics_card": label.waiting_for_graphics_card,
        "summary": {
            "ticks": ticks.len(),
            "frames": frames,
            "seconds": rounded(seconds),
            "refresh_ms": refresh_s.map(|refresh| rounded(refresh * 1000.0)),
            "ticks_with_no_frame_drawn": ticks.len() - frames,
            "refreshes_the_display_link_skipped": refresh_s.map(|refresh| refreshes_missed(&link_times, refresh)),
            "refreshes_with_no_frame_presented": refresh_s.map(|refresh| refreshes_missed(&presented_times, refresh)),
            "frames_never_presented": never_presented,
            "frames_with_no_presented_time": no_handler,
            "main_thread_ms": spread(&main_thread),
            "draw_ms": spread(&draw),
            "present_ms": spread(&present),
            "next_drawable_ms": spread(&next_drawable),
            "encode_ms": spread(&encode),
            "commit_ms": spread(&commit),
            "wait_for_graphics_card_ms": spread(&wait),
            "graphics_card_ms": spread(&graphics_card),
            "kernel_ms": spread(&kernel),
            "finished_after_commit_ms": spread(&finished_after),
            "main_thread_and_graphics_card_ms": spread(&whole),
            "since_last_tick_ms": spread(&tick_gaps),
            "glyphs": spread(&glyphs),
            "quads": spread(&quads),
        },
        "tick_columns": TICK_COLUMNS,
        "ticks": rows,
    })
}

/// The sections of a pass, in the order of `labels`, from everything recorded.
pub fn sections(labels: &[SectionLabel], recorded: &Recorded) -> Vec<Value> {
    labels
        .iter()
        .map(|label| {
            let ticks: Vec<&Tick> = recorded.ticks.iter().filter(|tick| tick.section == label.id).collect();
            section(label, &ticks, recorded)
        })
        .collect()
}

/// The first ticks of the process, before any section: when each began, how long it took and when it was shown.
pub fn launch(recorded: &Recorded, media_time_at_start_s: f64, since_process_start_ms: f64) -> Value {
    let presented: HashMap<u64, f64> =
        recorded.presented.iter().map(|presented| (presented.frame, presented.presented_time_s)).collect();
    let finished: HashMap<u64, _> = recorded.finished.iter().map(|finished| (finished.frame, finished)).collect();
    let first_frames: Vec<Value> = recorded
        .ticks
        .iter()
        .filter(|tick| tick.present_ms.is_some())
        .take(12)
        .map(|tick| {
            let shown = tick
                .frame
                .and_then(|frame| presented.get(&frame))
                .filter(|time| **time > 0.0)
                .map(|time| rounded((time - media_time_at_start_s) * 1000.0));
            json!({
                "began_ms_after_main": rounded(tick.began_s * 1000.0),
                "main_thread_ms": rounded((tick.ended_s - tick.began_s) * 1000.0),
                "draw_ms": tick.draw_ms.map(rounded),
                "present_ms": tick.present_ms.map(rounded),
                "graphics_card_ms": tick.frame.and_then(|frame| finished.get(&frame)).map(|f| rounded(f.graphics_card_ms)),
                "presented_ms_after_main": shown,
                "glyphs": tick.glyphs,
            })
        })
        .collect();
    json!({
        "process_start_to_main_ms": rounded(since_process_start_ms),
        "first_frames": first_frames,
    })
}
