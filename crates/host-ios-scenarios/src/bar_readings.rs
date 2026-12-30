use host_ios::AppScene;
use objc2::runtime::AnyObject;
use objc2_ui_kit::{UIScrollView, UIView};

/// The scroll bar of the notebook and that of each child scroll view that scrolls up and down, joined by a space, as
/// `bar=left..right@alpha`, where its left and right edges lie in the window and how much of it shows, from 0 to 1. One
/// that `UIKit` has not made yet is left out. `UIKit` names a bar's class nowhere public, so it is found by the
/// `ScrollIndicator` in its name: a recording with no `bar=` at all, though something scrolled, means that name
/// changed.
pub fn bars_across(scene: &AppScene) -> String {
    let notebook = scene.scroll_view();
    let children = scene.vertical_child_scroll_views();
    (notebook.iter())
        .chain(children.iter().map(|(scroll_view, _)| scroll_view))
        .filter_map(|scroll_view| bar_across(scroll_view))
        .collect::<Vec<_>>()
        .join(" ")
}

fn bar_across(scroll_view: &UIScrollView) -> Option<String> {
    let bar = vertical_bar_of(scroll_view)?;
    let in_window = scroll_view.convertRect_toView(bar.frame(), None);
    let left = in_window.origin.x;
    let right = left + in_window.size.width;
    Some(format!("bar={left:.2}..{right:.2}@{:.2}", bar.alpha()))
}

fn vertical_bar_of(scroll_view: &UIScrollView) -> Option<objc2::rc::Retained<UIView>> {
    scroll_view.subviews().iter().find(|view| {
        let object: &AnyObject = view.as_ref();
        let size = view.frame().size;
        let name = object.class().name().to_string_lossy();
        name.contains("ScrollIndicator") && size.height > size.width
    })
}
