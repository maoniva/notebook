//! What the device says about itself, for the post.

use std::ffi::CString;

#[cfg(any(target_os = "ios", target_os = "macos"))]
pub fn system_text(name: &str) -> String {
    let Ok(name) = CString::new(name) else { return String::new() };
    let mut bytes = [0u8; 128];
    let mut length = bytes.len();
    // SAFETY: the buffer is `length` bytes long and the name ends in a zero byte.
    let answer = unsafe {
        libc::sysctlbyname(name.as_ptr(), bytes.as_mut_ptr().cast(), &raw mut length, std::ptr::null_mut(), 0)
    };
    if answer != 0 {
        return String::new();
    }
    String::from_utf8_lossy(&bytes[..length]).trim_end_matches('\0').to_owned()
}

#[cfg(not(any(target_os = "ios", target_os = "macos")))]
pub fn system_text(name: &str) -> String {
    let _ = CString::new(name);
    String::new()
}

/// Seconds on the clock the display link and Metal's presented times use, or 0 where there is none.
pub fn media_time_s() -> f64 {
    #[cfg(any(target_os = "ios", target_os = "macos"))]
    {
        let mut time = libc::timespec { tv_sec: 0, tv_nsec: 0 };
        // SAFETY: the call reads a clock into one `timespec`.
        unsafe { libc::clock_gettime(libc::CLOCK_UPTIME_RAW, &raw mut time) };
        time.tv_sec as f64 + time.tv_nsec as f64 / 1e9
    }
    #[cfg(not(any(target_os = "ios", target_os = "macos")))]
    0.0
}

/// Milliseconds from the start of the process to now, or -1 where the system does not say.
pub fn milliseconds_since_process_start() -> f64 {
    #[cfg(any(target_os = "ios", target_os = "macos"))]
    {
        let mut info: libc::proc_bsdinfo = unsafe { std::mem::zeroed() };
        let size = std::mem::size_of::<libc::proc_bsdinfo>() as libc::c_int;
        // SAFETY: the buffer is one `proc_bsdinfo`, as the flavor asks for.
        let got = unsafe {
            libc::proc_pidinfo(libc::getpid(), libc::PROC_PIDTBSDINFO, 0, (&raw mut info).cast(), size)
        };
        if got != size {
            return -1.0;
        }
        let started = info.pbi_start_tvsec as f64 + info.pbi_start_tvusec as f64 / 1e6;
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0.0, |since| since.as_secs_f64());
        (now - started) * 1000.0
    }
    #[cfg(not(any(target_os = "ios", target_os = "macos")))]
    -1.0
}
