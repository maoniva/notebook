use objc2::rc::Retained;
use objc2_core_foundation::CGFloat;
use objc2_core_graphics::CGColor;
use objc2_foundation::NSArray;
use objc2_quartz_core::CALayer;
use objc2_ui_kit::{UIColor, UIView};

const CARET_VIEW_CLASS: &str = "UIStandardTextCursorView";
const DEEPEST_VIEW: usize = 16;
const DEEPEST_CARET_LAYER: usize = 4;

/// Every caret view of the platform's under `root`, and the host's own caret in the text while the keyboard floats the
/// caret, as they show on screen now, mid-animation included: for each, its
/// left edge, top edge and height in the window, its opacity, its tint colour and the colour it fills itself with, as
/// `x,y,height,opacity,tint,fill`, joined by `;`, or `-` when there is none. A colour is `red/green/blue/alpha`, each
/// from 0 to 1, or `none`.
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
    let is_caret = view.class().name().to_str() == Ok(CARET_VIEW_CLASS)
        || view
            .layer()
            .name()
            .is_some_and(|name| name.to_string() == host_ios::TEXT_CARET_LAYER_NAME);
    if is_caret && let Some(superview) = view.superview() {
        let layer = view.layer();
        // SAFETY: a layer's presentation layer is a copy of it that Core Animation keeps for the screen, or none.
        let shown = unsafe { layer.presentationLayer() }.unwrap_or(layer);
        let frame = superview.convertRect_toView(shown.frame(), None);
        found.push(format!(
            "{:.2},{:.2},{:.1},{:.2},{},{}",
            frame.origin.x,
            frame.origin.y,
            frame.size.height,
            shown.opacity(),
            view.tintColor()
                .map_or_else(|| "none".to_owned(), |colour| ui_colour_text(&colour)),
            layer_fill(&shown, 0).unwrap_or_else(|| "none".to_owned()),
        ));
    }
    let children: Retained<NSArray<UIView>> = view.subviews();
    for child in &children {
        gather(&child, found, depth + 1);
    }
}

fn layer_fill(layer: &CALayer, depth: usize) -> Option<String> {
    if depth > DEEPEST_CARET_LAYER {
        return None;
    }
    if let Some(colour) = layer.backgroundColor() {
        return Some(cg_colour_text(&colour));
    }
    // SAFETY: a layer's sublayers are layers, or none.
    let sublayers = unsafe { layer.sublayers() }?;
    sublayers
        .iter()
        .find_map(|sublayer| layer_fill(&sublayer, depth + 1))
}

fn ui_colour_text(colour: &UIColor) -> String {
    let mut parts: [CGFloat; 4] = [0.0; 4];
    let [red, green, blue, alpha] = &mut parts;
    // SAFETY: each pointer is to a CGFloat that lives through the call.
    let converted = unsafe { colour.getRed_green_blue_alpha(red, green, blue, alpha) };
    if converted {
        colour_text(parts)
    } else {
        "unconvertible".to_owned()
    }
}

fn cg_colour_text(colour: &CGColor) -> String {
    let count = CGColor::number_of_components(Some(colour));
    let components = CGColor::components(Some(colour));
    if components.is_null() {
        return "none".to_owned();
    }
    // SAFETY: Core Graphics gives `count` components at `components`, which the colour keeps alive.
    let components = unsafe { std::slice::from_raw_parts(components, count) };
    match *components {
        [white, alpha] => colour_text([white, white, white, alpha]),
        [red, green, blue, alpha] => colour_text([red, green, blue, alpha]),
        _ => "other".to_owned(),
    }
}

fn colour_text([red, green, blue, alpha]: [CGFloat; 4]) -> String {
    format!("{red:.2}/{green:.2}/{blue:.2}/{alpha:.2}")
}
