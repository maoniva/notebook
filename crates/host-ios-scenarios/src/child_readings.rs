use super::bar_readings::bars_across;
use host_ios::AppScene;
use objc2_ui_kit::UIView;

/// Each child scroll view's name and how far it is moved from its start, with `decimals` decimals, as `name=offset`.
pub fn child_readings(scene: &AppScene, decimals: usize) -> Vec<String> {
    scene
        .child_offsets()
        .iter()
        .map(|(name, offset)| format!("{}={offset:.decimals$}", name.0))
        .collect()
}

/// Where the left and right edges of each child scroll view that scrolls up and down lie in the window, as
/// `across=left..right`, then the scroll bars as [`bars_across`] gives them, all joined by a space. The note list's
/// follow the strip of sidebars.
pub fn children_and_bars_across(scene: &AppScene) -> String {
    scene
        .vertical_child_scroll_views()
        .iter()
        .map(|(scroll_view, _)| {
            let view: &UIView = scroll_view.as_ref();
            let frame = view.frame();
            let left = frame.origin.x;
            format!("across={left:.2}..{:.2}", left + frame.size.width)
        })
        .chain([bars_across(scene)])
        .collect::<Vec<_>>()
        .join(" ")
}
