use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::process::{Command, Stdio};
use std::time::Duration;

use drawing_vello::measuring::{DrawnParts, finish_marker, new_marker, note_drawn_parts};
use host_ios::measuring::{
    FRAMES_OF_EACH_PART, HandStep, LinkRates, Part, Step, TestMode, begin_section, end_section,
    fill_graphics_card_times, frames_in_section, json_of_post, json_string, kept_frame_shown,
    note_cause, note_event_time, note_frame, note_frame_unchanged, note_frame_wanted,
    note_layout_pass, note_tick, note_touch, post_json, self_driving_steps, sliding_shift,
    text_of_summaries,
};

#[test]
fn a_section_holds_its_ticks_and_touches_and_only_the_frames_presented() {
    begin_section("pan to the notes sidebar");
    note_tick(10.0, 10.016);
    note_touch(10.001);
    note_cause("touch");
    note_event_time(Duration::from_micros(250));
    note_frame(Duration::from_micros(500), true);
    note_layout_pass(Duration::from_millis(3));
    note_frame(Duration::from_micros(500), false);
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
    assert_eq!(frame.display_list_ms, 0.5);
    assert_eq!(frame.layout_pass_ms, Some(3.0));
    assert_eq!(frame.layers, 0);
    assert!(end_section().is_none());
}

#[test]
fn a_post_is_json_with_every_frame_and_a_summary_of_each_section() {
    begin_section("by \"hand\"");
    note_cause("scroll");
    note_frame(Duration::from_millis(2), true);
    let section = end_section().unwrap();

    let json = json_of_post(
        &[("pass", json_string("by-hand"))],
        &[("footprint in megabytes, at rest".to_owned(), 81.25)],
        &[section.clone()],
        16.667,
    );

    assert!(json.starts_with(
        "{\"pass\":\"by-hand\",\n\"numbers\":{\"footprint in megabytes, at rest\":81.250}"
    ));
    assert!(json.contains("\"label\":\"by \\\"hand\\\"\""));
    assert!(json.contains("\"frames\":1,"));
    assert!(json.contains("\"refresh_ms\":16.667,\"refresh_is_measured\":false"));
    assert!(json.contains("\"frames_by_cause\":{\"scroll\":1}"));
    assert!(
        json.contains(
            "\"display_list_ms\":{\"median\":2.000,\"95_in_100\":2.000,\"slowest\":2.000}"
        )
    );
    assert!(
        json.contains(
            ",\"scroll\",0.000,2.000,0.000,0.000,0.000,0.000,null,0,null,null,null,null,null]"
        )
    );
    let text = text_of_summaries(&[], &[section], 16.667);
    assert!(text.starts_with(
        "by \"hand\": 1 frames, 0 took 2 refreshes or more of 16.7 ms; drawing 2.0 ms"
    ));
}

#[test]
fn each_tick_says_whether_a_frame_was_wanted_and_whether_one_was_presented() {
    begin_section("by hand: scrolling the notebook view");
    note_tick(1.000, 1.016);
    note_tick(1.016, 1.032);
    note_frame_wanted();
    note_frame(Duration::from_millis(1), true);
    note_tick(1.032, 1.048);
    note_frame_wanted();
    note_frame(Duration::from_millis(1), false);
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
    let json = json_of_post(&[], &[], &[section.clone()], 16.667);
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
fn a_frame_gets_the_graphics_cards_time_once_every_marker_of_its_layers_has_finished() {
    let (first, second) = (new_marker(), new_marker());
    begin_section("pan to the notes sidebar");
    for marker in [first, second] {
        note_drawn_parts(DrawnParts {
            marker: Some(marker),
            ..DrawnParts::default()
        });
    }
    note_frame(Duration::from_millis(1), true);
    let mut sections = [end_section().unwrap()];

    finish_marker(first, Duration::from_millis(4));
    fill_graphics_card_times(&mut sections);
    assert_eq!(sections[0].frames[0].graphics_card_ms, None);

    finish_marker(second, Duration::from_millis(6));
    fill_graphics_card_times(&mut sections);
    assert_eq!(sections[0].frames[0].graphics_card_ms, Some(6.0));
    assert_eq!(sections[0].frames[0].layers, 2);
    let json = json_of_post(&[], &[], &sections, 16.667);
    assert!(json.contains(
        "\"graphics_card_finished_after_submit_ms\":{\"median\":6.000,\"95_in_100\":6.000,\"slowest\":6.000}"
    ));
    assert!(json.contains(",null,null,6.000,null]"));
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
    let step = (sliding_shift(1.0 + 1.0 / 60.0) - sliding_shift(1.0)).abs();
    assert!(
        step < 0.014,
        "the parts move {step} of a width in one refresh"
    );
    assert!(TestMode::SkiaCompose.slides() && !TestMode::SkiaRedraw.slides());
    assert_eq!(HandStep::ALL.len(), 4);
    assert_eq!(
        HandStep::ALL[2].label(),
        "by hand: scrolling the notebook view"
    );
}

#[test]
fn the_pass_that_drives_itself_measures_each_thing_asked_for_and_posts_as_it_goes() {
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
    assert!(has(|step| matches!(step, Step::ScrollNotebook(_))));
    assert!(has(|step| matches!(step, Step::ScrollNoteList(_))));
    for mode in [
        TestMode::Redraw,
        TestMode::Compose,
        TestMode::PlainCompose,
        TestMode::SkiaRedraw,
        TestMode::SkiaCompose,
    ] {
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
    assert!(steps.contains(&Step::Draw {
        mode: TestMode::PlatformLayers,
        frames: 300,
        waits_for_graphics_card: false
    }));
    assert!(has(|step| matches!(
        step,
        Step::Pan {
            to: Part::InfoSidebar,
            from_fraction,
            to_fraction,
            ..
        } if (from_fraction - to_fraction).abs() < 0.5
    )));
    for count in [6, 9] {
        assert!(steps.contains(&Step::HoldTextures(count)));
    }
    let kept = steps
        .iter()
        .filter(|step| matches!(step, Step::KeepFrame(_)))
        .count();
    assert_eq!(kept, 3);
    let place = |wanted: Step| steps.iter().position(|step| *step == wanted).unwrap();
    let first_skia = place(Step::StartSkia);
    let first_round_ends = place(Step::Draw {
        mode: TestMode::Compose,
        frames: 300,
        waits_for_graphics_card: true,
    });
    assert!(first_round_ends < place(Step::DrawPlatformLayers));
    assert!(place(Step::DrawPlatformLayers) < first_skia);
    assert_eq!(steps[first_skia - 2], Step::PostSoFar);
    assert!(matches!(steps[first_skia - 1], Step::Rest(_)));
    assert!(first_skia < place(Step::EndSkia));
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
        "/../../tools/iphone-measuring-listener.py"
    );
    let mut listener = Command::new("python3")
        .args([script, "127.0.0.1", "0", &folder])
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
    begin_section("pan to the notes sidebar");
    note_cause("touch");
    note_frame(Duration::from_millis(1), true);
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
    let parsed = Command::new("python3")
        .args(["-c", "import json, sys; post = json.load(open(sys.argv[1])); \
                      print(post['pass'], post['sections'][0]['label'], len(post['sections'][0]['frames']))"])
        .arg(&stored[0])
        .output()
        .unwrap();
    std::fs::remove_dir_all(&folder).unwrap();
    assert_eq!(stored.len(), 1);
    assert_eq!(read_back, json);
    assert!(answer.unwrap().starts_with("stored as "));
    assert!(
        stored[0]
            .to_string_lossy()
            .ends_with("-run-7-itself-whole.json")
    );
    assert_eq!(
        String::from_utf8_lossy(&parsed.stdout),
        "itself pan to the notes sidebar 1\n"
    );
}
