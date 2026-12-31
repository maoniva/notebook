use host_test::PlatformReplacementKind;

use crate::script::described_steps::DescribedStep;
use crate::script::input_method_steps::InputMethodInput;
use crate::script::menu_bar_steps::MenuBarStep;
use crate::script::sheet_steps::SheetStep;
use crate::script::sidebar_steps::SidebarStep;
use crate::script::spelling_steps::SpellingStep;
use crate::script::steps::{InputStep, Step};
use crate::script::sync_steps::SyncStep;
use crate::script::toolbar_steps::ToolbarStep;
use crate::script::touch_steps::TouchStep;

impl Step {
    /// Whether only the test host can take the step, so that a script with it is not run on a driven window
    /// (`docs/design/driving-a-host.md`). The step is one of these:
    ///
    /// - It tells the app what a real platform decides itself: the platform's appearance and time zone, its switches
    ///   for corrected words and for capitals, how far the window can grow, the widest app area, the window's going
    ///   into full screen and out of it, a choice from the menu bar, a selection the platform drags, its command to
    ///   select everything, and its ending the text input. A driven window cannot make the platform decide these on a
    ///   script's word.
    /// - It is a scripted sync engine's: a remote change or a status the engine sends. A driven window runs the
    ///   app's own engine.
    /// - It is a mouse's leave of the window or its cancel. The Linux host does not pass on winit's `CursorLeft`,
    ///   and neither driven window has a call for either.
    /// - It is iOS putting a word in place of another as an undo step of its own: `keyboard corrects` and
    ///   `platform suggests`. There is no driven window on iOS.
    /// - It is a finger's touch: `finger` and `second finger`, `tap at`, `tap <control>` and
    ///   `finger down on <control>`. No driven window passes a touch.
    /// - It is the person dismissing a platform sheet, or a keyboard over one. No driven window shows one.
    /// - It is what the person does in a day picker of the platform's. No driven window shows one.
    ///
    /// A repeat of steps, or a step on one device, is one only the test host takes when a step inside it is.
    pub fn only_the_test_host_takes(&self) -> bool {
        match self {
            Self::Input(
                InputStep::Appearance(_)
                | InputStep::TimeZone(_)
                | InputStep::MouseLeaveOrCancel(..)
                | InputStep::InputMethod(
                    InputMethodInput::Corrects { .. }
                    | InputMethodInput::PutsSuggestionOverSelection(_),
                ),
            )
            | Self::Sidebar(
                SidebarStep::WindowGrowth(_)
                | SidebarStep::WidestAppArea(_)
                | SidebarStep::EnterFullScreen
                | SidebarStep::LeaveFullScreen,
            )
            | Self::MenuBar(MenuBarStep::Choose(_))
            | Self::Sheet(SheetStep::PersonDismisses | SheetStep::Keyboard(_))
            | Self::Spelling(SpellingStep::PlatformReplacementSwitch(
                PlatformReplacementKind::CorrectedWords | PlatformReplacementKind::Capitals,
                _,
            ))
            | Self::Toolbar(
                ToolbarStep::PlatformDragsSelection { .. }
                | ToolbarStep::PlatformSendsSelectAll
                | ToolbarStep::PlatformEndsTextInput,
            )
            | Self::Sync(SyncStep::RemoteChangePutsText { .. } | SyncStep::EngineSendsStatus(_)) => {
                true
            }
            Self::RepeatUntilNoFrame(steps) | Self::RepeatRounds(_, steps) => {
                steps.iter().any(Self::only_the_test_host_takes)
            }
            Self::DayPicker(step) => !step.is_expectation(),
            Self::On { step, .. } => step.only_the_test_host_takes(),
            Self::Touch(step) => match step {
                TouchStep::Finger { .. } | TouchStep::Tap(_) | TouchStep::Contest(_) => true,
                TouchStep::Pan { .. }
                | TouchStep::ExpectHitKind(..)
                | TouchStep::ExpectBarePaper(..)
                | TouchStep::ExpectTextInputRequests(_) => false,
            },
            Self::Described(step) => match step {
                DescribedStep::Tap(_) | DescribedStep::FingerDown(_) => true,
                DescribedStep::Mouse(..)
                | DescribedStep::Expect(_)
                | DescribedStep::ExpectFocusDrawn(_)
                | DescribedStep::ExpectFocusNotDrawn(_)
                | DescribedStep::ExpectFieldSelection { .. } => false,
            },
            _ => false,
        }
    }
}
