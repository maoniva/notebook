use crate::script::described_steps::DescribedStep;
use crate::script::menu_bar_steps::MenuBarStep;
use crate::script::scroller_steps::ScrollerStep;
use crate::script::sidebar_steps::SidebarStep;
use crate::script::steps::Step;
use crate::script::touch_steps::TouchStep;

impl Step {
    /// Whether the step only checks what the app did, so that an instruction count leaves it out.
    pub const fn is_expectation(&self) -> bool {
        match self {
            Self::Expect(_) => true,
            Self::Toolbar(step) => step.is_expectation(),
            Self::Touch(step) => matches!(
                step,
                TouchStep::ExpectHitKind(..) | TouchStep::ExpectTextInputRequests(_)
            ),
            Self::Clipboard(step) => !step.is_input(),
            Self::Scroller(step) => !matches!(step, ScrollerStep::Move { .. }),
            Self::Sidebar(step) => !matches!(
                step,
                SidebarStep::WindowGrowth(_) | SidebarStep::WidestAppArea(_)
            ),
            Self::MenuBar(step) => matches!(step, MenuBarStep::ExpectMenu(_)),
            Self::Described(step) => !matches!(
                step,
                DescribedStep::Mouse(..) | DescribedStep::Tap(_) | DescribedStep::FingerDown(_)
            ),
            Self::Sync(step) => step.is_expectation(),
            Self::On { step, .. } => step.is_expectation(),
            Self::Input(_) | Self::RepeatUntilNoFrame(_) | Self::RepeatRounds(..) => false,
        }
    }
}
