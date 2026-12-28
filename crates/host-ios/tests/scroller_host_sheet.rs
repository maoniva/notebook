use std::time::Duration;

use geometry::{Insets, Size};
use host_apple::{ScrollerHost, SheetChange, StartingState, ViewSize};
use host_contract::{HostEventKind, HostRequest, HostTime, Lifecycle, SheetArea, Sheets};
use host_ios::IOS_ABILITIES;
use host_shared::fallback_preferences;
use host_test_apps::RecordingApp;

const AT_START: HostTime = HostTime(Duration::ZERO);
const LATER: HostTime = HostTime(Duration::from_millis(16));

pub const SHEET: SheetArea = SheetArea {
    size: Size::new(375.0, 234.0),
    covered: Insets::new(0.0, 0.0, 34.0, 0.0),
};

pub fn starting_on_a_phone() -> StartingState {
    StartingState {
        view: ViewSize {
            width: 375.0,
            height: 812.0,
            scale: 3.0,
            window_buttons: None,
            covered: Insets::default(),
        },
        abilities: IOS_ABILITIES,
        preferences: fallback_preferences(host_contract::Appearance::Light),
        window_focused: false,
    }
}

fn asking(
    requests: impl Fn(&HostEventKind) -> Vec<HostRequest> + 'static,
) -> ScrollerHost<RecordingApp> {
    ScrollerHost::new(
        RecordingApp::responding(requests),
        starting_on_a_phone(),
        AT_START,
    )
}

fn showing_a_sheet_closed_in_the_background() -> ScrollerHost<RecordingApp> {
    let mut host = asking(|kind| match kind {
        HostEventKind::Started(_) => vec![HostRequest::ShowSheet { height: 200.0 }],
        HostEventKind::Lifecycle(Lifecycle::Background) => vec![HostRequest::CloseSheet],
        _ => Vec::new(),
    });
    host.take_sheet_change();
    host.set_sheet(SHEET, LATER);
    host
}

fn sheets_told(host: &ScrollerHost<RecordingApp>) -> Vec<Option<SheetArea>> {
    host.app()
        .event_kinds()
        .into_iter()
        .filter_map(|kind| match kind {
            HostEventKind::Started(state) | HostEventKind::StateChanged(state) => Some(state.sheet),
            _ => None,
        })
        .collect()
}

fn dismissals(host: &ScrollerHost<RecordingApp>) -> usize {
    let kinds = host.app().event_kinds();
    let dismissed = |kind: &&HostEventKind| matches!(kind, HostEventKind::SheetDismissed);
    kinds.iter().filter(dismissed).count()
}

#[test]
fn the_ios_host_says_it_shows_sheets() {
    assert_eq!(IOS_ABILITIES.sheets, Sheets::Shown);
}

#[test]
fn a_sheet_the_app_asks_for_is_handed_over_once_in_a_layout_pass_and_not_told_as_there_yet() {
    let mut host = asking(|kind| match kind {
        HostEventKind::Started(_) => vec![HostRequest::ShowSheet { height: 200.0 }],
        _ => Vec::new(),
    });

    assert!(host.wants_layout());
    assert_eq!(
        host.take_sheet_change(),
        Some(SheetChange::Show {
            height: 200.0,
            after_a_close: false
        })
    );
    assert_eq!(host.take_sheet_change(), None);
    assert!(!host.wants_layout());
    assert_eq!(sheets_told(&host), [None]);
}

#[test]
fn the_sheets_area_is_told_once_until_it_changes() {
    let mut host = asking(|kind| match kind {
        HostEventKind::Started(_) => vec![HostRequest::ShowSheet { height: 200.0 }],
        _ => Vec::new(),
    });

    host.set_sheet(SHEET, LATER);
    host.set_sheet(SHEET, LATER);
    assert_eq!(sheets_told(&host), [None, Some(SHEET)]);

    let taller = SheetArea {
        size: Size::new(375.0, 500.0),
        ..SHEET
    };
    host.set_sheet(taller, LATER);
    assert_eq!(sheets_told(&host), [None, Some(SHEET), Some(taller)]);
}

#[test]
fn a_sheet_the_app_closes_is_told_as_gone_at_once_and_not_as_dismissed() {
    let mut host = showing_a_sheet_closed_in_the_background();

    host.set_lifecycle(Lifecycle::Background, LATER);

    assert_eq!(sheets_told(&host), [None, Some(SHEET), None]);
    assert_eq!(host.take_sheet_change(), Some(SheetChange::Close));
    host.dismiss_sheet(LATER);
    assert_eq!(sheets_told(&host), [None, Some(SHEET), None]);
    assert_eq!(dismissals(&host), 0);
}

#[test]
fn a_sheet_the_person_dismisses_is_told_as_gone_and_then_as_dismissed() {
    let mut host = showing_a_sheet_closed_in_the_background();

    host.dismiss_sheet(LATER);

    let kinds = host.app().event_kinds();
    let [
        ..,
        HostEventKind::StateChanged(state),
        HostEventKind::SheetDismissed,
    ] = &*kinds
    else {
        panic!("the app was told {kinds:?}");
    };
    assert_eq!(state.sheet, None);
    assert_eq!(dismissals(&host), 1);
}

#[test]
fn of_several_requests_about_the_sheet_before_a_layout_pass_the_last_is_handed_over() {
    let mut host = asking(|kind| match kind {
        HostEventKind::Started(_) => vec![
            HostRequest::ShowSheet { height: 200.0 },
            HostRequest::CloseSheet,
            HostRequest::ShowSheet { height: 300.0 },
        ],
        _ => Vec::new(),
    });

    assert_eq!(
        host.take_sheet_change(),
        Some(SheetChange::Show {
            height: 300.0,
            after_a_close: true
        })
    );
}

fn closing_in_the_background_and_asking_again_in_the_foreground() -> ScrollerHost<RecordingApp> {
    let mut host = asking(|kind| match kind {
        HostEventKind::Started(_) | HostEventKind::Lifecycle(Lifecycle::Foreground) => {
            vec![HostRequest::ShowSheet { height: 200.0 }]
        }
        HostEventKind::Lifecycle(Lifecycle::Background) => vec![HostRequest::CloseSheet],
        _ => Vec::new(),
    });
    host.take_sheet_change();
    host.set_sheet(SHEET, LATER);
    host
}

#[test]
fn a_sheet_closed_and_asked_for_again_before_a_layout_pass_is_told_as_there_again() {
    let mut host = closing_in_the_background_and_asking_again_in_the_foreground();

    host.set_lifecycle(Lifecycle::Background, LATER);
    host.set_lifecycle(Lifecycle::Foreground, LATER);

    assert_eq!(sheets_told(&host), [None, Some(SHEET), None, Some(SHEET)]);
    assert_eq!(
        host.take_sheet_change(),
        Some(SheetChange::Show {
            height: 200.0,
            after_a_close: true
        })
    );
    host.dismiss_sheet(LATER);
    assert_eq!(dismissals(&host), 1);
}

#[test]
fn a_sheet_asked_for_again_after_the_platform_was_told_to_close_the_last_waits_for_its_own_area() {
    let mut host = closing_in_the_background_and_asking_again_in_the_foreground();

    host.set_lifecycle(Lifecycle::Background, LATER);
    host.take_sheet_change();
    host.set_lifecycle(Lifecycle::Foreground, LATER);

    assert_eq!(sheets_told(&host), [None, Some(SHEET), None]);
}

#[test]
fn a_sheet_the_app_closed_is_not_told_as_there_when_it_is_laid_out_once_more() {
    let mut host = showing_a_sheet_closed_in_the_background();

    host.set_lifecycle(Lifecycle::Background, LATER);
    host.set_sheet(SHEET, LATER);

    assert_eq!(sheets_told(&host), [None, Some(SHEET), None]);
}

#[test]
fn a_sheet_the_platform_could_not_show_is_told_as_dismissed() {
    let mut host = asking(|kind| match kind {
        HostEventKind::Started(_) => vec![HostRequest::ShowSheet { height: 200.0 }],
        _ => Vec::new(),
    });
    host.take_sheet_change();

    host.dismiss_sheet(LATER);

    assert_eq!(dismissals(&host), 1);
}

#[test]
fn a_height_asked_for_before_the_person_dismissed_the_sheet_does_not_bring_it_back() {
    let mut host = closing_in_the_background_and_asking_again_in_the_foreground();
    host.set_lifecycle(Lifecycle::Foreground, LATER);

    host.dismiss_sheet(LATER);

    assert_eq!(host.take_sheet_change(), None);
}

#[test]
fn a_sheet_closed_before_its_area_was_known_is_told_as_there_only_when_asked_for_again() {
    let mut host = asking(|kind| match kind {
        HostEventKind::Started(_) | HostEventKind::Lifecycle(Lifecycle::Foreground) => {
            vec![HostRequest::ShowSheet { height: 200.0 }]
        }
        HostEventKind::Lifecycle(Lifecycle::Background) => vec![HostRequest::CloseSheet],
        _ => Vec::new(),
    });
    host.take_sheet_change();
    host.set_lifecycle(Lifecycle::Background, LATER);

    host.set_sheet(SHEET, LATER);
    assert_eq!(sheets_told(&host), [None]);

    host.set_lifecycle(Lifecycle::Foreground, LATER);
    assert_eq!(sheets_told(&host), [None, Some(SHEET)]);
}

#[test]
fn a_sheet_closed_and_asked_for_again_outlives_the_person_s_dismissal_of_the_closed_one() {
    let mut host = closing_in_the_background_and_asking_again_in_the_foreground();
    host.set_lifecycle(Lifecycle::Background, LATER);
    host.set_lifecycle(Lifecycle::Foreground, LATER);

    host.dismiss_sheet(LATER);

    assert_eq!(dismissals(&host), 0);
    assert_eq!(sheets_told(&host).last(), Some(&None));
    assert_eq!(
        host.take_sheet_change(),
        Some(SheetChange::Show {
            height: 200.0,
            after_a_close: true
        })
    );
}

#[test]
fn a_sheet_presented_in_place_of_one_that_is_gone_is_told_by_its_own_area() {
    let mut host = closing_in_the_background_and_asking_again_in_the_foreground();
    host.set_lifecycle(Lifecycle::Background, LATER);
    host.set_lifecycle(Lifecycle::Foreground, LATER);
    host.take_sheet_change();

    host.next_sheet_is_presented(LATER);
    host.set_sheet(SHEET, LATER);

    assert_eq!(
        sheets_told(&host),
        [None, Some(SHEET), None, Some(SHEET), None, Some(SHEET)]
    );
    assert_eq!(dismissals(&host), 0);
}
