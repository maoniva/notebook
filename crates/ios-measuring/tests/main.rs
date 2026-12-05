//! Tests of `ios-measuring` through its public interface: the records against a fixed clock, the frame watcher, the
//! plan, the posts and the tools' listener.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use drawing::DisplayList;
use geometry::{Scale, Size};
use host_contract::Frame;
use host_ios::{FrameCause, FrameWatcher};
use ios_measuring::{
    COLD_OPEN_NUMBER, FRAMES_OF_EACH_PART, FrameRecords, FrameTimes, HandStep, LinkRates, Part,
    Recorder, SectionKind, Step, TypedKey, frame_budget_measurements, json_of_post, json_string,
    kept_frame_shown, post_json, self_driving_steps, text_of_summaries, typed_keys,
};

struct Clock(Instant);

impl Clock {
    fn new() -> Self {
        Self(Instant::now())
    }

    fn at(&self, milliseconds: u64) -> Instant {
        self.0 + Duration::from_millis(milliseconds)
    }

    fn recorder(&self) -> Recorder {
        Recorder::new(self.0)
    }
}

const fn presented(app_part_ms: u64) -> FrameTimes {
    FrameTimes {
        app_part: Duration::from_millis(app_part_ms),
        drawing_on_main_thread: Duration::from_micros(1500),
    }
}

#[test]
fn a_section_holds_its_ticks_and_touches_and_only_the_frames_presented() {
    let clock = Clock::new();
    let mut recorder = clock.recorder();
    recorder.begin_section("pan to the notes sidebar", SectionKind::App, clock.at(0));
    recorder.note_tick(10.0, 10.016);
    recorder.note_touch(10.001);
    recorder.note_cause("touch");
    recorder.note_event_time(Duration::from_micros(250));
    recorder.note_frame(presented(2), true, clock.at(100));
    recorder.note_layout_pass(Duration::from_millis(3));
    recorder.note_frame(presented(2), false, clock.at(100));
    assert_eq!(recorder.frames_in_section(), 1);

    let section = recorder.end_section(clock.at(1000)).unwrap();

    assert_eq!(section.label, "pan to the notes sidebar");
    assert_eq!(section.touches_ms, [10_001.0]);
    assert_eq!(section.ticks.len(), 1);
    assert!((section.ticks[0].refresh_ms - 16.0).abs() < 0.001);
    assert!(section.ticks[0].frame_wanted && section.ticks[0].frame_presented);
    let frame = &section.frames[0];
    assert_eq!(frame.cause, "touch");
    assert_eq!(frame.events_ms, 0.25);
    assert_eq!(frame.app_part_ms, 2.0);
    assert_eq!(frame.drawing_on_main_thread_ms, 1.5);
    assert_eq!(frame.layout_pass_ms, Some(3.0));
    assert_eq!(frame.drawing_ms, None);
    assert!(recorder.end_section(clock.at(1000)).is_none());
}

#[test]
fn each_tick_says_whether_a_frame_was_wanted_and_whether_one_was_presented() {
    let clock = Clock::new();
    let mut recorder = clock.recorder();
    recorder.begin_section(
        "by hand: scrolling the notebook view",
        SectionKind::ByHand,
        clock.at(0),
    );
    recorder.note_tick(1.000, 1.016);
    recorder.note_tick(1.016, 1.032);
    recorder.note_frame_wanted();
    recorder.note_frame(presented(1), true, clock.at(100));
    recorder.note_tick(1.032, 1.048);
    recorder.note_frame_wanted();
    recorder.note_frame(presented(1), false, clock.at(100));
    recorder.note_tick(1.048, 1.064);
    recorder.note_frame_wanted();
    recorder.note_frame_unchanged();
    recorder.note_tick(1.096, 1.112);
    let section = recorder.end_section(clock.at(1000)).unwrap();

    let flags: Vec<(bool, bool)> = section
        .ticks
        .iter()
        .map(|tick| (tick.frame_wanted, tick.frame_presented))
        .collect();
    assert_eq!(
        flags,
        [
            (false, false),
            (true, true),
            (true, false),
            (false, false),
            (false, false)
        ]
    );
    let json = json_of_post(&[], &[], std::slice::from_ref(&section), 16.667);
    assert!(json.contains(
        "\"ticks\":5,\"ticks_with_a_frame_wanted_and_none_presented\":1,\
         \"ticks_with_no_frame_wanted\":3,\"refreshes_the_display_link_skipped\":2,"
    ));
    assert!(json.contains(
        "\"tick_columns\":[\"at_ms\",\"refresh_ms\",\"frame_wanted\",\"frame_presented\"]"
    ));
    assert!(json.contains("[1032.000,16.000,1,0]"));
    let text = text_of_summaries(&[], &[section], 16.667);
    assert!(text.contains("of 5 ticks 1 wanted a frame and got none, 2 refreshes skipped"));
}

#[test]
fn a_frame_gets_its_drawing_time_when_the_graphics_card_reports_it_finished() {
    let clock = Clock::new();
    let mut recorder = clock.recorder();
    recorder.begin_section("scrolling the notebook view", SectionKind::App, clock.at(0));
    recorder.note_frame(presented(1), true, clock.at(100));
    recorder.note_frame(presented(1), true, clock.at(100));
    recorder.note_frame(presented(1), true, clock.at(100));
    let mut sections = [recorder.end_section(clock.at(1000)).unwrap()];

    recorder.note_finished_frames(&[Duration::from_millis(4)], 0);
    recorder.fill_drawing_times(&mut sections);
    assert_eq!(sections[0].frames[0].drawing_ms, Some(4.0));
    assert_eq!(sections[0].frames[1].drawing_ms, None);

    recorder.note_finished_frames(&[Duration::from_millis(6)], 1);
    recorder.fill_drawing_times(&mut sections);
    let drawn: Vec<Option<f64>> = sections[0]
        .frames
        .iter()
        .map(|frame| frame.drawing_ms)
        .collect();
    assert_eq!(drawn, [Some(4.0), Some(f64::INFINITY), Some(6.0)]);
    let json = json_of_post(&[], &[], &sections, 16.667);
    assert!(json.contains(
        "\"drawing_ms\":{\"median\":6.000,\"95_in_100\":6.000,\"slowest\":6.000},\"frames_lost\":1"
    ));
}

#[test]
fn a_frame_presented_outside_any_section_still_takes_its_turn_at_the_graphics_card() {
    let clock = Clock::new();
    let mut recorder = clock.recorder();
    recorder.note_frame(presented(1), true, clock.at(100));
    recorder.begin_section("typing", SectionKind::App, clock.at(0));
    recorder.note_frame(presented(1), true, clock.at(100));
    let mut sections = [recorder.end_section(clock.at(1000)).unwrap()];

    recorder.note_finished_frames(&[Duration::from_millis(9), Duration::from_millis(3)], 0);
    recorder.fill_drawing_times(&mut sections);

    assert_eq!(sections[0].frames[0].drawing_ms, Some(3.0));
}

#[test]
fn the_frame_budgets_are_measured_over_the_app_s_sections_alone() {
    let clock = Clock::new();
    let mut recorder = clock.recorder();
    recorder.begin_section("pan to the notes sidebar", SectionKind::App, clock.at(0));
    for (at, drawing_ms) in [(1.000, 2), (1.016, 3), (1.032, 5)] {
        recorder.note_tick(at, at + 0.016);
        recorder.note_frame_wanted();
        recorder.note_frame(presented(drawing_ms), true, clock.at(100));
    }
    recorder.note_tick(1.048, 1.064);
    recorder.note_frame_wanted();
    let pan = recorder.end_section(clock.at(1000)).unwrap();
    recorder.begin_section(
        "Skia: full redraw of the app area",
        SectionKind::TestDraw,
        clock.at(0),
    );
    recorder.note_tick(2.0, 2.016);
    recorder.note_frame_wanted();
    recorder.note_frame(presented(1), true, clock.at(100));
    let test_draw = recorder.end_section(clock.at(1000)).unwrap();
    let mut sections = [pan, test_draw];
    recorder.note_finished_frames(&[2, 3, 5, 40].map(Duration::from_millis), 0);
    recorder.fill_drawing_times(&mut sections);

    let measured = frame_budget_measurements(&sections, 0.95);

    assert_eq!(measured.frames_finished, 3);
    assert_eq!(measured.frames_lost, 0);
    assert_eq!(measured.drawing_ms_at_share, 5.0);
    assert_eq!(measured.refreshes_wanting_a_frame, 4);
    assert_eq!(measured.refreshes_without_a_frame, 1);
    let json = json_of_post(&[], &[], &sections, 16.667);
    assert!(json.contains(
        "\"frame_budgets\":{\"sections\":1,\"frames_finished\":3,\"frames_lost\":0,\
         \"drawing_ms_95_in_100\":5.000,\"slowest_drawing_ms\":5.000,\"refreshes_wanting_a_frame\":4,\
         \"refreshes_without_a_frame\":1}"
    ));
}

#[test]
fn the_cold_open_is_the_time_from_the_program_starting_to_its_first_frame_presented() {
    let clock = Clock::new();
    let mut recorder = Recorder::new(clock.at(40));
    recorder.note_program_started(clock.at(0));

    recorder.note_frame(presented(1), false, clock.at(480));
    recorder.note_frame(presented(1), true, clock.at(512));
    recorder.note_frame(presented(1), true, clock.at(530));

    assert_eq!(recorder.cold_open_ms(), Some(512.0));
    let json = json_of_post(&[], &[(COLD_OPEN_NUMBER.to_owned(), 512.0)], &[], 16.667);
    assert!(json.contains(
        "\"numbers\":{\"milliseconds from the program starting to its first frame presented\":512.000}"
    ));
}

#[test]
fn a_post_is_json_with_every_frame_and_a_summary_of_each_section() {
    let clock = Clock::new();
    let mut recorder = clock.recorder();
    recorder.begin_section("by \"hand\"", SectionKind::ByHand, clock.at(0));
    recorder.note_cause("scroll");
    recorder.note_frame(presented(2), true, clock.at(100));
    let section = recorder.end_section(clock.at(1000)).unwrap();

    let json = json_of_post(
        &[("pass", json_string("by-hand"))],
        &[("footprint in megabytes, at rest".to_owned(), 81.25)],
        std::slice::from_ref(&section),
        16.667,
    );

    assert!(json.starts_with(
        "{\"pass\":\"by-hand\",\n\"numbers\":{\"footprint in megabytes, at rest\":81.250}"
    ));
    assert!(json.contains("\"label\":\"by \\\"hand\\\"\",\"kind\":\"by hand\""));
    assert!(json.contains("\"frames\":1,"));
    assert!(json.contains("\"refresh_ms\":16.667,\"refresh_is_measured\":false"));
    assert!(json.contains("\"frames_by_cause\":{\"scroll\":1}"));
    assert!(
        json.contains("\"app_part_ms\":{\"median\":2.000,\"95_in_100\":2.000,\"slowest\":2.000}")
    );
    assert!(json.contains(",\"scroll\",0.000,2.000,1.500,null,null,null,null]"));
    let text = text_of_summaries(&[], &[section], 16.667);
    assert!(text.starts_with(
        "by \"hand\": 1 frames, 0 took 2 refreshes or more of 16.7 ms; app part 2.0 ms"
    ));
}

#[test]
fn the_redraw_shows_each_kept_frame_in_turn_for_a_steady_while() {
    assert_eq!(kept_frame_shown(0, 3), 0);
    assert_eq!(kept_frame_shown(FRAMES_OF_EACH_PART - 1, 3), 0);
    assert_eq!(kept_frame_shown(FRAMES_OF_EACH_PART, 3), 1);
    assert_eq!(kept_frame_shown(3 * FRAMES_OF_EACH_PART, 3), 0);
    assert_eq!(kept_frame_shown(7, 0), 0);
    assert_eq!(HandStep::ALL.len(), 5);
    assert_eq!(
        HandStep::ALL[2].label(),
        "by hand: scrolling the notebook view"
    );
}

#[test]
fn the_typing_section_types_a_line_and_takes_it_back_out() {
    let keys = typed_keys("ab");

    assert_eq!(
        keys,
        [
            TypedKey::Letter('a'),
            TypedKey::Letter('b'),
            TypedKey::DeleteBackward,
            TypedKey::DeleteBackward
        ]
    );
}

#[test]
fn the_pass_that_drives_itself_measures_the_app_then_skia_s_test_draw() {
    let steps = self_driving_steps();
    let has = |wanted: fn(&Step) -> bool| steps.iter().any(wanted);

    assert!(has(|step| matches!(
        step,
        Step::Pan {
            to: Part::NotesSidebar,
            rates: LinkRates::Plain,
            ..
        }
    )));
    assert!(has(|step| matches!(
        step,
        Step::Pan {
            to: Part::InfoSidebar,
            rates: LinkRates::Moving,
            ..
        }
    )));
    assert!(has(|step| matches!(step, Step::ScrollNotebookView(_))));
    assert!(has(|step| matches!(step, Step::ScrollNoteList(_))));
    let kept = steps
        .iter()
        .filter(|step| matches!(step, Step::KeepFrame(_)))
        .count();
    assert_eq!(kept, 3);
    let redraw = steps
        .iter()
        .position(|step| *step == Step::Redraw(300))
        .unwrap();
    let typing = steps
        .iter()
        .position(|step| matches!(step, Step::Type(_)))
        .unwrap();
    assert!(typing < redraw);
    assert_eq!(steps[redraw + 1], Step::PostSoFar);
    assert_eq!(
        steps.last(),
        Some(&Step::Footprint("at rest after the test draw"))
    );
}

#[test]
fn a_refresh_the_display_link_skipped_while_a_frame_was_owed_counts_as_one_without_a_frame() {
    let clock = Clock::new();
    let mut recorder = clock.recorder();
    recorder.begin_section("scrolling the notebook view", SectionKind::App, clock.at(0));
    for at in [1.000, 1.016, 1.064, 1.080] {
        recorder.note_tick(at, at + 0.016);
        recorder.note_frame_wanted();
        recorder.note_frame(presented(1), true, clock.at(100));
    }
    let sections = [recorder.end_section(clock.at(1000)).unwrap()];

    let measured = frame_budget_measurements(&sections, 0.95);

    assert_eq!(measured.refreshes_wanting_a_frame, 6);
    assert_eq!(measured.refreshes_without_a_frame, 2);
}

#[test]
fn the_frame_watcher_records_the_host_s_frames_and_gives_a_frame_in_place_of_the_app_s_once() {
    let records = FrameRecords::new(Instant::now());
    let frame = Frame {
        size: Size::default(),
        scale: Scale(2.0),
        display_list: DisplayList::default(),
        paste_control: None,
        over_selection: DisplayList::default(),
    };
    records.begin_section("Skia: full redraw", SectionKind::TestDraw);

    records.draw_in_place_of_app(frame.clone());
    let given = [
        records.frame_in_place_of_app(),
        records.frame_in_place_of_app(),
    ];
    records.frame_asked(FrameCause::InPlaceOfApp);
    records.frame_drawn(presented(0), true);
    records.frame_drawn(presented(0), false);
    records.frames_finished(&[Duration::from_millis(3)], 0);
    let mut sections = [records.end_section().unwrap()];
    records.with_recorder(|recorder| recorder.fill_drawing_times(&mut sections));

    assert_eq!(given, [Some(frame), None]);
    assert_eq!(records.take_frames_not_presented(), 1);
    assert_eq!(records.take_frames_not_presented(), 0);
    assert_eq!(sections[0].frames.len(), 1);
    assert_eq!(sections[0].frames[0].cause, "test draw");
    assert_eq!(sections[0].frames[0].drawing_ms, Some(3.0));
}

#[test]
fn a_post_reaches_a_listener_over_plain_http_and_gives_its_answer() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap().to_string();
    let server = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut request = Vec::new();
        let mut buffer = [0_u8; 1024];
        while !request.ends_with(b"{\"frames\":3}") {
            let read = stream.read(&mut buffer).unwrap();
            request.extend_from_slice(&buffer[..read]);
        }
        stream
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 6\r\nConnection: close\r\n\r\nstored")
            .unwrap();
        String::from_utf8(request).unwrap()
    });

    let answer = post_json(&address, "run-1/../itself whole", "{\"frames\":3}");

    assert_eq!(answer, Ok("stored".to_owned()));
    let request = server.join().unwrap();
    assert!(request.starts_with("POST /measurements/run-1itselfwhole HTTP/1.1\r\n"));
    assert!(request.contains("Content-Length: 12\r\n"));
}

#[test]
fn a_post_to_no_listener_says_why_it_failed() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap().to_string();
    drop(listener);

    let answer = post_json(&address, "run-1", "{}");

    assert!(
        answer
            .unwrap_err()
            .starts_with("could not connect to 127.0.0.1:")
    );
}

#[test]
fn the_listener_of_the_tools_stores_a_post_as_json_that_reads_back() {
    let clock = Clock::new();
    let mut recorder = clock.recorder();
    let folder = format!(
        "/var/tmp/notebook-rust/tests/{}-measuring-listener",
        std::process::id()
    );
    let script = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tools/measuring-listener.py"
    );
    let mut listener = Command::new("python3")
        .args([script, "listen", "127.0.0.1", "0", &folder])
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
    recorder.begin_section("pan to the notes sidebar", SectionKind::App, clock.at(0));
    recorder.note_cause("touch");
    recorder.note_frame(presented(1), true, clock.at(100));
    let json = json_of_post(
        &[("pass", json_string("itself"))],
        &[],
        &[recorder.end_section(clock.at(1000)).unwrap()],
        8.333,
    );

    let answer = post_json(&address, "run-7-itself-whole", &json);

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
    assert!(answer.unwrap().starts_with("stored as "));
    assert!(
        stored[0]
            .to_string_lossy()
            .ends_with("-run-7-itself-whole.json")
    );
}

#[test]
fn the_listener_of_the_tools_holds_a_whole_post_to_the_simulator_s_budgets() {
    let clock = Clock::new();
    let mut recorder = clock.recorder();
    let folder = format!(
        "/var/tmp/notebook-rust/tests/{}-measuring-budgets",
        std::process::id()
    );
    std::fs::create_dir_all(&folder).unwrap();
    recorder.begin_section("scrolling the notebook view", SectionKind::App, clock.at(0));
    for at in [1.000, 1.016, 1.032] {
        recorder.note_tick(at, at + 0.016);
        recorder.note_frame_wanted();
        recorder.note_frame(presented(1), true, clock.at(100));
    }
    recorder.note_tick(1.048, 1.064);
    recorder.note_frame_wanted();
    let mut sections = [recorder.end_section(clock.at(1000)).unwrap()];
    recorder.note_finished_frames(&[4, 6, 12].map(Duration::from_millis), 0);
    recorder.fill_drawing_times(&mut sections);
    let post = format!("{folder}/whole.json");
    std::fs::write(&post, json_of_post(&[], &[], &sections, 16.667)).unwrap();
    let script = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tools/measuring-listener.py"
    );
    let hold = |drawing: &str, refreshes: &str| {
        Command::new("python3")
            .args([script, "hold", &post, drawing, refreshes])
            .output()
            .unwrap()
    };

    let within = hold(
        "simulator-frame-drawing=95/100/12.5",
        "simulator-refreshes-without-a-frame=25/100",
    );
    let over = hold(
        "simulator-frame-drawing=95/100/8",
        "simulator-refreshes-without-a-frame=1/100",
    );

    std::fs::remove_dir_all(&folder).unwrap();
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
fn the_listener_of_the_tools_holds_a_post_whose_frames_were_mostly_lost_as_over_its_budget() {
    let clock = Clock::new();
    let mut recorder = clock.recorder();
    let folder = format!(
        "/var/tmp/notebook-rust/tests/{}-measuring-lost",
        std::process::id()
    );
    std::fs::create_dir_all(&folder).unwrap();
    recorder.begin_section("scrolling the notebook view", SectionKind::App, clock.at(0));
    for at in [1.000, 1.016] {
        recorder.note_tick(at, at + 0.016);
        recorder.note_frame_wanted();
        recorder.note_frame(presented(1), true, clock.at(100));
    }
    let mut sections = [recorder.end_section(clock.at(1000)).unwrap()];
    recorder.note_finished_frames(&[Duration::from_millis(4)], 1);
    recorder.fill_drawing_times(&mut sections);
    let post = format!("{folder}/whole.json");
    std::fs::write(&post, json_of_post(&[], &[], &sections, 16.667)).unwrap();
    let script = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tools/measuring-listener.py"
    );

    let held = Command::new("python3")
        .args([
            script,
            "hold",
            &post,
            "simulator-frame-drawing=95/100/12.5",
            "simulator-refreshes-without-a-frame=25/100",
        ])
        .output()
        .unwrap();

    std::fs::remove_dir_all(&folder).unwrap();
    assert_eq!(String::from_utf8_lossy(&held.stderr), "");
    assert_eq!(
        String::from_utf8_lossy(&held.stdout),
        "simulator-frame-drawing: 95 in 100 of 2 frames lost to the graphics card's report, over 12.5 ms\n\
         simulator-refreshes-without-a-frame: 0 of 2 refreshes that wanted a frame got none, within 25 in 100\n"
    );
    assert!(!held.status.success());
}
