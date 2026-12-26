//! Tests of `notebook-measuring-build` through its seam: the frame watcher the host tells of each frame, against a
//! fixed clock, and the posts it builds, which the tools' listener stores and holds to the simulator's budgets.

use std::cell::Cell;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::process::{Command, Output, Stdio};
use std::rc::Rc;
use std::time::{Duration, Instant};

use drawing::{DisplayList, KeptImageCounts};
use geometry::{Scale, Size};
use host_contract::Frame;
use host_ios::{FrameCause, FrameTimes, FrameWatcher};
use notebook_measuring_build::{FrameRecords, PostFacts, PostScope, SectionKind};

const LISTENER: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tools/measuring-listener.py"
);

struct Clock {
    started: Instant,
    now: Rc<Cell<Instant>>,
}

impl Clock {
    fn new() -> Self {
        let started = Instant::now();
        Self {
            started,
            now: Rc::new(Cell::new(started)),
        }
    }

    fn set(&self, milliseconds: u64) {
        self.now
            .set(self.started + Duration::from_millis(milliseconds));
    }

    fn records(&self) -> FrameRecords {
        let now = Rc::clone(&self.now);
        FrameRecords::new(self.started, Box::new(move || now.get()))
    }
}

const fn drawn(app_part_ms: u64) -> FrameTimes {
    FrameTimes {
        app_part: Duration::from_millis(app_part_ms),
        drawing_on_main_thread: Duration::from_micros(1500),
    }
}

fn post(records: &FrameRecords, scope: PostScope) -> String {
    records.post(
        scope,
        PostFacts {
            facts: &[],
            numbers: &[],
            shortest_refresh_ms: 16.667,
        },
    )
}

fn frame_budgets(json: &str) -> &str {
    let start = json.find("\"frame_budgets\":").unwrap();
    let end = start + json[start..].find('}').unwrap() + 1;
    &json[start..end]
}

fn refreshes_with_a_frame_each(records: &FrameRecords, ticks_at: &[f64]) {
    for &at in ticks_at {
        records.note_tick(at, at + 0.016);
        records.frame_wanted();
        records.frame_drawn(drawn(1), true);
    }
}

#[test]
fn a_section_holds_its_ticks_and_touches_and_only_the_frames_presented() {
    let clock = Clock::new();
    let records = clock.records();
    records.begin_section("pan to the notes sidebar", SectionKind::App);
    records.note_tick(10.0, 10.016);
    records.touch_arrived(10.001);
    records.frame_asked(FrameCause::Touch);
    records.events_passed(Duration::from_micros(250));
    clock.set(100);
    records.frame_drawn(drawn(2), true);
    records.layout_pass_ended(Duration::from_millis(3));
    records.frame_drawn(drawn(2), false);
    let frames_in_section = records.frames_in_section();
    clock.set(1000);
    records.keep_section();
    records.keep_section();

    let json = post(&records, PostScope::Whole);

    assert_eq!(frames_in_section, 1);
    assert_eq!(records.sections_kept(), 1);
    assert!(json.contains(
        "{\"label\":\"pan to the notes sidebar\",\"kind\":\"app\",\"began_ms\":0.000,\"ended_ms\":1000.000,"
    ));
    assert!(json.contains(
        "\"frames\":[[100.000,\"touch\",0.250,2.000,1.500,3.000,10000.000,16.000,null]]"
    ));
    assert!(json.contains("\"ticks\":[[10000.000,16.000,1,1]],\"touches_at_ms\":[10001.000]}"));
}

#[test]
fn each_tick_says_whether_a_frame_was_wanted_and_whether_one_was_presented() {
    let clock = Clock::new();
    let records = clock.records();
    records.begin_section("by hand: scrolling the notebook view", SectionKind::ByHand);
    records.note_tick(1.000, 1.016);
    records.note_tick(1.016, 1.032);
    records.frame_wanted();
    records.frame_drawn(drawn(1), true);
    records.note_tick(1.032, 1.048);
    records.frame_wanted();
    records.frame_drawn(drawn(1), false);
    records.note_tick(1.048, 1.064);
    records.frame_wanted();
    records.frame_unchanged();
    records.note_tick(1.096, 1.112);
    records.keep_section();

    let json = post(&records, PostScope::Whole);
    let text = records.summaries(&[], 16.667);

    assert!(json.contains(
        "\"ticks\":[[1000.000,16.000,0,0],[1016.000,16.000,1,1],[1032.000,16.000,1,0],[1048.000,16.000,0,0],\
         [1096.000,16.000,0,0]]"
    ));
    assert!(json.contains(
        "\"ticks\":5,\"ticks_with_a_frame_wanted_and_none_presented\":1,\
         \"ticks_with_no_frame_wanted\":3,\"refreshes_the_display_link_skipped\":2,"
    ));
    assert!(text.contains("of 5 ticks 1 wanted a frame and got none, 2 refreshes skipped"));
}

#[test]
fn a_frame_gets_its_drawing_time_once_the_graphics_card_reports_it_finished() {
    let clock = Clock::new();
    let records = clock.records();
    records.begin_section("scrolling the notebook view", SectionKind::App);
    for _ in 0..3 {
        records.frame_drawn(drawn(1), true);
    }
    records.keep_section();

    records.frames_finished(&[Duration::from_millis(4)], 0);
    let before = post(&records, PostScope::Whole);
    records.frames_finished(&[Duration::from_millis(6)], 1);
    let after = post(&records, PostScope::Whole);

    assert!(before.contains(",4.000],"));
    assert!(before.contains(",null],"));
    assert!(after.contains(",4.000],"));
    assert!(after.contains(",null],"));
    assert!(after.contains(",6.000]]"));
    assert!(after.contains(
        "\"drawing_ms\":{\"median\":6.000,\"95_in_100\":6.000,\"slowest\":6.000},\"frames_lost\":1"
    ));
}

#[test]
fn a_section_says_what_each_frame_did_with_the_kept_images() {
    let clock = Clock::new();
    let records = clock.records();
    let kept = |drawn_again, only_composed, bytes_kept| KeptImageCounts {
        drawn_again,
        drawn_ahead: 0,
        only_composed,
        bytes_kept,
    };
    records.frame_drawn(drawn(1), true);
    records.images_kept(kept(9, 9, 99));
    records.begin_section("toolbar's fade", SectionKind::App);
    records.frame_drawn(drawn(1), true);
    records.images_kept(kept(2, 0, 4096));
    records.frame_drawn(drawn(1), true);
    records.images_kept(kept(0, 2, 1024));
    records.frame_drawn(drawn(1), true);
    records.keep_section();

    let json = post(&records, PostScope::Whole);

    assert!(json.contains(
        "\"kept_image_columns\":[\"drawn_again\",\"drawn_ahead\",\"only_composed\",\"bytes_kept\"],\
         \"kept_images\":[[2,0,0,4096],[0,0,2,1024],null],"
    ));
}

#[test]
fn a_frame_presented_outside_any_section_still_takes_its_turn_at_the_graphics_card() {
    let clock = Clock::new();
    let records = clock.records();
    records.frame_drawn(drawn(1), true);
    records.begin_section("typing", SectionKind::App);
    records.frame_drawn(drawn(1), true);
    records.keep_section();

    records.frames_finished(&[Duration::from_millis(9), Duration::from_millis(3)], 0);

    assert!(
        post(&records, PostScope::Whole)
            .contains("\"drawing_ms\":{\"median\":3.000,\"95_in_100\":3.000,\"slowest\":3.000}")
    );
}

#[test]
fn the_frame_budgets_are_measured_over_the_app_s_sections_alone() {
    let clock = Clock::new();
    let records = clock.records();
    records.begin_section("pan to the notes sidebar", SectionKind::App);
    refreshes_with_a_frame_each(&records, &[1.000, 1.016, 1.032]);
    records.note_tick(1.048, 1.064);
    records.frame_wanted();
    records.keep_section();
    records.begin_section("Skia: full redraw of the app area", SectionKind::TestDraw);
    refreshes_with_a_frame_each(&records, &[2.0]);
    records.keep_section();
    records.frames_finished(&[2, 3, 5, 40].map(Duration::from_millis), 0);

    let json = post(&records, PostScope::Whole);

    assert_eq!(
        frame_budgets(&json),
        "\"frame_budgets\":{\"sections\":1,\"frames_finished\":3,\"frames_lost\":0,\"frames_unreported\":0,\
         \"drawing_ms_95_in_100\":5.000,\"slowest_drawing_ms\":5.000,\"refreshes_wanting_a_frame\":4,\
         \"refreshes_without_a_frame\":1}"
    );
}

#[test]
fn a_frame_the_graphics_card_has_not_reported_counts_against_the_drawing_budget() {
    let clock = Clock::new();
    let records = clock.records();
    records.begin_section("scrolling the notebook view", SectionKind::App);
    refreshes_with_a_frame_each(&records, &[1.000, 1.016, 1.032]);
    records.keep_section();
    records.frames_finished(&[4, 6].map(Duration::from_millis), 0);

    let json = post(&records, PostScope::Whole);

    assert_eq!(
        frame_budgets(&json),
        "\"frame_budgets\":{\"sections\":1,\"frames_finished\":2,\"frames_lost\":0,\"frames_unreported\":1,\
         \"drawing_ms_95_in_100\":null,\"slowest_drawing_ms\":6.000,\"refreshes_wanting_a_frame\":3,\
         \"refreshes_without_a_frame\":0}"
    );
}

#[test]
fn a_refresh_the_display_link_skipped_while_a_frame_was_owed_counts_as_one_without_a_frame() {
    let clock = Clock::new();
    let records = clock.records();
    records.begin_section("scrolling the notebook view", SectionKind::App);
    refreshes_with_a_frame_each(&records, &[1.000, 1.016, 1.064, 1.080]);
    records.keep_section();
    records.frames_finished(&[1, 1, 1, 1].map(Duration::from_millis), 0);

    let json = post(&records, PostScope::Whole);

    assert!(
        frame_budgets(&json)
            .ends_with("\"refreshes_wanting_a_frame\":6,\"refreshes_without_a_frame\":2}")
    );
}

#[test]
fn the_cold_open_is_the_time_from_the_program_starting_to_its_first_frame_presented() {
    let clock = Clock::new();
    let records = clock.records();

    clock.set(480);
    records.frame_drawn(drawn(1), false);
    clock.set(512);
    records.frame_drawn(drawn(1), true);
    clock.set(530);
    records.frame_drawn(drawn(1), true);

    assert!(post(&records, PostScope::Whole).contains(
        "\"numbers\":{\"milliseconds from the program starting to its first frame presented\":512.000}"
    ));
}

#[test]
fn a_post_holds_its_facts_and_numbers_every_frame_and_a_summary_of_each_section() {
    let clock = Clock::new();
    let records = clock.records();
    records.begin_section("by \"hand\"", SectionKind::ByHand);
    records.frame_asked(FrameCause::Scroll);
    records.frame_drawn(drawn(2), true);
    records.keep_section();
    let numbers = [("footprint in megabytes, at rest".to_owned(), 81.25)];

    let json = records.post(
        PostScope::Whole,
        PostFacts {
            facts: &[("pass", "\"by-hand\"".to_owned())],
            numbers: &numbers,
            shortest_refresh_ms: 16.667,
        },
    );
    let text = records.summaries(&numbers, 16.667);

    assert!(json.starts_with(
        "{\"pass\":\"by-hand\",\n\"numbers\":{\"footprint in megabytes, at rest\":81.250,\
         \"milliseconds from the program starting to its first frame presented\":0.000}"
    ));
    assert!(json.contains("\"label\":\"by \\\"hand\\\"\",\"kind\":\"by hand\""));
    assert!(json.contains("\"frames\":1,"));
    assert!(json.contains("\"refresh_ms\":16.667,\"refresh_is_measured\":false"));
    assert!(json.contains("\"frames_by_cause\":{\"scroll\":1}"));
    assert!(
        json.contains("\"app_part_ms\":{\"median\":2.000,\"95_in_100\":2.000,\"slowest\":2.000}")
    );
    assert!(json.contains(",\"scroll\",0.000,2.000,1.500,null,null,null,null]"));
    assert!(text.starts_with(
        "footprint in megabytes, at rest: 81.2\n\
         by \"hand\": 1 frames, 0 took 2 refreshes or more of 16.7 ms; app part 2.0 ms"
    ));
}

#[test]
fn a_post_since_the_last_holds_only_the_sections_kept_after_it_and_the_whole_holds_every_one() {
    let clock = Clock::new();
    let records = clock.records();
    records.begin_section("first", SectionKind::App);
    records.keep_section();
    let first = post(&records, PostScope::SinceLastPost);
    records.begin_section("second", SectionKind::App);
    records.keep_section();

    let second = post(&records, PostScope::SinceLastPost);
    let whole = post(&records, PostScope::Whole);
    records.forget_sections();
    let after_forgetting = post(&records, PostScope::SinceLastPost);

    assert!(first.contains("\"label\":\"first\"") && !first.contains("\"label\":\"second\""));
    assert!(second.contains("\"label\":\"second\"") && !second.contains("\"label\":\"first\""));
    assert!(whole.contains("\"label\":\"first\"") && whole.contains("\"label\":\"second\""));
    assert!(after_forgetting.contains("\"sections\":[]"));
}

#[test]
fn the_frame_watcher_gives_a_frame_in_place_of_the_app_s_once_and_counts_frames_not_presented() {
    let clock = Clock::new();
    let records = clock.records();
    let frame = Frame {
        size: Size::default(),
        scale: Scale(2.0),
        display_list: DisplayList::default(),
    };
    records.begin_section("Skia: full redraw", SectionKind::TestDraw);

    records.draw_in_place_of_app(frame.clone());
    let given = [
        records.frame_in_place_of_app(),
        records.frame_in_place_of_app(),
    ];
    records.frame_asked(FrameCause::InPlaceOfApp);
    records.frame_drawn(drawn(0), true);
    records.frame_drawn(drawn(0), false);
    records.frames_finished(&[Duration::from_millis(3)], 0);
    records.keep_section();

    assert_eq!(given, [Some(frame), None]);
    assert_eq!(records.take_frames_not_presented(), 1);
    assert_eq!(records.take_frames_not_presented(), 0);
    let json = post(&records, PostScope::Whole);
    assert!(
        json.contains("\"frames\":[[0.000,\"test draw\",0.000,0.000,1.500,null,null,null,3.000]]")
    );
}

fn post_to_listener(address: &str, name: &str, json: &str) -> String {
    let mut stream = TcpStream::connect(address).unwrap();
    write!(
        stream,
        "POST /measurements/{name} HTTP/1.1\r\nHost: {address}\r\nContent-Type: application/json\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n{json}",
        json.len()
    )
    .unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).unwrap();
    answer
}

#[test]
fn the_listener_of_the_tools_stores_a_post_as_json_that_reads_back() {
    let clock = Clock::new();
    let records = clock.records();
    let folder = test_folder("measuring-listener");
    let mut listener = Command::new("python3")
        .args([LISTENER, "listen", "127.0.0.1", "0", &folder])
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut said = String::new();
    let mut listener_says = BufReader::new(listener.stdout.take().unwrap());
    listener_says.read_line(&mut said).unwrap();
    let address = said
        .strip_prefix("listening on ")
        .and_then(|rest| rest.split(',').next())
        .unwrap()
        .to_owned();
    records.begin_section("pan to the notes sidebar", SectionKind::App);
    records.frame_asked(FrameCause::Touch);
    records.frame_drawn(drawn(1), true);
    records.keep_section();
    let json = post(&records, PostScope::Whole);

    let answer = post_to_listener(&address, "run-7-itself-whole", &json);

    listener.kill().unwrap();
    listener.wait().unwrap();
    let stored: Vec<_> = std::fs::read_dir(&folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    let read_back = std::fs::read_to_string(&stored[0]).unwrap();
    std::fs::remove_dir_all(&folder).unwrap();
    assert_eq!(stored.len(), 1);
    assert_eq!(read_back, json);
    assert!(answer.contains("\r\n\r\nstored as "));
    assert!(
        stored[0]
            .to_string_lossy()
            .ends_with("-run-7-itself-whole.json")
    );
}

fn test_folder(name: &str) -> String {
    format!(
        "{}/notebook-measuring-build-{}-{name}",
        env!("CARGO_TARGET_TMPDIR"),
        std::process::id()
    )
}

fn hold(records: &FrameRecords, folder_name: &str, budgets: [&str; 2]) -> Output {
    let folder = test_folder(folder_name);
    std::fs::create_dir_all(&folder).unwrap();
    let whole = format!("{folder}/whole.json");
    std::fs::write(&whole, post(records, PostScope::Whole)).unwrap();
    let held = Command::new("python3")
        .args([LISTENER, "hold", &whole, budgets[0], budgets[1]])
        .output()
        .unwrap();
    std::fs::remove_dir_all(&folder).unwrap();
    held
}

#[test]
fn the_listener_of_the_tools_holds_a_whole_post_to_the_simulator_s_budgets() {
    let clock = Clock::new();
    let records = clock.records();
    records.begin_section("scrolling the notebook view", SectionKind::App);
    refreshes_with_a_frame_each(&records, &[1.000, 1.016, 1.032]);
    records.note_tick(1.048, 1.064);
    records.frame_wanted();
    records.keep_section();
    records.frames_finished(&[4, 6, 12].map(Duration::from_millis), 0);

    let within = hold(
        &records,
        "measuring-within",
        [
            "simulator-frame-drawing=95/100/12.5",
            "simulator-refreshes-without-a-frame=25/100",
        ],
    );
    let over = hold(
        &records,
        "measuring-over",
        [
            "simulator-frame-drawing=95/100/8",
            "simulator-refreshes-without-a-frame=1/100",
        ],
    );

    assert_eq!(
        String::from_utf8_lossy(&within.stdout),
        "simulator-frame-drawing: 95 in 100 of 3 frames within 12.000 ms, within 12.5 ms\n\
         simulator-refreshes-without-a-frame: 1 of 4 refreshes that wanted a frame got none, within 25 in 100\n"
    );
    assert!(within.status.success());
    assert_eq!(
        String::from_utf8_lossy(&over.stdout),
        "simulator-frame-drawing: 95 in 100 of 3 frames within 12.000 ms, over 8 ms\n\
         simulator-refreshes-without-a-frame: 1 of 4 refreshes that wanted a frame got none, over 1 in 100\n"
    );
    assert!(!over.status.success());
}

#[test]
fn the_listener_of_the_tools_holds_a_post_whose_frames_were_lost_or_unreported_as_over_its_budget()
{
    let clock = Clock::new();
    let records = clock.records();
    records.begin_section("scrolling the notebook view", SectionKind::App);
    refreshes_with_a_frame_each(&records, &[1.000, 1.016, 1.032]);
    records.keep_section();
    records.frames_finished(&[Duration::from_millis(4)], 1);

    let held = hold(
        &records,
        "measuring-lost",
        [
            "simulator-frame-drawing=95/100/12.5",
            "simulator-refreshes-without-a-frame=25/100",
        ],
    );

    assert_eq!(String::from_utf8_lossy(&held.stderr), "");
    assert_eq!(
        String::from_utf8_lossy(&held.stdout),
        "simulator-frame-drawing: 95 in 100 of 3 frames lost or never reported by the graphics card, over 12.5 ms\n\
         simulator-refreshes-without-a-frame: 0 of 3 refreshes that wanted a frame got none, within 25 in 100\n"
    );
    assert!(!held.status.success());
}

#[cfg(feature = "layer-switches")]
#[test]
fn a_launch_with_an_argument_that_is_no_switch_of_frame_layers_is_refused() {
    let refusal_of = |arguments: &[&str]| {
        notebook_measuring_build::LaunchLayerSwitches::among(
            arguments.iter().map(Into::into).collect(),
        )
        .err()
    };

    assert_eq!(refusal_of(&["--layers-on", "panes"]), None);
    assert_eq!(
        refusal_of(&["--layers-on", "panes", "library.sqlite"]),
        Some(format!(
            "it takes only the switches {}, not --layers-on panes library.sqlite",
            "[--layers-off <kind>[,<kind>...]] [--layers-on <kind>[,<kind>...]] [--straight-through] [--band-length \
             <points>]"
        ))
    );
}
