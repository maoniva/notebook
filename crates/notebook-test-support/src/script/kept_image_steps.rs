use reactive_values::{CheckSwitch, check_switch};

use crate::layer_checks::{KeptImageDrawnAgain, LayerChecks};
use crate::script::steps::{Expectation, ReadStep, Step};
use crate::script::words::Values;

/// The steps that say which kept images the last frame drew again, which no pixel of it shows.
pub const KEPT_IMAGE_STEPS: &[(&str, ReadStep)] = &[
    ("expect kept images drawn again", |values| {
        let expected = values.list(read_kept_image)?;
        Ok(Step::Expect(Expectation::KeptImagesDrawnAgain(expected)))
    }),
    ("expect no kept image drawn again", |_| {
        Ok(Step::Expect(Expectation::KeptImagesDrawnAgain(Vec::new())))
    }),
];

fn read_kept_image(values: &mut Values<'_>) -> Result<KeptImageDrawnAgain, String> {
    let what = "the name of a layer in quotes, such as \"pane\"";
    let layer = values.word(what)?;
    if !layer.quoted {
        return Err(format!("expected {what}, but found {}", layer.text));
    }
    values.exactly("piece")?;
    Ok(KeptImageDrawnAgain {
        layer: layer.text.clone(),
        piece: values.number("a layer piece's number, from 0")?,
    })
}

pub(in crate::script) fn check_kept_images_drawn_again(
    layer_checks: Option<&LayerChecks>,
    expected: &[KeptImageDrawnAgain],
) -> Result<(), String> {
    let said_expected = said_kept_images(expected);
    let checks = layer_checks.ok_or_else(|| {
        format!(
            "expected {said_expected}, but this run has no layer checks, which draw each frame from kept images"
        )
    })?;
    if check_switch() == CheckSwitch::Off {
        return Err(format!(
            "expected {said_expected}, but the layer checks, which draw each frame from kept images, are off in a \
             script that counts instructions"
        ));
    }
    let drawn_again = checks.kept_images_drawn_again().ok_or_else(|| {
        format!("expected {said_expected}, but no frame has been drawn from kept images")
    })?;
    if drawn_again == expected {
        return Ok(());
    }
    Err(format!(
        "expected {said_expected}, but the last frame had {}",
        said_kept_images(drawn_again)
    ))
}

fn said_kept_images(images: &[KeptImageDrawnAgain]) -> String {
    if images.is_empty() {
        return "no kept image drawn again".to_owned();
    }
    let written: Vec<String> = (images.iter())
        .map(|image| format!("\"{}\" piece {}", image.layer, image.piece))
        .collect();
    format!("kept images drawn again {}", written.join(", "))
}
