use parley::PositionedLayoutItem;
use skrifa::string::StringId;
use skrifa::{FontRef, MetadataProvider};

use crate::cascade::core_text_runs;
use crate::editor::Editor;

fn name(data: &[u8], index: u32, id: StringId) -> String {
    FontRef::from_index(data, index)
        .ok()
        .and_then(|font| font.localized_strings(id).english_or_first().map(|name| name.chars().collect()))
        .unwrap_or_default()
}

impl Editor {
    pub fn font_report(&mut self, paragraphs: std::ops::Range<usize>) -> String {
        let mut report = String::new();
        let scale = f64::from(self.typesetter.style.scale);
        for index in paragraphs {
            let text = self.text.document.paragraphs()[index].text.clone();
            report.push_str(&format!("paragraph {index}: {text}\n"));
            for run in core_text_runs(&text) {
                report.push_str(&format!("  ct {:?} {} width {:.2} {:?}\n", run.utf16, run.postscript, run.width, run.variations.iter().map(|(tag, value)| (String::from_utf8_lossy(tag).into_owned(), *value)).collect::<Vec<_>>()));
            }
            let layout = self.flow.ensure(index, &self.text.document, &mut self.typesetter);
            for (number, line) in layout.lines().enumerate() {
                let metrics = line.metrics();
                report.push_str(&format!("  line {number} bytes {:?} advance {:.2}\n", line.text_range(), f64::from(metrics.advance) / scale));
                for item in line.items() {
                    let PositionedLayoutItem::GlyphRun(glyph_run) = item else {
                        continue;
                    };
                    let run = glyph_run.run();
                    let font = run.font();
                    let postscript = name(font.data.as_ref(), font.index, StringId::POSTSCRIPT_NAME);
                    report.push_str(&format!("    parley {:?} {} advance {:.2}\n", run.text_range(), postscript, f64::from(glyph_run.advance()) / scale));
                }
            }
        }
        report
    }
}
