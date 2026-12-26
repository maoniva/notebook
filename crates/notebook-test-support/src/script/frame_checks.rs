use drawing_skia::Image;
use geometry::Rect;
use stored_images::{DrawnImage, DrawnOn, StoredImages};

use crate::drawn_items::layer_groups_covering;
use crate::script::drawn_in_steps::written_rect;

pub(in crate::script) fn said_drawn_again(names: &[impl AsRef<str>]) -> String {
    if names.is_empty() {
        return "nothing drawn again".to_owned();
    }
    let names: Vec<&str> = names.iter().map(AsRef::as_ref).collect();
    format!("{} drawn again", names.join(", "))
}

pub(in crate::script) fn check_layer_groups_covering(
    frame: Option<&host_contract::Frame>,
    expected: &[Rect],
) -> Result<(), String> {
    let covering = frame.map(layer_groups_covering).unwrap_or_default();
    if covering == expected {
        return Ok(());
    }
    if covering.is_empty() {
        return Err(
            "expected other layer groups, but the last frame's say: expect no layer group"
                .to_owned(),
        );
    }
    let written: Vec<String> = covering.iter().map(|rect| written_rect(*rect)).collect();
    Err(format!(
        "expected other layer groups, but the last frame's say: expect layer groups covering {}",
        written.join(", ")
    ))
}

pub(in crate::script) fn check_actions_applied(
    applied: &[String],
    expected: &[String],
) -> Result<(), String> {
    if applied == expected {
        return Ok(());
    }
    let said = |actions: &[String]| {
        if actions.is_empty() {
            "no actions applied".to_owned()
        } else {
            format!("the actions {} applied", actions.join(", "))
        }
    };
    Err(format!(
        "expected {}, but the last frame had {}",
        said(expected),
        said(applied)
    ))
}

pub(in crate::script) fn no_frame_to_compare(name: &str) -> String {
    format!("expected a frame like {name}, but no frame has been drawn")
}

pub(in crate::script) fn compare_with_stored_image(
    stored_images: &StoredImages,
    name: &str,
    image: Image,
    drawn_on: DrawnOn,
) -> Result<(), String> {
    let png = image.into_png();
    stored_images.compare(
        DrawnImage {
            name,
            png: &png,
            drawn_on,
        },
        &mut std::io::stderr(),
    )
}
