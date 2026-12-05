use std::collections::VecDeque;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use super::super::MeasuringOptions;
use super::super::device::{device_json, footprint_megabytes, low_power_and_heat};
use super::super::plan::{HandStep, LinkRates, Step, self_driving_steps};
use super::super::posting::post_json;
use super::super::records::{Section, SectionKind, begin_section, end_section, fill_drawing_times};
use super::super::summary::{json_of_post, json_string, text_of_summaries};
use super::steps::Active;
use crate::scroll_view::HostScrollView;

const LOW_POWER_WORDS: &str = "LOW POWER MODE IS ON. Turn it off in Settings, Battery, before a run, for numbers \
    that compare. A run works either way and records which it was.\n\n";
const BY_HAND_WORDS: &str = "Run by hand: five steps, each named at the top of the screen. Do what it says, then \
    press Next at the top right, and Done after the last.";
const LONGEST_WORDS: usize = 2400;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Pass {
    Itself,
    ByHand,
}

impl Pass {
    const fn words(self) -> &'static str {
        match self {
            Self::Itself => "itself",
            Self::ByHand => "by-hand",
        }
    }
}

type PostResult = (String, Result<String, String>);

pub(super) struct State {
    pub(super) options: MeasuringOptions,
    device_at_launch: String,
    device: String,
    pub(super) shortest_refresh_ms: f64,
    launched: Instant,
    run: String,
    pub(super) pass: Option<Pass>,
    hand_step: usize,
    pub(super) steps: VecDeque<Step>,
    pub(super) active: Option<Active>,
    pub(super) rates: LinkRates,
    pub(super) sections: Vec<Section>,
    sections_posted: usize,
    parts_posted: usize,
    pub(super) numbers: Vec<(String, f64)>,
    pub(super) problems: Vec<String>,
    results: Receiver<PostResult>,
    sender: Sender<PostResult>,
    pub(super) whole: Option<String>,
    whole_sent: Option<Result<String, String>>,
    banner: Option<String>,
}

fn device_with_power(device_at_launch: &str) -> (String, bool, isize) {
    let (low_power, heat) = low_power_and_heat();
    let device = format!(
        "{},\"low_power_mode\":{low_power},\"thermal_state\":{heat}}}",
        device_at_launch.trim_end_matches('}')
    );
    (device, low_power, heat)
}

impl State {
    pub(super) fn new(options: MeasuringOptions) -> Self {
        let (device_at_launch, shortest_refresh_ms) = device_json();
        let (device, _, _) = device_with_power(&device_at_launch);
        let (sender, results) = channel();
        Self {
            options,
            device_at_launch,
            device,
            shortest_refresh_ms,
            launched: Instant::now(),
            run: String::new(),
            pass: None,
            hand_step: 0,
            steps: VecDeque::new(),
            active: None,
            rates: LinkRates::Plain,
            sections: Vec::new(),
            sections_posted: 0,
            parts_posted: 0,
            numbers: Vec::new(),
            problems: Vec::new(),
            results,
            sender,
            whole: None,
            whole_sent: None,
            banner: None,
        }
    }

    pub(super) fn starts_itself_after(&mut self, wait: Duration) -> bool {
        let starts = self.options.starts_itself && self.launched.elapsed() >= wait;
        if starts {
            self.options.starts_itself = false;
        }
        starts
    }

    pub(super) fn begin(&mut self, pass: Pass) {
        let since_epoch = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_secs());
        self.run = format!("run-{since_epoch}");
        self.pass = Some(pass);
        self.sections.clear();
        self.sections_posted = 0;
        self.parts_posted = 0;
        self.numbers.clear();
        self.problems.clear();
        self.whole = None;
        self.whole_sent = None;
        self.active = None;
        self.rates = LinkRates::Plain;
        self.hand_step = 0;
        let (device, low_power, heat) = device_with_power(&self.device_at_launch);
        self.device = device;
        self.numbers.push((
            "low power mode at the start of the pass, 1 when on".to_owned(),
            f64::from(u8::from(low_power)),
        ));
        self.numbers.push((
            "thermal state at the start of the pass, 0 nominal to 3 critical".to_owned(),
            i32::try_from(heat).map_or(-1.0, f64::from),
        ));
        match pass {
            Pass::Itself => {
                self.steps = self_driving_steps().into();
                self.banner = None;
            }
            Pass::ByHand => {
                self.steps = VecDeque::new();
                self.begin_hand_step();
            }
        }
    }

    fn begin_hand_step(&mut self) {
        let step = HandStep::ALL[self.hand_step.min(HandStep::ALL.len() - 1)];
        begin_section(step.label(), SectionKind::ByHand);
        self.banner = Some(format!(
            "Step {} of {}. {} Then press {}.",
            self.hand_step + 1,
            HandStep::ALL.len(),
            step.asks(),
            self.next_button_title()
        ));
    }

    pub(super) const fn next_button_title(&self) -> &'static str {
        if self.hand_step + 1 < HandStep::ALL.len() {
            "Next"
        } else {
            "Done"
        }
    }

    pub(super) fn next_hand_step(&mut self) -> bool {
        self.keep_section();
        self.hand_step += 1;
        if self.hand_step < HandStep::ALL.len() {
            self.begin_hand_step();
            true
        } else {
            self.banner = None;
            false
        }
    }

    pub(super) fn banner(&self) -> Option<&str> {
        self.banner.as_deref()
    }

    pub(super) fn set_banner(&mut self, banner: Option<String>) {
        self.banner = banner;
    }

    fn json_of(&self, post: &str, sections: &[Section]) -> String {
        let problems: Vec<String> = self
            .problems
            .iter()
            .map(|problem| json_string(problem))
            .collect();
        let pass = self.pass.map_or("none", Pass::words);
        let simulator = std::env::var("SIMULATOR_MODEL_IDENTIFIER").unwrap_or_default();
        json_of_post(
            &[
                ("build", json_string(&self.options.build)),
                ("run", json_string(&self.run)),
                ("pass", json_string(pass)),
                ("post", json_string(post)),
                ("first_use", json_string(&self.options.first_use)),
                ("simulator", json_string(&simulator)),
                ("device", self.device.clone()),
                ("problems", format!("[{}]", problems.join(","))),
            ],
            &self.numbers,
            sections,
            self.shortest_refresh_ms,
        )
    }

    fn send(&self, name: String, json: String) {
        let (listener, sender) = (self.options.listener.clone(), self.sender.clone());
        let _ = std::thread::Builder::new()
            .name("measuring post".to_owned())
            .spawn(move || {
                let result = post_json(&listener, &name, &json);
                let _ = sender.send((name, result));
            });
    }

    fn take_drawing_times(&mut self, scroll_view: Option<&HostScrollView>) {
        if let Some(scroll_view) = scroll_view {
            scroll_view.with_drawing_for_measuring(|drawing, _| drawing.note_finished_frames());
        }
        fill_drawing_times(&mut self.sections);
    }

    pub(super) fn post_so_far(&mut self, scroll_view: &HostScrollView) {
        self.take_drawing_times(Some(scroll_view));
        self.parts_posted += 1;
        let post = format!("part-{:02}", self.parts_posted);
        let json = self.json_of(&post, &self.sections[self.sections_posted..]);
        self.sections_posted = self.sections.len();
        let pass = self.pass.map_or("none", Pass::words);
        self.send(format!("{}-{pass}-{post}", self.run), json);
    }

    pub(super) fn post_whole(&mut self, scroll_view: Option<&HostScrollView>) {
        self.take_drawing_times(scroll_view);
        let json = self.json_of("whole", &self.sections);
        let pass = self.pass.map_or("none", Pass::words);
        self.send(format!("{}-{pass}-whole", self.run), json.clone());
        self.whole = Some(json);
        self.whole_sent = None;
    }

    pub(super) fn send_whole_again(&mut self) {
        if let Some(whole) = self.whole.clone() {
            let pass = self.pass.map_or("none", Pass::words);
            self.send(format!("{}-{pass}-whole", self.run), whole);
            self.whole_sent = None;
        }
    }

    pub(super) fn keep_section(&mut self) {
        if let Some(section) = end_section() {
            self.sections.push(section);
        }
    }

    pub(super) fn note_footprint(&mut self, label: &str) {
        match footprint_megabytes() {
            Some(megabytes) => self
                .numbers
                .push((format!("footprint in megabytes, {label}"), megabytes)),
            None => self
                .problems
                .push(format!("No footprint was given {label}.")),
        }
    }

    pub(super) fn take_results(&mut self) -> bool {
        let mut any = false;
        while let Ok((name, result)) = self.results.try_recv() {
            any = true;
            if name.ends_with("-whole") {
                self.whole_sent = Some(result);
            }
        }
        any
    }

    pub(super) fn words(&self) -> String {
        let low_power = if low_power_and_heat().0 {
            LOW_POWER_WORDS
        } else {
            ""
        };
        let Some(whole) = self.whole.as_ref() else {
            return format!(
                "{low_power}Notebook measuring build\n{}\nThe numbers go to {}.\n\nRun by itself: about three \
                 minutes, with no touch. Leave the phone awake and still until this screen comes back. Its last \
                 part shows Skia's test draws, each named at the top of the screen.\n\n{}",
                self.options.build, self.options.listener, BY_HAND_WORDS
            );
        };
        let sent = match &self.whole_sent {
            None => "Sending the numbers…".to_owned(),
            Some(Ok(answer)) => format!("The numbers were sent: {answer}"),
            Some(Err(error)) => format!(
                "The numbers were NOT sent: {error}\nPress Send again, or Copy the numbers and paste them \
                 somewhere they can be read."
            ),
        };
        let mut words = format!("{low_power}{sent}\n{} bytes of numbers.\n", whole.len());
        for problem in &self.problems {
            words.push_str(problem);
            words.push('\n');
        }
        words.push_str(&text_of_summaries(
            &self.numbers,
            &self.sections,
            self.shortest_refresh_ms,
        ));
        words.chars().take(LONGEST_WORDS).collect()
    }
}
