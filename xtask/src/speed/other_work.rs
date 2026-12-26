use std::fmt::Write as _;
use std::fs;
use std::path::Path;
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

const BETWEEN_READINGS: Duration = Duration::from_secs(1);
const PROCESSORS_THAT_DISTURB: f64 = 2.0;

const LOG: &str = "other-work.log";
const LINE_START: &str = "other work: processors=";

/// Watches how many processors work outside this run takes, which a quiet lease does not hold back when it was not
/// started through `livetree`.
pub struct OtherWork {
    stop: Sender<()>,
    watcher: JoinHandle<String>,
}

impl OtherWork {
    pub fn watch() -> Self {
        let (stop, stopped) = mpsc::channel();
        let watcher = thread::spawn(move || {
            let mut log = String::new();
            let mut before = Reading::now();
            while stopped.recv_timeout(BETWEEN_READINGS) == Err(RecvTimeoutError::Timeout) {
                let after = Reading::now();
                if let (Some(before), Some(after)) = (&before, &after) {
                    let processors = after.processors_of_others_since(before);
                    writeln!(log, "{LINE_START}{processors:.1}").unwrap_or_default();
                }
                before = after;
            }
            log
        });
        Self { stop, watcher }
    }

    /// Writes what other work took in each second, beside the logs of the measurement taken meanwhile.
    pub fn end(self, folder: &Path) -> Result<(), String> {
        drop(self.stop);
        let log = self.watcher.join().unwrap_or_default();
        fs::write(folder.join(LOG), log).map_err(|error| format!("cannot write {LOG}: {error}"))
    }
}

/// What to say beside a measurement's times, or nothing when its logs show that other work left them alone.
pub fn disturbance(folder: &Path) -> Option<String> {
    let log = fs::read_to_string(folder.join(LOG)).ok()?;
    let each_second: Vec<f64> = log
        .lines()
        .filter_map(|line| line.strip_prefix(LINE_START)?.parse().ok())
        .collect();
    let disturbed = each_second
        .iter()
        .filter(|processors| **processors >= PROCESSORS_THAT_DISTURB);
    let seconds = disturbed.clone().count();
    let most = disturbed.copied().fold(0.0, f64::max);
    (seconds > 0).then(|| {
        format!(
            "Other work on the machine took up to {most:.1} processors, and {PROCESSORS_THAT_DISTURB:.0} or more in \
             {seconds} of the {} seconds this was measured, so a slow time here may be its doing: measure again.",
            each_second.len()
        )
    })
}

/// How much the machine and this run had worked by one moment.
struct Reading {
    at: Instant,
    /// The first line of `/proc/stat`, and the number of processors it sums.
    machine: String,
    processors: f64,
    /// The `cpu.stat` of this run's control group.
    this_run: String,
}

impl Reading {
    fn now() -> Option<Self> {
        let machine = fs::read_to_string("/proc/stat").ok()?;
        let group = fs::read_to_string("/proc/self/cgroup").ok()?;
        let group = group.trim().strip_prefix("0::/")?;
        let processors = machine
            .lines()
            .skip(1)
            .filter(|line| line.starts_with("cpu"));
        Some(Self {
            at: Instant::now(),
            processors: f64::from(u32::try_from(processors.count()).ok()?),
            this_run: fs::read_to_string(Path::new("/sys/fs/cgroup").join(group).join("cpu.stat"))
                .ok()?,
            machine,
        })
    }

    /// The processors other work took on average between an earlier reading and this one.
    fn processors_of_others_since(&self, earlier: &Self) -> f64 {
        let (busy, all) = self.ticks();
        let (busy_before, all_before) = earlier.ticks();
        let taken = (busy - busy_before) / (all - all_before).max(1.0) * self.processors;
        let seconds = self.at.duration_since(earlier.at).as_secs_f64();
        let own = (self.own_seconds() - earlier.own_seconds()) / seconds;
        (taken - own).max(0.0)
    }

    fn ticks(&self) -> (f64, f64) {
        let fields: Vec<f64> = self
            .machine
            .lines()
            .next()
            .unwrap_or_default()
            .split_whitespace()
            .skip(1)
            .take(8)
            .filter_map(|field| field.parse().ok())
            .collect();
        let all: f64 = fields.iter().sum();
        let idle: f64 = fields.iter().skip(3).take(2).sum();
        (all - idle, all)
    }

    fn own_seconds(&self) -> f64 {
        self.this_run
            .lines()
            .find_map(|line| line.strip_prefix("usage_usec "))
            .and_then(|microseconds| microseconds.parse::<f64>().ok())
            .unwrap_or_default()
            / 1_000_000.0
    }
}
