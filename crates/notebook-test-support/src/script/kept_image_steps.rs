use reactive_values::{CheckSwitch, check_switch};

use crate::layer_checks::{KeptImageOfLayer, LayerChecks};
use crate::script::steps::{Expectation, ReadStep, Step};
use crate::script::words::Values;

/// The kept images the last frame should have drawn for one of the reasons it draws one, or let go of, and no others.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptImagesExpected {
    became: WhatBecame,
    images: Vec<KeptImageOfLayer>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WhatBecame {
    Again,
    Ahead,
    LetGo,
}

impl WhatBecame {
    const fn said(self) -> &'static str {
        match self {
            Self::Again => "drawn again",
            Self::Ahead => "drawn ahead",
            Self::LetGo => "let go",
        }
    }
}

/// The steps that say which kept images the last frame drew, or it or a memory warning since let go of, which no pixel
/// of it shows.
pub const KEPT_IMAGE_STEPS: &[(&str, ReadStep)] = &[
    ("expect kept images drawn again", |values| {
        Ok(expect(WhatBecame::Again, values.list(read_kept_image)?))
    }),
    ("expect no kept image drawn again", |_| {
        Ok(expect(WhatBecame::Again, Vec::new()))
    }),
    ("expect kept images drawn ahead", |values| {
        Ok(expect(WhatBecame::Ahead, values.list(read_kept_image)?))
    }),
    ("expect no kept image drawn ahead", |_| {
        Ok(expect(WhatBecame::Ahead, Vec::new()))
    }),
    ("expect kept images let go", |values| {
        Ok(expect(WhatBecame::LetGo, values.list(read_kept_image)?))
    }),
    ("expect no kept image let go", |_| {
        Ok(expect(WhatBecame::LetGo, Vec::new()))
    }),
];

const fn expect(became: WhatBecame, images: Vec<KeptImageOfLayer>) -> Step {
    Step::Expect(Expectation::KeptImagesDrawnOrLetGo(KeptImagesExpected {
        became,
        images,
    }))
}

fn read_kept_image(values: &mut Values<'_>) -> Result<KeptImageOfLayer, String> {
    let what = "the name of a layer in quotes, such as \"pane\"";
    let layer = values.word(what)?;
    if !layer.quoted {
        return Err(format!("expected {what}, but found {}", layer.text));
    }
    values.exactly("piece")?;
    let piece = values.number("a layer piece's number, from 0")?;
    let band = if values.next_is("band") {
        values.exactly("band")?;
        Some(values.number("a band's number")?)
    } else {
        None
    };
    Ok(KeptImageOfLayer {
        layer: layer.text.clone(),
        piece,
        band,
    })
}

pub(in crate::script) fn check_kept_images_drawn_or_let_go(
    layer_checks: Option<&LayerChecks>,
    expected: &KeptImagesExpected,
) -> Result<(), String> {
    let said_expected = said_kept_images(expected.became, &expected.images);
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
    let drawn = checks.kept_images_drawn_or_let_go().ok_or_else(|| {
        format!("expected {said_expected}, but no frame has been drawn from kept images")
    })?;
    let images = match expected.became {
        WhatBecame::Again => &drawn.again,
        WhatBecame::Ahead => &drawn.ahead,
        WhatBecame::LetGo => &drawn.let_go,
    };
    if *images == expected.images {
        return Ok(());
    }
    Err(format!(
        "expected {said_expected}, but the last frame had {}",
        said_kept_images(expected.became, images)
    ))
}

fn said_kept_images(became: WhatBecame, images: &[KeptImageOfLayer]) -> String {
    let why = became.said();
    if images.is_empty() {
        return format!("no kept image {why}");
    }
    let written: Vec<String> = images.iter().map(said_kept_image).collect();
    format!("kept images {why} {}", written.join(", "))
}

fn said_kept_image(image: &KeptImageOfLayer) -> String {
    let piece = format!("\"{}\" piece {}", image.layer, image.piece);
    match image.band {
        Some(band) => format!("{piece} band {band}"),
        None => piece,
    }
}
