use std::ffi::{CStr, c_char, c_int, c_void};

use objc2::msg_send;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject};
use objc2_core_foundation::CGRect;
use objc2_foundation::NSString;

use super::records::json_string;

unsafe extern "C" {
    static mach_task_self_: u32;
    fn task_info(task: u32, flavor: u32, info: *mut u32, count: *mut u32) -> c_int;
    fn sysctlbyname(
        name: *const c_char,
        old: *mut c_void,
        old_length: *mut usize,
        new: *mut c_void,
        new_length: usize,
    ) -> c_int;
}

const TASK_VM_INFO: u32 = 22;
const TASK_VM_INFO_WORDS: usize = 128;
const PHYS_FOOTPRINT_WORD: usize = 36;
const MEGABYTE: f64 = 1_048_576.0;

/// The process's footprint, the memory the system counts against it, in megabytes, or `None` when the system does
/// not say.
pub fn footprint_megabytes() -> Option<f64> {
    let mut info = [0_u32; TASK_VM_INFO_WORDS];
    let mut count = u32::try_from(TASK_VM_INFO_WORDS).ok()?;
    // SAFETY: `task_info` writes at most `count` words into `info`, which holds that many, and sets `count` to how
    // many it wrote; the task is this process's own.
    let result = unsafe {
        task_info(
            mach_task_self_,
            TASK_VM_INFO,
            info.as_mut_ptr(),
            &raw mut count,
        )
    };
    if result != 0 || usize::try_from(count).ok()? < PHYS_FOOTPRINT_WORD + 2 {
        return None;
    }
    let bytes =
        u64::from(info[PHYS_FOOTPRINT_WORD]) | (u64::from(info[PHYS_FOOTPRINT_WORD + 1]) << 32);
    #[expect(
        clippy::cast_precision_loss,
        reason = "a footprint is far below 2^52 bytes"
    )]
    Some(bytes as f64 / MEGABYTE)
}

fn machine() -> String {
    let mut name = [0_u8; 64];
    let mut length = name.len() - 1;
    // SAFETY: `sysctlbyname` writes at most `length` bytes into `name`, which holds one more, zeroed, so the text
    // read back ends in a zero byte.
    let result = unsafe {
        sysctlbyname(
            c"hw.machine".as_ptr(),
            name.as_mut_ptr().cast(),
            &raw mut length,
            std::ptr::null_mut(),
            0,
        )
    };
    if result != 0 {
        return "unknown".to_owned();
    }
    CStr::from_bytes_until_nul(&name).map_or_else(
        |_| "unknown".to_owned(),
        |name| name.to_string_lossy().into_owned(),
    )
}

/// What the device says of its screen: its size in points, its scale, its size in device pixels and the most
/// refreshes a second it gives.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Screen {
    pub points: (f64, f64),
    pub scale: f64,
    pub pixels: (f64, f64),
    pub most_refreshes_a_second: f64,
}

fn screen() -> Option<Screen> {
    let class = AnyClass::get(c"UIScreen")?;
    // SAFETY: `+[UIScreen mainScreen]` takes no arguments and returns the main screen, an object, or nil.
    let screen: Option<Retained<AnyObject>> = unsafe { msg_send![class, mainScreen] };
    let screen = screen?;
    // SAFETY: `bounds` and `nativeBounds` take no arguments and return a `CGRect`.
    let (bounds, native): (CGRect, CGRect) = unsafe {
        (
            msg_send![&*screen, bounds],
            msg_send![&*screen, nativeBounds],
        )
    };
    // SAFETY: `scale` takes no arguments and returns a `CGFloat`.
    let scale: f64 = unsafe { msg_send![&*screen, scale] };
    // SAFETY: `maximumFramesPerSecond` takes no arguments and returns an `NSInteger`.
    let most: isize = unsafe { msg_send![&*screen, maximumFramesPerSecond] };
    #[expect(
        clippy::cast_precision_loss,
        reason = "a refresh rate is a small whole number"
    )]
    Some(Screen {
        points: (bounds.size.width, bounds.size.height),
        scale,
        pixels: (native.size.width, native.size.height),
        most_refreshes_a_second: most as f64,
    })
}

fn system_version() -> String {
    let Some(class) = AnyClass::get(c"UIDevice") else {
        return "unknown".to_owned();
    };
    // SAFETY: `+[UIDevice currentDevice]` takes no arguments and returns the device, an object.
    let device: Option<Retained<AnyObject>> = unsafe { msg_send![class, currentDevice] };
    let Some(device) = device else {
        return "unknown".to_owned();
    };
    // SAFETY: `systemVersion` takes no arguments and returns an `NSString`.
    let version: Option<Retained<NSString>> = unsafe { msg_send![&*device, systemVersion] };
    version.map_or_else(|| "unknown".to_owned(), |version| version.to_string())
}

/// The device's model, system version and screen, as a JSON object, and the shortest refresh its screen gives, in
/// milliseconds.
pub fn device_json() -> (String, f64) {
    let screen = screen().unwrap_or(Screen {
        points: (0.0, 0.0),
        scale: 0.0,
        pixels: (0.0, 0.0),
        most_refreshes_a_second: 60.0,
    });
    let json = format!(
        "{{\"model\":{},\"system_version\":{},\"screen_points\":[{:.1},{:.1}],\"scale\":{:.1},\
         \"screen_pixels\":[{:.0},{:.0}],\"most_refreshes_a_second\":{:.0}}}",
        json_string(&machine()),
        json_string(&system_version()),
        screen.points.0,
        screen.points.1,
        screen.scale,
        screen.pixels.0,
        screen.pixels.1,
        screen.most_refreshes_a_second
    );
    (json, 1000.0 / screen.most_refreshes_a_second.max(1.0))
}

/// Whether Low Power Mode is on now, and the thermal state, from 0 for nominal to 3 for critical, or -1 when the
/// system does not say.
pub fn low_power_and_heat() -> (bool, isize) {
    let Some(class) = AnyClass::get(c"NSProcessInfo") else {
        return (false, -1);
    };
    // SAFETY: `+[NSProcessInfo processInfo]` takes no arguments and returns the process's information, an object.
    let info: Option<Retained<AnyObject>> = unsafe { msg_send![class, processInfo] };
    let Some(info) = info else {
        return (false, -1);
    };
    // SAFETY: `isLowPowerModeEnabled` takes no arguments and returns a `BOOL`.
    let low_power: bool = unsafe { msg_send![&*info, isLowPowerModeEnabled] };
    // SAFETY: `thermalState` takes no arguments and returns an `NSInteger`.
    let heat: isize = unsafe { msg_send![&*info, thermalState] };
    (low_power, heat)
}
