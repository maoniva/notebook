use objc2::rc::Retained;
use objc2_foundation::NSArray;
use objc2_ui_kit::UIView;

const CARET_VIEW_CLASS: &str = "UIStandardTextCursorView";
const DEEPEST_VIEW: usize = 16;

/// Every caret view of the platform's under `root`, as they show on screen now, mid-animation included: for each, its
/// left edge, top edge and height in the window, and its opacity, as `x,y,height,opacity`, joined by `;`, or `-` when
/// there is none.
pub fn caret_views_on_screen(root: &UIView) -> String {
    let mut found = Vec::new();
    gather(root, &mut found, 0);
    if found.is_empty() {
        "-".to_owned()
    } else {
        found.join(";")
    }
}

fn gather(view: &UIView, found: &mut Vec<String>, depth: usize) {
    if depth > DEEPEST_VIEW || view.isHidden() {
        return;
    }
    if view.class().name().to_str() == Ok(CARET_VIEW_CLASS)
        && let Some(superview) = view.superview()
    {
        let layer = view.layer();
        // SAFETY: a layer's presentation layer is a copy of it that Core Animation keeps for the screen, or none.
        let shown = unsafe { layer.presentationLayer() }.unwrap_or(layer);
        let frame = superview.convertRect_toView(shown.frame(), None);
        found.push(format!(
            "{:.2},{:.2},{:.1},{:.2}",
            frame.origin.x,
            frame.origin.y,
            frame.size.height,
            shown.opacity()
        ));
    }
    let children: Retained<NSArray<UIView>> = view.subviews();
    for child in &children {
        gather(&child, found, depth + 1);
    }
}
