use geometry::Point;
use host_contract::{HostRequest, TextToLookUp};

use crate::script::steps::{Expectation, ReadStep, Step};
use crate::script::words::Values;

/// The steps about texts the app asks the host to look up, read beside the others.
pub const LOOKED_UP_STEPS: &[(&str, ReadStep)] = &[
    ("expect looked up", read_expect_looked_up),
    ("expect nothing looked up", |_| {
        Ok(Step::Expect(Expectation::LookedUp(None)))
    }),
];

fn read_expect_looked_up(values: &mut Values) -> Result<Step, String> {
    let text = values.word("the text looked up")?.text.clone();
    values.exactly("at")?;
    let x = values.number("the x its first line starts at")?;
    let y = values.number("the y of its first line's baseline")?;
    values.exactly("size")?;
    Ok(Step::Expect(Expectation::LookedUp(Some(TextToLookUp {
        text,
        baseline_start: Point::new(x, y),
        text_size: values.number("a text size in pixels")?,
    }))))
}

/// The texts the app asked the host to look up that no expectation has checked yet.
#[derive(Debug, Default)]
pub struct ScriptLookedUp {
    asked: Vec<TextToLookUp>,
}

impl ScriptLookedUp {
    /// Keeps the texts to look up among `requests`.
    pub fn take_requests(&mut self, requests: &[HostRequest]) {
        self.asked
            .extend(requests.iter().filter_map(|request| match request {
                HostRequest::LookUp(text) => Some(text.clone()),
                _ => None,
            }));
    }

    /// Checks that the texts asked for since the last check are `expected` alone, its place to the nearest pixel.
    pub fn check(&mut self, expected: Option<&TextToLookUp>) -> Result<(), String> {
        let asked: Vec<TextToLookUp> = std::mem::take(&mut self.asked)
            .into_iter()
            .map(|text| TextToLookUp {
                baseline_start: Point::new(
                    text.baseline_start.x.round(),
                    text.baseline_start.y.round(),
                ),
                ..text
            })
            .collect();
        if asked.iter().eq(expected) {
            return Ok(());
        }
        Err(format!(
            "expected the app to have asked the host to look up {}, but it asked for {}",
            said(expected),
            said(&asked)
        ))
    }
}

fn said<'a>(texts: impl IntoIterator<Item = &'a TextToLookUp>) -> String {
    let texts: Vec<_> = texts
        .into_iter()
        .map(|text| {
            let Point { x, y } = text.baseline_start;
            format!("{:?} at {x} {y} size {}", text.text, text.text_size)
        })
        .collect();
    if texts.is_empty() {
        "nothing".to_owned()
    } else {
        texts.join(", ")
    }
}
