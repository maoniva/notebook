use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use host_ios::measuring::{
    FRAMES_OF_EACH_PART, FrameTimes, HandStep, LinkRates, Part, SectionKind, Step, TestMode,
    TypedKey, begin_section, end_section, fill_drawing_times, frame_budget_measurements,
    frames_in_section, json_of_post, json_string, kept_frame_shown, note_cause, note_event_time,
    note_finished_frames, note_frame, note_frame_unchanged, note_frame_wanted, note_layout_pass,
    note_program_started, note_tick, note_touch, post_json, self_driving_steps, sliding_shift,
    text_of_summaries, typed_keys,
};

const fn presented(app_part_ms: u64) -> FrameTimes {
    FrameTimes {
        app_part: Duration::from_millis(app_part_ms),
        drawing_on_main_thread: Duration::from_micros(1500),
    }
}

#[test]
fn a_section_holds_its_ticks_and_touches_and_only_the_frames_presented() {
    begin_section("pan to the notes sidebar", SectionKind::App);
    note_tick(10.0, 10.016);
    note_touch(10.001);
    note_cause("touch");
    note_event_time(Duration::from_micros(250));
    note_frame(presented(2), true);
    note_layout_pass(Duration::from_millis(3));
    note_frame(presented(2), false);
    assert_eq!(frames_in_section(), 1);

    let section = end_section().unwrap();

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
    assert!(end_section().is_none());
}

#[test]
fn each_tick_says_whether_a_frame_was_wanted_and_whether_one_was_presented() {
    begin_section("by hand: scrolling the notebook view", SectionKind::ByHand);
    note_tick(1.000, 1.016);
    note_tick(1.016, 1.032);
    note_frame_wanted();
    note_frame(presented(1), true);
    note_tick(1.032, 1.048);
    note_frame_wanted();
    note_frame(presented(1), false);
    note_tick(1.048, 1.064);
    note_frame_wanted();
    note_frame_unchanged();
    note_tick(1.096, 1.112);
    let section = end_section().unwrap();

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
    begin_section("scrolling the notebook view", SectionKind::App);
    note_frame(presented(1), true);
    note_frame(presented(1), true);
    note_frame(presented(1), true);
    let mut sections = [end_section().unwrap()];

    note_finished_frames([Duration::from_millis(4)], 0);
    fill_drawing_times(&mut sections);
    assert_eq!(sections[0].frames[0].drawing_ms, Some(4.0));
    assert_eq!(sections[0].frames[1].drawing_ms, None);

    note_finished_frames([Duration::from_millis(6)], 1);
    fill_drawing_times(&mut sections);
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
    note_frame(presented(1), true);
    begin_section("typing", SectionKind::App);
    note_frame(presented(1), true);
    let mut sections = [end_section().unwrap()];

    note_finished_frames([Duration::from_millis(9), Duration::from_millis(3)], 0);
    fill_drawing_times(&mut sections);

    assert_eq!(sections[0].frames[0].drawing_ms, Some(3.0));
}

#[test]
fn the_frame_budgets_are_measured_over_the_app_s_sections_alone() {
    begin_section("pan to the notes sidebar", SectionKind::App);
    for (at, drawing_ms) in [(1.000, 2), (1.016, 3), (1.032, 5)] {
        note_tick(at, at + 0.016);
        note_frame_wanted();
        note_frame(presented(drawing_ms), true);
    }
    note_tick(1.048, 1.064);
    note_frame_wanted();
    let pan = end_section().unwrap();
    begin_section("Skia: full redraw of the app area", SectionKind::TestDraw);
    note_tick(2.0, 2.016);
    note_frame_wanted();
    note_frame(presented(1), true);
    let test_draw = end_section().unwrap();
    let mut sections = [pan, test_draw];
    note_finished_frames([2, 3, 5, 40].map(Duration::from_millis), 0);
    fill_drawing_times(&mut sections);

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
    note_program_started(
        Instant::now()
            .checked_sub(Duration::from_millis(300))
            .unwrap(),
    );
    note_frame(presented(1), false);
    note_frame(presented(1), true);
    note_frame(presented(1), true);

    let json = json_of_post(&[], &[], &[], 16.667);

    let cold_open: f64 = json
        .split("\"milliseconds from the program starting to its first frame presented\":")
        .nth(1)
        .and_then(|rest| rest.split([',', '}']).next())
        .unwrap()
        .parse()
        .unwrap();
    assert!((300.0..1300.0).contains(&cold_open), "{cold_open}");
}

#[test]
fn a_post_is_json_with_every_frame_and_a_summary_of_each_section() {
    begin_section("by \"hand\"", SectionKind::ByHand);
    note_cause("scroll");
    note_frame(presented(2), true);
    let section = end_section().unwrap();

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
fn a_test_mode_shows_one_part_at_a_time_or_slides_the_three_steadily() {
    assert_eq!(kept_frame_shown(0, 3), 0);
    assert_eq!(kept_frame_shown(FRAMES_OF_EACH_PART - 1, 3), 0);
    assert_eq!(kept_frame_shown(FRAMES_OF_EACH_PART, 3), 1);
    assert_eq!(kept_frame_shown(3 * FRAMES_OF_EACH_PART, 3), 0);
    assert_eq!(kept_frame_shown(7, 0), 0);
    assert_eq!(sliding_shift(0.0), -1.0);
    assert!((sliding_shift(1.25) - 0.0).abs() < 1e-9);
    assert!((sliding_shift(2.5) - 1.0).abs() < 1e-9);
    assert!((sliding_shift(5.0) + 1.0).abs() < 1e-9);
    assert!(TestMode::Compose.slides() && !TestMode::Redraw.slides());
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
fn the_pass_that_drives_itself_measures_the_app_then_skia_s_test_draws() {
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
    assert!(has(|step| matches!(step, Step::ScrollMainView(_))));
    assert!(has(|step| matches!(step, Step::ScrollNoteList(_))));
    assert!(has(|step| matches!(step, Step::Type(_))));
    for mode in [TestMode::Redraw, TestMode::Compose] {
        for waits_for_graphics_card in [false, true] {
            assert!(
                steps.contains(&Step::Draw {
                    mode,
                    frames: 300,
                    waits_for_graphics_card
                }),
                "{mode:?} waiting {waits_for_graphics_card}"
            );
        }
    }
    let kept = steps
        .iter()
        .filter(|step| matches!(step, Step::KeepFrame(_)))
        .count();
    assert_eq!(kept, 3);
    let place = |wanted: &Step| steps.iter().position(|step| step == wanted).unwrap();
    let first_test_draw = steps
        .iter()
        .position(|step| matches!(step, Step::Draw { .. }))
        .unwrap();
    let typing = steps
        .iter()
        .position(|step| matches!(step, Step::Type(_)))
        .unwrap();
    assert!(typing < first_test_draw);
    assert!(place(&Step::KeepImages) < first_test_draw);
    assert_eq!(steps[first_test_draw - 1], Step::PostSoFar);
    assert_eq!(
        steps.last(),
        Some(&Step::Footprint("at rest after the images were let go"))
    );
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
    begin_section("pan to the notes sidebar", SectionKind::App);
    note_cause("touch");
    note_frame(presented(1), true);
    let json = json_of_post(
        &[("pass", json_string("itself"))],
        &[],
        &[end_section().unwrap()],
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
    let folder = format!(
        "/var/tmp/notebook-rust/tests/{}-measuring-budgets",
        std::process::id()
    );
    std::fs::create_dir_all(&folder).unwrap();
    begin_section("scrolling the notebook view", SectionKind::App);
    for at in [1.000, 1.016, 1.032] {
        note_tick(at, at + 0.016);
        note_frame_wanted();
        note_frame(presented(1), true);
    }
    note_tick(1.048, 1.064);
    note_frame_wanted();
    let mut sections = [end_section().unwrap()];
    note_finished_frames([4, 6, 12].map(Duration::from_millis), 0);
    fill_drawing_times(&mut sections);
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
