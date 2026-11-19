use crate::ffi::{NbRect, editor};
use crate::ffi_text::NbRange;
use crate::editor::Editor;

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct NbGpuSample {
    pub frame: u64,
    pub ms: f64,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct NbLine {
    pub range: NbRange,
    pub rect: NbRect,
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn nb_editor_gpu_samples(handle: *mut Editor, buffer: *mut NbGpuSample, capacity: usize) -> usize {
    let Some(gpu) = editor(handle).gpu.as_ref() else {
        return 0;
    };
    let samples = gpu.clock.drain();
    if buffer.is_null() {
        return 0;
    }
    let count = samples.len().min(capacity);
    for (index, sample) in samples.iter().take(count).enumerate() {
        unsafe { buffer.add(index).write(NbGpuSample { frame: sample.frame, ms: sample.ms }) };
    }
    count
}

#[unsafe(no_mangle)]
pub extern "C" fn nb_editor_visible(handle: *mut Editor) -> NbRange {
    let visible = editor(handle).visible.clone();
    NbRange {
        start: visible.start,
        end: visible.end,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn nb_editor_spelling_fresh(handle: *mut Editor, paragraph: usize) -> bool {
    editor(handle).spelling.is_fresh(paragraph)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn nb_editor_set_misspelled(handle: *mut Editor, paragraph: usize, ranges: *const NbRange, count: usize) {
    let ranges = match ranges.is_null() {
        true => &[][..],
        false => unsafe { std::slice::from_raw_parts(ranges, count) },
    };
    let ranges: Vec<std::ops::Range<usize>> = ranges.iter().map(|range| range.start..range.end).collect();
    editor(handle).set_misspelled(paragraph, &ranges);
}

#[unsafe(no_mangle)]
pub extern "C" fn nb_editor_misspelled_count(handle: *mut Editor, paragraph: usize) -> usize {
    editor(handle).spelling.ranges(paragraph).len()
}

#[unsafe(no_mangle)]
pub extern "C" fn nb_editor_paragraph_start(handle: *mut Editor, paragraph: usize) -> usize {
    let document = editor(handle).document();
    document.paragraph_start(paragraph.min(document.paragraphs().len().saturating_sub(1)))
}

#[unsafe(no_mangle)]
pub extern "C" fn nb_editor_paragraph_of(handle: *mut Editor, offset: usize) -> usize {
    editor(handle).document().position(offset).paragraph
}

#[unsafe(no_mangle)]
pub extern "C" fn nb_editor_line_count(handle: *mut Editor) -> usize {
    editor(handle).line_count()
}

#[unsafe(no_mangle)]
pub extern "C" fn nb_editor_line_at(handle: *mut Editor, y: f64) -> usize {
    editor(handle).line_at(y)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn nb_editor_line(handle: *mut Editor, number: usize, out: *mut NbLine) -> bool {
    let Some(line) = editor(handle).line(number) else {
        return false;
    };
    if let Some(out) = unsafe { out.as_mut() } {
        *out = NbLine {
            range: NbRange {
                start: line.range.start,
                end: line.range.end,
            },
            rect: NbRect {
                x: line.rect.x,
                y: line.rect.y,
                width: line.rect.width,
                height: line.rect.height,
            },
        };
    }
    true
}
