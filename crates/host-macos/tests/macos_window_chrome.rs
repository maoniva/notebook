use host_macos::{WindowChrome, WindowChromeChange, WindowEdgeParts, rim_density_scaled};

const BOTH_PARTS: WindowEdgeParts = WindowEdgeParts {
    rim: true,
    top_line: true,
};

#[test]
fn the_buttons_and_both_parts_of_the_edge_each_take_the_opacity_asked_for_them() {
    let mut chrome = WindowChrome::default();
    chrome.ask_buttons(0.25);
    chrome.ask_edge(0.75);
    assert_eq!(
        chrome.changes(BOTH_PARTS),
        vec![
            WindowChromeChange::ButtonsOpacity(0.25),
            WindowChromeChange::TopLineOpacity(0.75),
            WindowChromeChange::RimReadAgain,
        ]
    );
    assert_eq!(chrome.buttons_opacity(), 0.25);
    assert_eq!(chrome.edge_opacity(), 0.75);
}

#[test]
fn a_part_of_the_edge_the_platform_does_not_have_is_left_as_it_is() {
    let changes_with = |rim, top_line| {
        let mut chrome = WindowChrome::default();
        chrome.ask_buttons(0.0);
        chrome.ask_edge(0.0);
        chrome.changes(WindowEdgeParts { rim, top_line })
    };
    assert_eq!(
        changes_with(false, true),
        vec![
            WindowChromeChange::ButtonsOpacity(0.0),
            WindowChromeChange::TopLineOpacity(0.0),
        ]
    );
    assert_eq!(
        changes_with(true, false),
        vec![
            WindowChromeChange::ButtonsOpacity(0.0),
            WindowChromeChange::RimReadAgain,
        ]
    );
    assert_eq!(
        changes_with(false, false),
        vec![WindowChromeChange::ButtonsOpacity(0.0)]
    );
}

#[test]
fn the_rim_is_read_again_only_when_its_opacity_changed() {
    let mut chrome = WindowChrome::default();
    assert_eq!(
        chrome.changes(BOTH_PARTS),
        vec![
            WindowChromeChange::ButtonsOpacity(1.0),
            WindowChromeChange::TopLineOpacity(1.0),
        ]
    );
    chrome.ask_edge(0.5);
    let _ = chrome.changes(BOTH_PARTS);
    chrome.ask_buttons(0.25);
    assert_eq!(
        chrome.changes(BOTH_PARTS),
        vec![
            WindowChromeChange::ButtonsOpacity(0.25),
            WindowChromeChange::TopLineOpacity(0.5),
        ]
    );
}

#[test]
fn while_voiceover_runs_they_are_at_full_strength_and_then_at_what_was_last_asked() {
    let mut chrome = WindowChrome::default();
    chrome.ask_buttons(0.25);
    chrome.ask_edge(0.5);
    chrome.follow_voiceover(true);
    assert_eq!(
        (chrome.buttons_opacity(), chrome.edge_opacity()),
        (1.0, 1.0)
    );
    chrome.ask_edge(0.0);
    assert_eq!(
        (chrome.buttons_opacity(), chrome.edge_opacity()),
        (1.0, 1.0)
    );
    chrome.follow_voiceover(false);
    assert_eq!(chrome.buttons_opacity(), 0.25);
    assert_eq!(chrome.edge_opacity(), 0.0);
}

#[test]
fn only_the_densities_of_the_shadow_s_rim_are_scaled() {
    assert_eq!(
        rim_density_scaled("com.apple.WindowShadowRimDensityActive", 0.8, 0.5),
        Some(0.4)
    );
    assert_eq!(
        rim_density_scaled("com.apple.WindowShadowDensityActive", 0.8, 0.5),
        None
    );
}
