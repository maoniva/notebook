use std::collections::VecDeque;

const FAILED_IN_A_ROW_BEFORE_WAITING: u32 = 3;
const FRAMES_REMEMBERED: usize = 16;

/// What a host does once the graphics card has failed commands, beside letting go of every kept image.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AfterFailedFrames {
    /// Draw the app's frame again at once, also when it equals the last one presented.
    DrawAgain,
    /// Draw nothing until the app wants a frame, since this is at least the third to fail in a row. That frame is
    /// drawn also when it equals the last one presented.
    WaitForTheApp,
}

/// The rule for the frames whose commands the graphics card fails after they were handed over.
///
/// It is told of all commands made, by whatever part of the drawing makes them, and how they ended. A frame fails when
/// any of its commands do, and succeeds, which starts the count of failures in a row again, once it was presented and
/// all of them completed. Commands made between two frames, such as a warm-up's, count as a failed frame when they
/// fail, and never as one that succeeded, and so do commands made before the rule was told of any.
#[derive(Debug, Default)]
pub struct FailedFrames {
    remembered: VecDeque<CommandsOfAFrame>,
    current: CommandsOfAFrame,
    failed_in_a_row: u32,
    unanswered: bool,
}

#[derive(Debug, Default)]
struct CommandsOfAFrame {
    number: u64,
    running: usize,
    failed: bool,
    presented: bool,
}

impl FailedFrames {
    /// Counts the commands made from now on as those of a frame of their own.
    pub fn start_frame(&mut self) {
        self.start_counting_apart();
    }

    /// Ends the frame started last, once all its commands were handed over, or once it was given up when it was not
    /// `presented`.
    pub fn end_frame(&mut self, presented: bool) {
        self.current.presented = presented;
        self.start_counting_apart();
    }

    /// Notes that commands were made for the graphics card, and gives the number to tell of their end by.
    pub const fn commands_made(&mut self) -> u64 {
        self.current.running += 1;
        self.current.number
    }

    /// Notes that commands made under `number`, or before the rule was told of any, ended, and whether the graphics card `failed` them. Says whether the
    /// host is to be woken to [`Self::take`] the failure, which it is once until it does.
    #[must_use]
    pub fn commands_ended(&mut self, number: Option<u64>, failed: bool) -> bool {
        let was_unanswered = self.unanswered;
        let commands = std::iter::once(&mut self.current)
            .chain(&mut self.remembered)
            .find(|commands| Some(commands.number) == number);
        let counted_already = commands.is_some_and(|commands| {
            commands.running = commands.running.saturating_sub(1);
            let failed_already = commands.failed;
            commands.failed |= failed;
            failed_already
        });
        if failed && !counted_already {
            self.failed_in_a_row = self.failed_in_a_row.saturating_add(1);
        }
        self.unanswered |= failed;
        self.forget_ended_frames();
        self.unanswered && !was_unanswered
    }

    /// What the host does about the commands that failed since this was last asked, or `None` when none did.
    pub fn take(&mut self) -> Option<AfterFailedFrames> {
        std::mem::take(&mut self.unanswered).then_some(
            if self.failed_in_a_row < FAILED_IN_A_ROW_BEFORE_WAITING {
                AfterFailedFrames::DrawAgain
            } else {
                AfterFailedFrames::WaitForTheApp
            },
        )
    }

    fn start_counting_apart(&mut self) {
        let next = CommandsOfAFrame {
            number: self.current.number + 1,
            ..CommandsOfAFrame::default()
        };
        self.remembered
            .push_back(std::mem::replace(&mut self.current, next));
        self.forget_ended_frames();
        if self.remembered.len() > FRAMES_REMEMBERED {
            self.remembered.pop_front();
        }
    }

    fn forget_ended_frames(&mut self) {
        let failed_in_a_row = &mut self.failed_in_a_row;
        self.remembered.retain(|commands| {
            let ended = commands.running == 0;
            if ended && commands.presented && !commands.failed {
                *failed_in_a_row = 0;
            }
            !ended
        });
    }
}
