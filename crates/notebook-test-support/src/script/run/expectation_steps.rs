use crate::script::clipboard_steps::ClipboardStep;
use crate::script::described_steps::DescribedStep;
use crate::script::menu_bar_steps::MenuBarStep;
use crate::script::scroller_steps::ScrollerStep;
use crate::script::sheet_steps::SheetStep;
use crate::script::sidebar_steps::SidebarStep;
use crate::script::spelling_steps::SpellingStep;
use crate::script::steps::Step;
use crate::script::sync_steps::SyncStep;
use crate::script::toolbar_steps::ToolbarStep;
use crate::script::touch_steps::TouchStep;

impl Step {
    /// Whether the step only checks what the app did, so that an instruction count leaves it out.
    pub const fn is_expectation(&self) -> bool {
        match self {
            Self::Expect(_) => true,
            Self::Toolbar(step) => toolbar_step_is_expectation(step),
            Self::Touch(step) => touch_step_is_expectation(step),
            Self::Clipboard(step) => clipboard_step_is_expectation(step),
            Self::Scroller(step) => scroller_step_is_expectation(step),
            Self::Sidebar(step) => sidebar_step_is_expectation(step),
            Self::MenuBar(step) => menu_bar_step_is_expectation(step),
            Self::Sheet(step) => {
                !matches!(step, SheetStep::PersonDismisses | SheetStep::Keyboard(_))
            }
            Self::DayPicker(step) => step.is_expectation(),
            Self::Described(step) => described_step_is_expectation(step),
            Self::Spelling(step) => spelling_step_is_expectation(step),
            Self::Sync(step) => sync_step_is_expectation(step),
            Self::On { step, .. } => step.is_expectation(),
            Self::Input(_) | Self::RepeatUntilNoFrame(_) | Self::RepeatRounds(..) => false,
        }
    }
}

const fn toolbar_step_is_expectation(step: &ToolbarStep) -> bool {
    match step {
        ToolbarStep::ExpectToolbar(_)
        | ToolbarStep::ExpectToolbarOpacity(_)
        | ToolbarStep::ExpectToolbarScaling(_)
        | ToolbarStep::ExpectChosenHeading(_)
        | ToolbarStep::ExpectControls(_)
        | ToolbarStep::ExpectEditMenusShown(_)
        | ToolbarStep::ExpectPasteControl(_)
        | ToolbarStep::ExpectPasteControlColours { .. }
        | ToolbarStep::ExpectPasteControlOpacity { .. }
        | ToolbarStep::ExpectPasteControlScaling(_) => true,
        ToolbarStep::Covered(_)
        | ToolbarStep::Keyboard(_)
        | ToolbarStep::PlatformSelects(_)
        | ToolbarStep::PlatformSendsSelectAll
        | ToolbarStep::PlatformAsksForEditMenu { .. }
        | ToolbarStep::PlatformDragsSelection { .. }
        | ToolbarStep::KeyboardFloatsCaret { .. }
        | ToolbarStep::PlatformEndsTextInput
        | ToolbarStep::PressPlatformPasteControl => false,
    }
}

const fn touch_step_is_expectation(step: &TouchStep) -> bool {
    match step {
        TouchStep::ExpectHitKind(..)
        | TouchStep::ExpectBarePaper(..)
        | TouchStep::ExpectTextInputRequests(_) => true,
        TouchStep::Finger { .. } | TouchStep::Tap(_) | TouchStep::Pan { .. } => false,
    }
}

const fn clipboard_step_is_expectation(step: &ClipboardStep) -> bool {
    match step {
        ClipboardStep::ExpectPlainText(_) | ClipboardStep::ExpectUnanswered(_) => true,
        ClipboardStep::Answers
        | ClipboardStep::Refuses
        | ClipboardStep::Holds { .. }
        | ClipboardStep::HoldsPlainText(_) => false,
    }
}

const fn spelling_step_is_expectation(step: &SpellingStep) -> bool {
    match step {
        SpellingStep::ExpectAskedAbout(_)
        | SpellingStep::ExpectLearned(_)
        | SpellingStep::ExpectKeyboardCapitalizes(_)
        | SpellingStep::ExpectUnderlined(_) => true,
        SpellingStep::CheckerAnswers
        | SpellingStep::CheckerRefuses
        | SpellingStep::CheckerHoldsAnswers
        | SpellingStep::PlatformReplacementSwitch(..) => false,
    }
}

const fn scroller_step_is_expectation(step: &ScrollerStep) -> bool {
    match step {
        ScrollerStep::ExpectAt { .. }
        | ScrollerStep::ExpectMoves { .. }
        | ScrollerStep::ExpectRegion { .. }
        | ScrollerStep::ExpectScrollBar { .. }
        | ScrollerStep::ExpectNone(_) => true,
        ScrollerStep::Move { .. } => false,
    }
}

const fn sidebar_step_is_expectation(step: &SidebarStep) -> bool {
    match step {
        SidebarStep::ExpectSidebar { .. }
        | SidebarStep::ExpectTextColumn(_)
        | SidebarStep::ExpectStripOffset(_)
        | SidebarStep::ExpectLeastWindowSize(_)
        | SidebarStep::ExpectWindowGrowths(_)
        | SidebarStep::ExpectWindowButtonsOpacities(_)
        | SidebarStep::ExpectWindowEdgeOpacities(_)
        | SidebarStep::ExpectChromeOpacities(_) => true,
        SidebarStep::WindowGrowth(_)
        | SidebarStep::WidestAppArea(_)
        | SidebarStep::EnterFullScreen
        | SidebarStep::LeaveFullScreen => false,
    }
}

const fn menu_bar_step_is_expectation(step: &MenuBarStep) -> bool {
    match step {
        MenuBarStep::ExpectMenu(_)
        | MenuBarStep::ExpectApplicationMenu(_)
        | MenuBarStep::ExpectItems { .. }
        | MenuBarStep::ExpectItemsChecked { .. }
        | MenuBarStep::ExpectAskedFor(_) => true,
        MenuBarStep::Choose(_) => false,
    }
}

const fn described_step_is_expectation(step: &DescribedStep) -> bool {
    match step {
        DescribedStep::Expect(_)
        | DescribedStep::ExpectFocusDrawn(_)
        | DescribedStep::ExpectFocusNotDrawn(_)
        | DescribedStep::ExpectFieldSelection { .. } => true,
        DescribedStep::Mouse(..) | DescribedStep::Tap(_) | DescribedStep::FingerDown(_) => false,
    }
}

const fn sync_step_is_expectation(step: &SyncStep) -> bool {
    match step {
        SyncStep::ExpectSyncStatus(_)
        | SyncStep::ExpectRoundStatuses(_)
        | SyncStep::ExpectLibraryWrites(_)
        | SyncStep::ExpectSavesTold(_)
        | SyncStep::ExpectServerLibraries(_)
        | SyncStep::ExpectLibraryKeys(_)
        | SyncStep::ExpectEveryDeviceOnTheOldestLibrary
        | SyncStep::ExpectSyncsTwiceWithNothingNew
        | SyncStep::ExpectSameRows
        | SyncStep::ExpectLiveNotesHoldBlocks
        | SyncStep::ExpectUniqueOrderKeysAndNotebookNames
        | SyncStep::ExpectTextInLiveNote(_)
        | SyncStep::ExpectWordIgnored(_) => true,
        SyncStep::Sync { .. }
        | SyncStep::EngineSendsStatus(_)
        | SyncStep::Server(_)
        | SyncStep::RemoteChangePutsText { .. }
        | SyncStep::KeysReachEveryDevice
        | SyncStep::ServerDeletesEveryLibrary
        | SyncStep::ServerStartsNextGenerations
        | SyncStep::ServerLosesTheNextPullReply => false,
    }
}
