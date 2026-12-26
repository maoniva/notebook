use std::fmt::Write as _;

pub struct ScenarioRun {
    pub drawing_95_in_100: f64,
    pub slowest_drawing: f64,
    pub bytes_kept: Option<u64>,
    pub bytes_kept_before_the_measured_frames: Option<u64>,
}

pub const fn scenario_run(drawing_95_in_100: f64, bytes_kept: Option<u64>) -> ScenarioRun {
    ScenarioRun {
        drawing_95_in_100,
        slowest_drawing: drawing_95_in_100,
        bytes_kept,
        bytes_kept_before_the_measured_frames: None,
    }
}

pub fn scenario_log(switches: &str, run: &ScenarioRun) -> String {
    format!("scenario run: switches=\"{switches}\"\n") + &scenario_frames_log(run)
}

pub fn scenario_frames_log(run: &ScenarioRun) -> String {
    let mut log = String::new();
    let mut frame = |number: u32, unix_ms: f64, draw_ms: f64, bytes_kept: Option<u64>| {
        writeln!(
            log,
            "frame {number} presented: since_start_ms={0:.3} unix_ms={unix_ms:.3} app_ms=1.000 draw_ms={draw_ms:.3} \
             software_driver=false",
            unix_ms - 1000.0
        )
        .unwrap();
        if let Some(bytes) = bytes_kept {
            writeln!(
                log,
                "frame {number} kept images: drawn_again=0 drawn_ahead=0 only_composed=3 bytes_kept={bytes}"
            )
            .unwrap();
        }
    };
    frame(1, 1000.0, 90.0, run.bytes_kept_before_the_measured_frames);
    for number in 0..100 {
        let draw_ms = match number {
            0..94 => 0.5,
            94..99 => run.drawing_95_in_100,
            _ => run.slowest_drawing,
        };
        frame(
            number + 2,
            f64::from(number).mul_add(100.0, 2100.0),
            draw_ms,
            run.bytes_kept
                .map(|bytes| if number == 50 { bytes } else { 1000 }),
        );
    }
    frame(102, 13_000.0, 90.0, Some(99_000_000));
    let started = "scenario started: since_start_ms=1000.000 unix_ms=2000.000\n";
    let stopped = "scenario stopped: since_start_ms=11500.000 unix_ms=12500.000\n";
    log + started + stopped
}

pub fn with_too_few_frames(log: &str) -> String {
    log.split_inclusive('\n')
        .filter(|line| !line.starts_with("frame 5"))
        .collect()
}
