//! The measuring screen: it draws the scenes of a pass, one step at each refresh, and posts what was timed.

use crate::note_blocks::{self, NoteBlock};
use crate::records::{self, SectionLabel};
use crate::text_field::TextField;
use crate::{device, posting};
use gpui::{
    AnyElement, ClipboardItem, Context, Entity, EntityInputHandler, FontWeight, ListAlignment, ListOffset,
    ListState, SharedString, Window, div, list, prelude::*, px, rgb,
};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Instant;

pub const FRAMES_IN_A_SECTION: usize = 300;
const FRAMES_TO_SETTLE: usize = 45;
const BY_HAND_SECTION: u32 = 100;
const LISTENER: Option<&str> = option_env!("NOTEBOOK_MEASURING_LISTENER");
const BUILD: Option<&str> = option_env!("NOTEBOOK_MEASURING_BUILD");
const GPUI_REVISION: &str = include_str!("../../zed-revision");

#[derive(Clone, Copy)]
enum Scene {
    Redraw,
    Scroll(f32),
    Typing,
}

struct Planned {
    label: &'static str,
    scene: Scene,
    waiting: bool,
}

const PLAN: [Planned; 8] = [
    Planned { label: "full redraw of a screen of note text", scene: Scene::Redraw, waiting: false },
    Planned { label: "scrolling note text at 300 points a second", scene: Scene::Scroll(300.0), waiting: false },
    Planned { label: "scrolling note text at 1500 points a second", scene: Scene::Scroll(1500.0), waiting: false },
    Planned { label: "typing one character at each refresh", scene: Scene::Typing, waiting: false },
    Planned { label: "full redraw of a screen of note text", scene: Scene::Redraw, waiting: true },
    Planned { label: "scrolling note text at 300 points a second", scene: Scene::Scroll(300.0), waiting: true },
    Planned { label: "scrolling note text at 1500 points a second", scene: Scene::Scroll(1500.0), waiting: true },
    Planned { label: "typing one character at each refresh", scene: Scene::Typing, waiting: true },
];

enum Stage {
    Start,
    Running { planned: usize, frame: usize },
    Settling { frames_left: usize },
    Posting,
    Done,
    ByHand,
}

pub struct MeasuringView {
    blocks: Rc<Vec<NoteBlock>>,
    list: ListState,
    field: Entity<TextField>,
    stage: Stage,
    scene: Scene,
    typing_source: Vec<char>,
    last_frame: Option<Instant>,
    media_time_at_start_s: f64,
    since_process_start_ms: f64,
    output: Option<PathBuf>,
    idle_frames: usize,
    run: String,
    outcome: Vec<String>,
    last_post: Option<String>,
    launch: Option<Value>,
    sizes_seen: Vec<(f32, f32)>,
    tallest_keyboard: f32,
    font_family: String,
}

impl MeasuringView {
    pub fn new(media_time_at_start_s: f64, since_process_start_ms: f64, cx: &mut Context<Self>) -> Self {
        let blocks = Rc::new(note_blocks::note_blocks());
        let typing_source = blocks.iter().flat_map(|block| block.text.chars().chain([' '])).collect();
        let seconds = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| since.as_secs());
        Self {
            list: ListState::new(blocks.len(), ListAlignment::Top, px(200.0)),
            blocks,
            field: cx.new(TextField::new),
            stage: Stage::Start,
            scene: Scene::Redraw,
            typing_source,
            last_frame: None,
            media_time_at_start_s,
            since_process_start_ms,
            output: std::env::var_os("MEASURING_GPUI_OUTPUT").map(PathBuf::from),
            idle_frames: 0,
            run: format!("gpui-run-{seconds}"),
            outcome: Vec::new(),
            last_post: None,
            launch: None,
            sizes_seen: Vec::new(),
            tallest_keyboard: 0.0,
            font_family: std::env::var("MEASURING_GPUI_FONT").unwrap_or_else(|_| "Inter".to_owned()),
        }
    }

    fn begin_pass(&mut self, cx: &mut Context<Self>) {
        self.outcome.clear();
        self.stage = Stage::Running { planned: 0, frame: 0 };
        cx.notify();
    }

    fn begin_by_hand(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.keep_launch(&gpui::frame_timing::take());
        self.sizes_seen.clear();
        self.tallest_keyboard = 0.0;
        self.field.update(cx, |field, cx| field.clear(window, cx));
        self.stage = Stage::ByHand;
        cx.notify();
    }

    fn keep_launch(&mut self, recorded: &gpui::frame_timing::Recorded) {
        if self.launch.is_none() {
            self.launch = Some(records::launch(recorded, self.media_time_at_start_s, self.since_process_start_ms));
        }
    }

    fn step(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.stage {
            Stage::Start => {
                if self.output.is_some() {
                    self.idle_frames += 1;
                    if self.idle_frames > 60 {
                        self.begin_pass(cx);
                    }
                    window.request_animation_frame();
                }
            }
            Stage::Running { planned, frame } => {
                let plan = &PLAN[planned];
                if frame == 0 {
                    gpui::frame_timing::set_waiting_for_graphics_card(plan.waiting);
                    self.scene = plan.scene;
                    self.list.scroll_to(ListOffset { item_ix: 0, offset_in_item: px(0.0) });
                    self.field.update(cx, |field, cx| field.clear(window, cx));
                    self.last_frame = None;
                }
                let section = planned as u32 + 1;
                gpui::frame_timing::with_tick(|tick| tick.section = section);
                let now = Instant::now();
                match plan.scene {
                    Scene::Redraw => {
                        if frame == FRAMES_IN_A_SECTION / 3 || frame == 2 * FRAMES_IN_A_SECTION / 3 {
                            self.list.scroll_by(window.viewport_size().height);
                        }
                    }
                    Scene::Scroll(points_a_second) => {
                        if let Some(last) = self.last_frame {
                            self.list.scroll_by(px(points_a_second * (now - last).as_secs_f32()));
                        }
                    }
                    Scene::Typing => {
                        let character = self.typing_source[frame % self.typing_source.len()];
                        let mut bytes = [0u8; 4];
                        let text: &str = character.encode_utf8(&mut bytes);
                        self.field.update(cx, |field, cx| field.replace_text_in_range(None, text, window, cx));
                    }
                }
                self.last_frame = Some(now);
                self.stage = if frame + 1 < FRAMES_IN_A_SECTION {
                    Stage::Running { planned, frame: frame + 1 }
                } else if planned + 1 < PLAN.len() {
                    Stage::Running { planned: planned + 1, frame: 0 }
                } else {
                    Stage::Settling { frames_left: FRAMES_TO_SETTLE }
                };
                window.request_animation_frame();
            }
            Stage::Settling { frames_left } => {
                gpui::frame_timing::set_waiting_for_graphics_card(false);
                if frames_left == 0 {
                    self.finish_pass("itself", window, cx);
                } else {
                    self.stage = Stage::Settling { frames_left: frames_left - 1 };
                    window.request_animation_frame();
                }
            }
            Stage::ByHand => {
                gpui::frame_timing::with_tick(|tick| tick.section = BY_HAND_SECTION);
                let viewport = window.viewport_size();
                let seen = (f32::from(viewport.width), f32::from(viewport.height));
                if self.sizes_seen.last() != Some(&seen) {
                    self.sizes_seen.push(seen);
                }
                self.tallest_keyboard = self.tallest_keyboard.max(f32::from(window.insets().ime.bottom));
            }
            Stage::Posting | Stage::Done => {}
        }
    }

    fn finish_pass(&mut self, pass: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        let recorded = gpui::frame_timing::take();
        self.keep_launch(&recorded);
        let labels: Vec<SectionLabel> = if pass == "itself" {
            PLAN.iter()
                .enumerate()
                .map(|(index, planned)| SectionLabel {
                    id: index as u32 + 1,
                    label: if planned.waiting {
                        format!("{}, waiting for the graphics card before presenting", planned.label)
                    } else {
                        planned.label.to_owned()
                    },
                    waiting_for_graphics_card: planned.waiting,
                })
                .collect()
        } else {
            vec![SectionLabel {
                id: BY_HAND_SECTION,
                label: "typing by hand with the system keyboard".to_owned(),
                waiting_for_graphics_card: false,
            }]
        };
        let sections = records::sections(&labels, &recorded);
        let viewport = window.viewport_size();
        let insets = window.insets();
        let (characters, newlines, edits) = {
            let field = self.field.read(cx);
            (field.content.chars().count(), field.content.matches('\n').count(), field.edits)
        };
        self.outcome = sections
            .iter()
            .map(|section| {
                let part = |name: &str| section["summary"][name]["median"].as_f64().unwrap_or(-1.0);
                format!(
                    "{}: main thread {:.1} ms, graphics card {:.1} ms, {} of {} refreshes with no frame",
                    section["label"].as_str().unwrap_or(""),
                    part("main_thread_ms"),
                    part("graphics_card_ms"),
                    section["summary"]["refreshes_with_no_frame_presented"],
                    section["summary"]["ticks"],
                )
            })
            .collect();
        let body = json!({
            "build": BUILD.unwrap_or("not named"),
            "gpui_revision": GPUI_REVISION.trim(),
            "run": self.run,
            "pass": pass,
            "device": {
                "model": device::system_text("hw.machine"),
                "system_version": device::system_text("kern.osproductversion"),
                "window_points": [f32::from(viewport.width), f32::from(viewport.height)],
                "scale": window.scale_factor(),
                "power_mode": format!("{:?}", cx.power_mode()),
                "thermal_state": format!("{:?}", cx.thermal_state()),
                "graphics_card": window.gpu_specs().map(|specs| format!("{specs:?}")),
                "safe_area_top": f32::from(insets.safe_area.top),
                "safe_area_bottom": f32::from(insets.safe_area.bottom),
                "font_family": self.font_family,
            },
            "launch": self.launch,
            "by_hand": {
                "characters_in_the_field": characters,
                "line_breaks_in_the_field": newlines,
                "edits_the_field_took": edits,
                "window_sizes_seen": self.sizes_seen,
                "tallest_keyboard_points": self.tallest_keyboard,
            },
            "frames_in_a_section": FRAMES_IN_A_SECTION,
            "sections": sections,
        })
        .to_string();
        self.last_post = Some(body.clone());
        if let Some(path) = &self.output {
            if let Err(error) = std::fs::write(path, &body) {
                eprintln!("could not write {}: {error}", path.display());
            }
            for line in &self.outcome {
                println!("{line}");
            }
            cx.quit();
            return;
        }
        self.stage = Stage::Posting;
        let name = format!("{}-{pass}", self.run);
        let post = cx.background_executor().spawn(async move {
            match LISTENER {
                Some(listener) => posting::post_json(listener, &name, &body),
                None => Err("this build was told no listener".to_owned()),
            }
        });
        cx.spawn(async move |this, cx| {
            let answer = post.await;
            this.update(cx, |this, cx| {
                this.outcome.insert(
                    0,
                    match answer {
                        Ok(said) => format!("The numbers were sent: {said}."),
                        Err(error) => format!("The numbers were NOT sent: {error}. Use Copy the numbers."),
                    },
                );
                this.stage = Stage::Done;
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    fn button(
        &self,
        name: &'static str,
        cx: &mut Context<Self>,
        pressed: fn(&mut Self, &mut Window, &mut Context<Self>),
    ) -> impl IntoElement + use<> {
        div()
            .id(name)
            .mx(px(16.0))
            .my(px(6.0))
            .py(px(12.0))
            .rounded(px(12.0))
            .bg(rgb(0x0a84ff))
            .text_color(rgb(0xffffff))
            .flex()
            .justify_center()
            .child(name)
            .on_click(cx.listener(move |this, _, window, cx| pressed(this, window, cx)))
    }

    fn note_list(&self) -> impl IntoElement + use<> {
        let blocks = Rc::clone(&self.blocks);
        list(self.list.clone(), move |index, _window, _cx| block_element(&blocks[index])).flex_1().w_full()
    }
}

fn block_element(block: &NoteBlock) -> AnyElement {
    let (text_size, line_height, weight, above, below) = match block.kind {
        note_blocks::LARGE_HEADING => (26.0, 34.0, 650.0, 18.0, 6.0),
        note_blocks::SMALL_HEADING => (20.0, 28.0, 600.0, 12.0, 4.0),
        _ => (17.0, 26.0, 400.0, 0.0, 8.0),
    };
    let marker = match block.kind {
        note_blocks::BULLET => Some(div().w(px(28.0)).flex_none().child("•")),
        note_blocks::NUMBERED => Some(div().w(px(28.0)).flex_none().child("1.")),
        note_blocks::CHECKBOX => Some(
            div().w(px(28.0)).flex_none().child(
                div()
                    .mt(px(5.0))
                    .size(px(16.0))
                    .rounded(px(4.0))
                    .border_1()
                    .border_color(rgb(0x8e8e93))
                    .when(block.checked, |checkbox| checkbox.bg(rgb(0x0a84ff))),
            ),
        ),
        _ => None,
    };
    div()
        .w_full()
        .flex()
        .flex_row()
        .pl(px(16.0 + 28.0 * f32::from(block.indent)))
        .pr(px(16.0))
        .pt(px(above))
        .pb(px(below))
        .text_size(px(text_size))
        .line_height(px(line_height))
        .font_weight(FontWeight(weight))
        .children(marker)
        .child(div().flex_1().min_w_0().child(SharedString::new_static(block.text)))
        .into_any_element()
}

impl Render for MeasuringView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.step(window, cx);
        let insets = window.insets();
        let page = div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(0xffffff))
            .text_color(rgb(0x1c1c1e))
            .font_family(SharedString::from(self.font_family.clone()))
            .text_size(px(17.0))
            .line_height(px(26.0))
            .when(!matches!(self.stage, Stage::Running { .. } | Stage::Settling { .. }), |page| {
                page.pt(insets.safe_area.top).pb(insets.safe_area.bottom.max(insets.ime.bottom))
            });
        match self.stage {
            Stage::Running { .. } | Stage::Settling { .. } => match self.scene {
                Scene::Typing => page.child(self.field.clone()).child(self.note_list()),
                _ => page.child(self.note_list()),
            },
            Stage::ByHand => page
                .child(div().px(px(16.0)).child(
                    "Tap the field and type a few words. Press Return. Touch and hold a word. Turn the phone on \
                     its side and back. Then press Done.",
                ))
                .child(self.button("Done", cx, |this, window, cx| this.finish_pass("by-hand", window, cx)))
                .child(self.field.clone()),
            Stage::Posting => page.child(div().p(px(16.0)).child("Sending the numbers...")),
            Stage::Start | Stage::Done => {
                let power = format!("Power mode: {:?}. Thermal state: {:?}.", cx.power_mode(), cx.thermal_state());
                page.child(div().px(px(16.0)).pt(px(12.0)).text_size(px(22.0)).child("GPUI measuring"))
                    .child(div().px(px(16.0)).child(power))
                    .child(div().px(px(16.0)).child(
                        "Turn Low Power Mode off. Run by itself takes about 45 seconds: leave the phone still.",
                    ))
                    .child(self.button("Run by itself", cx, |this, _, cx| this.begin_pass(cx)))
                    .child(self.button("Type by hand", cx, |this, window, cx| this.begin_by_hand(window, cx)))
                    .when(self.last_post.is_some(), |page| {
                        page.child(self.button("Copy the numbers", cx, |this, _, cx| {
                            if let Some(post) = &this.last_post {
                                cx.write_to_clipboard(ClipboardItem::new_string(post.clone()));
                            }
                        }))
                    })
                    .children(
                        self.outcome
                            .iter()
                            .map(|line| div().px(px(16.0)).text_size(px(12.0)).line_height(px(16.0)).child(line.clone())),
                    )
            }
        }
    }
}
