use std::ffi::c_void;
use std::time::Duration;

use vello::{AaConfig, AaSupport};
use vello::kurbo::Rect;

use crate::editor::{Editor, Viewport};
use crate::paint::Knobs;

#[repr(C)]
#[derive(Default)]
pub struct NbOpenTimes {
    pub note_ms: f64,
    pub fonts_ms: f64,
}

#[repr(C)]
#[derive(Default)]
pub struct NbAttachTimes {
    pub instance_ms: f64,
    pub surface_ms: f64,
    pub adapter_ms: f64,
    pub device_ms: f64,
    pub renderer_ms: f64,
}

#[repr(C)]
#[derive(Default)]
pub struct NbFrameTimes {
    pub layout_ms: f64,
    pub scene_ms: f64,
    pub acquire_ms: f64,
    pub encode_ms: f64,
    pub present_ms: f64,
    pub gpu_ms: f64,
    pub paragraphs: u32,
    pub measured_now: u32,
    pub presented: bool,
    pub frame: u64,
    pub pill_ms: f64,
}

#[repr(C)]
pub struct NbViewport {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub inset_top: f64,
    pub inset_bottom: f64,
    pub settle_y: f64,
}

#[repr(C)]
#[derive(Default)]
pub struct NbPill {
    pub visible: bool,
    pub above: bool,
    pub bold_on: bool,
    pub rect: NbRect,
    pub slots: [NbRect; 4],
    pub layer: NbRect,
    pub renders: u64,
}

#[repr(C)]
pub struct NbKnobs {
    pub hint: bool,
    pub cache_fragments: bool,
    pub msaa: bool,
    pub wait_for_gpu: bool,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct NbRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

fn points(rect: crate::geometry::Rect) -> NbRect {
    NbRect {
        x: rect.x,
        y: rect.y,
        width: rect.width,
        height: rect.height,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn nb_editor_set_pill(handle: *mut Editor, visible: bool, pressed: i32, debug: bool) {
    let state = &mut editor(handle).pill;
    state.visible = visible;
    state.look.pressed = usize::try_from(pressed).ok();
    state.look.debug = debug;
}

#[unsafe(no_mangle)]
pub extern "C" fn nb_editor_set_menu(handle: *mut Editor, shown: bool, frame: NbRect) {
    editor(handle).pill.menu = shown.then_some(crate::geometry::Rect {
        x: frame.x,
        y: frame.y,
        width: frame.width,
        height: frame.height,
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn nb_editor_reveal_target(handle: *mut Editor, viewport: NbViewport, content: f64) -> f64 {
    editor(handle).reveal_target(crate::pill::View {
        offset: viewport.y,
        height: viewport.height,
        inset_top: viewport.inset_top,
        inset_bottom: viewport.inset_bottom,
        content,
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn nb_editor_caret_room() -> f64 {
    crate::pill::CARET_ROOM
}

pub fn editor<'a>(handle: *mut Editor) -> &'a mut Editor {
    unsafe { &mut *handle }
}

#[unsafe(no_mangle)]
pub extern "C" fn nb_editor_open(paragraphs: u32, scale: f32, width: f32, dark: bool, times: *mut NbOpenTimes) -> *mut Editor {
    let (editor, open) = Editor::open(paragraphs as usize, scale, width, dark);
    if let Some(times) = unsafe { times.as_mut() } {
        times.note_ms = open.note_ms;
        times.fonts_ms = open.fonts_ms;
    }
    Box::into_raw(Box::new(editor))
}

#[unsafe(no_mangle)]
pub extern "C" fn nb_editor_close(handle: *mut Editor) {
    if !handle.is_null() {
        drop(unsafe { Box::from_raw(handle) });
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn nb_editor_attach(
    handle: *mut Editor,
    layer: *mut c_void,
    width_px: u32,
    height_px: u32,
    every_antialiasing: bool,
    times: *mut NbAttachTimes,
) -> bool {
    let support = match every_antialiasing {
        true => AaSupport::all(),
        false => AaSupport::area_only(),
    };
    match unsafe { editor(handle).attach(layer, width_px, height_px, support) } {
        Ok(startup) => {
            if let Some(times) = unsafe { times.as_mut() } {
                times.instance_ms = startup.instance_ms;
                times.surface_ms = startup.surface_ms;
                times.adapter_ms = startup.adapter_ms;
                times.device_ms = startup.device_ms;
                times.renderer_ms = startup.renderer_ms;
            }
            true
        }
        Err(error) => {
            eprintln!("nb_editor_attach failed: {error}");
            false
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn nb_editor_attach_pill(handle: *mut Editor, layer: *mut c_void) -> bool {
    match unsafe { editor(handle).attach_pill(layer) } {
        Ok(()) => true,
        Err(error) => {
            eprintln!("nb_editor_attach_pill failed: {error}");
            false
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn nb_editor_resize(handle: *mut Editor, width_px: u32, height_px: u32, width: f32) {
    let editor = editor(handle);
    editor.set_width(width);
    if let Some(gpu) = editor.gpu.as_mut() {
        gpu.resize(width_px, height_px);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn nb_editor_render(handle: *mut Editor, viewport: NbViewport, times: *mut NbFrameTimes, pill: *mut NbPill) -> f64 {
    let editor = editor(handle);
    let frame = editor.render(Viewport {
        x: viewport.x,
        y: viewport.y,
        width: viewport.width,
        height: viewport.height,
        inset_top: viewport.inset_top,
        inset_bottom: viewport.inset_bottom,
        settle_y: viewport.settle_y,
    });
    if let Some(out) = unsafe { pill.as_mut() } {
        *out = match frame.pill {
            Some(placed) => NbPill {
                visible: true,
                above: placed.side == crate::pill::Side::Above,
                bold_on: editor.pill.look.bold_on,
                rect: points(placed.rect),
                slots: placed.slots.map(points),
                layer: points(crate::pill::layer_frame(placed.rect, f64::from(editor.typesetter.style.scale))),
                renders: editor.pill_renders,
            },
            None => NbPill {
                renders: editor.pill_renders,
                ..NbPill::default()
            },
        };
    }
    if let Some(times) = unsafe { times.as_mut() } {
        *times = NbFrameTimes {
            layout_ms: frame.layout_ms,
            scene_ms: frame.scene_ms,
            acquire_ms: frame.draw.acquire_ms,
            encode_ms: frame.draw.encode_ms,
            present_ms: frame.draw.present_ms,
            gpu_ms: frame.draw.gpu_ms,
            paragraphs: frame.paragraphs,
            measured_now: frame.measured_now,
            presented: frame.presented,
            frame: frame.draw.frame,
            pill_ms: frame.pill_ms,
        };
    }
    editor.content_height()
}

#[unsafe(no_mangle)]
pub extern "C" fn nb_editor_content_height(handle: *mut Editor) -> f64 {
    editor(handle).content_height()
}

#[unsafe(no_mangle)]
pub extern "C" fn nb_editor_measure(handle: *mut Editor, budget_ms: f64) -> bool {
    editor(handle).measure_for(Duration::from_secs_f64(budget_ms.max(0.0) / 1000.0))
}

#[unsafe(no_mangle)]
pub extern "C" fn nb_editor_set_dark(handle: *mut Editor, dark: bool) {
    editor(handle).painter.set_dark(dark);
}

#[unsafe(no_mangle)]
pub extern "C" fn nb_editor_set_type(handle: *mut Editor, tracking: f32, optical_size: f32) {
    editor(handle).set_type(tracking, optical_size);
}

#[unsafe(no_mangle)]
pub extern "C" fn nb_editor_set_knobs(handle: *mut Editor, knobs: NbKnobs) {
    let editor = editor(handle);
    editor.set_knobs(Knobs {
        hint: knobs.hint,
        cache_fragments: knobs.cache_fragments,
    });
    if let Some(gpu) = editor.gpu.as_mut() {
        gpu.wait_for_gpu = knobs.wait_for_gpu;
        gpu.antialiasing = match knobs.msaa {
            true => AaConfig::Msaa16,
            false => AaConfig::Area,
        };
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn nb_editor_set_probes(handle: *mut Editor, rects: *const NbRect, count: usize) {
    let rects = match rects.is_null() {
        true => &[][..],
        false => unsafe { std::slice::from_raw_parts(rects, count) },
    };
    let probes = rects
        .iter()
        .map(|rect| Rect::new(rect.x, rect.y, rect.x + rect.width, rect.y + rect.height))
        .collect();
    editor(handle).set_probes(probes);
}

#[unsafe(no_mangle)]
pub extern "C" fn nb_editor_utf16_len(handle: *mut Editor) -> usize {
    editor(handle).text.document.utf16_len()
}

#[unsafe(no_mangle)]
pub extern "C" fn nb_editor_paragraph_count(handle: *mut Editor) -> usize {
    editor(handle).text.document.paragraphs().len()
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn nb_editor_paragraph_text(handle: *mut Editor, index: usize, buffer: *mut u8, capacity: usize) -> usize {
    let editor = editor(handle);
    let Some(paragraph) = editor.text.document.paragraphs().get(index) else {
        return 0;
    };
    let bytes = paragraph.text.as_bytes();
    if !buffer.is_null() {
        let count = bytes.len().min(capacity);
        unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), buffer, count) };
    }
    bytes.len()
}

#[unsafe(no_mangle)]
pub extern "C" fn nb_editor_paragraph_is_bold(handle: *mut Editor, index: usize, byte: usize) -> bool {
    editor(handle)
        .text.document
        .paragraphs()
        .get(index)
        .is_some_and(|paragraph| paragraph.bold.iter().any(|run| run.contains(&byte)))
}

#[unsafe(no_mangle)]
pub extern "C" fn nb_editor_measured(handle: *mut Editor) -> usize {
    editor(handle).flow.measured()
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn nb_editor_font_report(handle: *mut Editor, first: usize, count: usize, path: *const std::ffi::c_char) -> bool {
    if path.is_null() {
        return false;
    }
    let path = unsafe { std::ffi::CStr::from_ptr(path) }.to_string_lossy().into_owned();
    let editor = editor(handle);
    let end = (first + count).min(editor.text.document.paragraphs().len());
    std::fs::write(path, editor.font_report(first..end)).is_ok()
}
