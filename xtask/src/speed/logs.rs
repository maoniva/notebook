use std::path::{Path, PathBuf};

/// The line the measuring writes into a log just before it starts the program, with the wall clock.
pub const LAUNCH_STARTED: &str = "launch started";

/// One frame the program presented, from its frame log, in milliseconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PresentedFrame {
    /// The wall clock when it was presented, to compare with a line another program wrote.
    pub presented_at: f64,
    /// The time since the program started when it was presented, on the program's monotonic clock, to compare with
    /// another moment of the same program.
    pub presented_since_start: f64,
    /// The app's part: handling the frame, with any wait for storage, layout and the display list.
    pub app: f64,
    /// Drawing the display list on the graphics card and presenting it to the window.
    pub drawing: f64,
    /// From the start of that drawing to the graphics card finishing it, where a host logs it, as the Mac's does in a
    /// line `frame finished` for each frame presented, in order. Its `drawing` ends before the graphics card does.
    pub drawing_to_finished: Option<f64>,
    /// The bytes the renderer keeps of its layers after the frame, or none when it keeps nothing.
    pub bytes_kept: Option<f64>,
    /// Whether the software driver drew it in place of the graphics card.
    pub on_software_driver: bool,
}

impl PresentedFrame {
    /// The whole time the frame took, to its presenting.
    pub fn whole_frame(&self) -> f64 {
        self.app + self.drawing
    }

    /// Its drawing, the main thread and the graphics card together, as far as the host logs it.
    pub fn whole_drawing(&self) -> f64 {
        self.drawing_to_finished.unwrap_or(self.drawing)
    }

    /// The wall clock when the frame started.
    pub fn started_at(&self) -> f64 {
        self.presented_at - self.whole_frame()
    }

    /// The time since the program started when the frame started.
    pub fn started_since_start(&self) -> f64 {
        self.presented_since_start - self.whole_frame()
    }
}

/// A stretch of a run on the wall clock, in milliseconds, between two lines the measuring wrote, such as typing
/// started and typing stopped.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WallClockStretch {
    started: f64,
    stopped: f64,
}

impl WallClockStretch {
    /// The stretch from the first line for `started` to the first line for `stopped`.
    pub fn between(log: &Log, started: &str, stopped: &str) -> Result<Self, String> {
        Ok(Self {
            started: log.value(started, WALL_CLOCK)?,
            stopped: log.value(stopped, WALL_CLOCK)?,
        })
    }

    /// Whether `moment` is in the stretch, from its start up to and not with its stop, as for a key pressed in it.
    pub fn holds(&self, moment: f64) -> bool {
        moment >= self.started && moment < self.stopped
    }

    /// Whether `moment` is in the stretch, from its start up to and with its stop, as for a line written for a key
    /// pressed in it.
    pub fn holds_with_its_stop(&self, moment: f64) -> bool {
        moment >= self.started && !self.stopped_before(moment)
    }

    /// Whether the stretch stopped before `moment`, as for a frame presented after it, whatever the start: the wall
    /// clock can step back between a key and its frame.
    pub fn stopped_before(&self, moment: f64) -> bool {
        moment > self.stopped
    }
}

/// The name of a line's moment on the wall clock, in milliseconds since the Unix epoch.
pub const WALL_CLOCK: &str = "unix_ms";
/// The name of a line's moment on the program's monotonic clock, in milliseconds since it started.
pub const SINCE_START: &str = "since_start_ms";
/// The name of the line for a frame the graphics card finished, on a host that logs it.
pub const FRAME_FINISHED: &str = "frame finished";
/// The name of the line for frames whose finishing the graphics card never reported.
pub const FRAMES_LOST: &str = "frames lost";
const PARTS_LINE_OWN_FIELDS: [&str; 2] = [SINCE_START, WALL_CLOCK];

/// One part on a parts line.
#[derive(Clone, Debug, PartialEq)]
pub struct TimedPart {
    /// The part's name.
    pub name: String,
    /// The name of the part it ran directly inside, when there is one.
    pub parent: Option<String>,
    /// Its time in milliseconds.
    pub took: f64,
}

/// One `frame N parts` line of a frame log, in the format of `FrameLog::frame_parts_timed` in `host-shared`.
#[derive(Clone, Debug, PartialEq)]
pub struct PartsLine {
    /// The wall clock when the line was written.
    pub written_at: f64,
    /// Each part, in the order written, which is the order they started.
    pub parts: Vec<TimedPart>,
}

/// A log of one run of a program, as lines of `<moment>: <name>=<number> ...`.
pub struct Log {
    path: PathBuf,
    text: String,
}

impl Log {
    /// Reads the log at `path`.
    pub fn read(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path)
            .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
        Ok(Self {
            path: path.to_owned(),
            text,
        })
    }

    /// Where the log was read from.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The value named `name` on the first line for `moment`.
    pub fn value(&self, moment: &str, name: &str) -> Result<f64, String> {
        let prefix = format!("{moment}: ");
        let line = self
            .text
            .lines()
            .find_map(|line| line.strip_prefix(&prefix))
            .ok_or_else(|| format!("{} has no line \"{moment}\"", self.path.display()))?;
        self.value_in(line, name)
    }

    /// Every line for `moment`, as the values named in `names`, in order.
    pub fn values_of_every(&self, moment: &str, names: &[&str]) -> Result<Vec<Vec<f64>>, String> {
        let prefix = format!("{moment}: ");
        self.text
            .lines()
            .filter_map(|line| line.strip_prefix(&prefix))
            .map(|line| names.iter().map(|name| self.value_in(line, name)).collect())
            .collect()
    }

    /// Whether a line is for `moment`.
    pub fn has(&self, moment: &str) -> bool {
        let prefix = format!("{moment}: ");
        self.text.lines().any(|line| line.starts_with(&prefix))
    }

    /// The quoted text named `name` on every line for `moment` that follows the first line for `after`, in order,
    /// or none when no line is for `after`.
    pub fn quoted_after(&self, after: &str, moment: &str, name: &str) -> Vec<String> {
        let (after, prefix, quoted) = (
            format!("{after}: "),
            format!("{moment}: "),
            format!("{name}=\""),
        );
        self.text
            .lines()
            .skip_while(|line| !line.starts_with(&after))
            .filter_map(|line| line.strip_prefix(&prefix))
            .filter_map(|line| {
                let start = line.find(&quoted)? + quoted.len();
                let length = line[start..].find('"')?;
                Some(line[start..start + length].to_owned())
            })
            .collect()
    }

    /// Every frame presented, in order.
    pub fn presented_frames(&self) -> Result<Vec<PresentedFrame>, String> {
        let mut frames: Vec<PresentedFrame> = Vec::new();
        for (line_kind, values) in self.text.lines().filter_map(frame_line) {
            match (line_kind, frames.last_mut()) {
                ("presented", _) => frames.push(PresentedFrame {
                    presented_at: self.value_in(values, WALL_CLOCK)?,
                    presented_since_start: self.value_in(values, SINCE_START)?,
                    app: self.value_in(values, "app_ms")?,
                    drawing: self.value_in(values, "draw_ms")?,
                    drawing_to_finished: None,
                    bytes_kept: None,
                    on_software_driver: values.contains(" software_driver=true"),
                }),
                ("kept images", Some(frame)) => {
                    frame.bytes_kept = Some(self.value_in(values, "bytes_kept")?);
                }
                _ => {}
            }
        }
        let finished = self.values_of_every(FRAME_FINISHED, &["drawing_ms"])?;
        for (frame, drawing) in frames.iter_mut().zip(finished.iter().flatten()) {
            frame.drawing_to_finished = Some(*drawing);
        }
        Ok(frames)
    }

    /// Every `frame N parts` line, in order.
    pub fn parts_lines(&self) -> Result<Vec<PartsLine>, String> {
        self.values_of_every_frame("parts")
            .map(|values| {
                let parts = values
                    .split_whitespace()
                    .filter(|pair| {
                        !PARTS_LINE_OWN_FIELDS
                            .iter()
                            .any(|field| value_named(pair, field).is_some())
                    })
                    .map(|pair| {
                        timed_part(pair).ok_or_else(|| {
                            format!(
                                "{} has a parts line with a part not as <place>_ms=<number>: {values}",
                                self.path.display()
                            )
                        })
                    })
                    .collect::<Result<_, String>>()?;
                Ok(PartsLine {
                    written_at: self.value_in(values, WALL_CLOCK)?,
                    parts,
                })
            })
            .collect()
    }

    fn values_of_every_frame<'log>(
        &'log self,
        line_kind: &'log str,
    ) -> impl Iterator<Item = &'log str> {
        self.text
            .lines()
            .filter_map(frame_line)
            .filter(move |(kind, _)| *kind == line_kind)
            .map(|(_, values)| values)
    }

    fn value_in(&self, values: &str, name: &str) -> Result<f64, String> {
        values
            .split_whitespace()
            .find_map(|pair| value_named(pair, name))
            .and_then(|number| number.parse().ok())
            .ok_or_else(|| {
                format!(
                    "{} has a line without a number for {name}: {values}",
                    self.path.display()
                )
            })
    }
}

fn frame_line(line: &str) -> Option<(&str, &str)> {
    let (moment, values) = line.split_once(": ")?;
    let (number, line_kind) = moment.strip_prefix("frame ")?.split_once(' ')?;
    number.parse::<u64>().ok().map(|_| (line_kind, values))
}

fn value_named<'pair>(pair: &'pair str, name: &str) -> Option<&'pair str> {
    pair.strip_prefix(name)?.strip_prefix('=')
}

fn timed_part(pair: &str) -> Option<TimedPart> {
    let (place, took) = pair.split_once("_ms=")?;
    let (parent, name) = place
        .split_once('/')
        .map_or((None, place), |(parent, name)| {
            (Some(parent.to_owned()), name)
        });
    Some(TimedPart {
        name: name.to_owned(),
        parent,
        took: took.parse().ok()?,
    })
}

/// The logs in `folder` whose names start with `prefix`, in the order of their names.
pub fn logs_starting(folder: &Path, prefix: &str) -> Result<Vec<Log>, String> {
    let entries = std::fs::read_dir(folder)
        .map_err(|error| format!("cannot read {}: {error}", folder.display()))?;
    let mut paths: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with(prefix))
                && path.extension().is_some_and(|extension| extension == "log")
        })
        .collect();
    paths.sort();
    paths.iter().map(|path| Log::read(path)).collect()
}
