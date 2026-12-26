use std::io::{BufRead, BufReader, Write};
use std::process::{Child, Command, Stdio};

use super::measuring::run_to_end;

/// A `livetree` quiet lease, which keeps every agent's heavy and medium jobs off the machine while it is held, with
/// the processor's clock held steady for as long.
pub struct QuietLease {
    released: bool,
    _steady_clock: SteadyClock,
}

impl QuietLease {
    /// Waits for the lease and takes it, for this process, then holds the clock steady.
    pub fn acquire() -> Result<Self, String> {
        run_to_end(
            Command::new("livetree")
                .args(["quiet", "acquire", "--pid", &std::process::id().to_string()])
                .stdout(Stdio::null()),
        )?;
        match SteadyClock::hold() {
            Ok(steady_clock) => Ok(Self {
                released: false,
                _steady_clock: steady_clock,
            }),
            Err(why) => {
                give_back_quiet_lease()?;
                Err(why)
            }
        }
    }

    /// Gives the lease back.
    pub fn release(mut self) -> Result<(), String> {
        self.released = true;
        give_back_quiet_lease()
    }
}

impl Drop for QuietLease {
    fn drop(&mut self) {
        if !self.released {
            give_back_quiet_lease().unwrap_or_else(|message| eprintln!("{message}"));
        }
    }
}

fn give_back_quiet_lease() -> Result<(), String> {
    run_to_end(
        Command::new("livetree")
            .args(["quiet", "release", "--pid", &std::process::id().to_string()])
            .stdout(Stdio::null()),
    )
}

/// The `performance` profile of `power-profiles-daemon`, held so that a frame's work after an idle moment is timed at
/// the speed of the work and not of a processor still clocking up.
///
/// The daemon holds it for `powerprofilesctl launch`, which runs `cat` on a pipe from this process: when this process
/// ends, however it ends, the pipe closes, `cat` ends and the daemon goes back to the profile chosen before.
struct SteadyClock {
    holder: Child,
}

impl SteadyClock {
    fn hold() -> Result<Self, String> {
        let holder = Command::new("powerprofilesctl")
            .args(["launch", "--profile", "performance"])
            .args(["--reason", "measuring Notebook's speed", "cat"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|error| format!("cannot run powerprofilesctl: {error}"))?;
        let mut clock = Self { holder };
        if clock.answers() {
            Ok(clock)
        } else {
            Err(
                "powerprofilesctl does not hold the performance profile, so the processor's clock would drift"
                    .to_owned(),
            )
        }
    }

    fn answers(&mut self) -> bool {
        let (Some(to_cat), Some(from_cat)) = (&mut self.holder.stdin, &mut self.holder.stdout)
        else {
            return false;
        };
        let mut answer = String::new();
        writeln!(to_cat, "held").is_ok()
            && BufReader::new(from_cat).read_line(&mut answer).is_ok()
            && answer == "held\n"
    }
}

impl Drop for SteadyClock {
    fn drop(&mut self) {
        drop(self.holder.stdin.take());
        if let Err(error) = self.holder.wait() {
            eprintln!("cannot wait for powerprofilesctl to end: {error}");
        }
    }
}
