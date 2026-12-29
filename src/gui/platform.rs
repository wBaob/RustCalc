//! The app icon, the local time, the Windows font files, and the rounded
//! corners of the window on Windows 11.

use std::sync::{Mutex, PoisonError};

/// RustCalc's own icon at 16 or 32 pixels.
pub(crate) fn app_icon(size: u32) -> image::DynamicImage {
    let png: &[u8] = if size == 16 {
        include_bytes!("assets/icon16.png")
    } else {
        include_bytes!("assets/icon32.png")
    };
    image::load_from_memory(png).unwrap()
}

/// Asks Windows 11 to round the corners of the borderless window.
pub(crate) fn round_corners(creation: &eframe::CreationContext<'_>) {
    let _ = creation;
    #[cfg(windows)]
    {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        #[link(name = "dwmapi.dll", kind = "raw-dylib")]
        unsafe extern "system" {
            fn DwmSetWindowAttribute(
                hwnd: isize,
                attribute: u32,
                data: *const u32,
                size: u32,
            ) -> i32;
        }
        if let Ok(handle) = creation.window_handle()
            && let RawWindowHandle::Win32(win) = handle.as_raw()
        {
            // DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND.
            unsafe {
                DwmSetWindowAttribute(win.hwnd.get(), 33, &2, 4);
            }
        }
    }
}

/// Moves a window whose title bar is on no screen, as after unplugging the
/// monitor it was on, to the primary one.
pub(crate) fn keep_on_screen(creation: &eframe::CreationContext<'_>) {
    let _ = creation;
    #[cfg(windows)]
    {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        #[repr(C)]
        struct Point {
            x: i32,
            y: i32,
        }
        #[repr(C)]
        #[derive(Default)]
        struct Bounds {
            left: i32,
            top: i32,
            right: i32,
            bottom: i32,
        }
        #[link(name = "user32.dll", kind = "raw-dylib")]
        unsafe extern "system" {
            fn GetWindowRect(hwnd: isize, bounds: *mut Bounds) -> i32;
            fn MonitorFromPoint(point: Point, flags: u32) -> isize;
            fn SetWindowPos(
                hwnd: isize,
                after: isize,
                x: i32,
                y: i32,
                width: i32,
                height: i32,
                flags: u32,
            ) -> i32;
        }
        const SWP_NOSIZE: u32 = 1;
        const SWP_NOZORDER: u32 = 4;
        if let Ok(handle) = creation.window_handle()
            && let RawWindowHandle::Win32(win) = handle.as_raw()
        {
            let hwnd = win.hwnd.get();
            let mut bounds = Bounds::default();
            // SAFETY: the handle is this window's, and `bounds` is a live
            // RECT for Windows to fill.
            unsafe {
                if GetWindowRect(hwnd, &mut bounds) == 0 {
                    return;
                }
                let title_bar = Point {
                    x: bounds.left.midpoint(bounds.right),
                    y: bounds.top + 16,
                };
                // With flags 0, no monitor at the point gives 0.
                if MonitorFromPoint(title_bar, 0) == 0 {
                    SetWindowPos(hwnd, 0, 100, 100, 0, 0, SWP_NOSIZE | SWP_NOZORDER);
                }
            }
        }
    }
}

/// The local date and time at `time`.
#[cfg(windows)]
pub(crate) fn local_time(time: std::time::SystemTime) -> Option<jiff::civil::DateTime> {
    #[repr(C)]
    #[derive(Default)]
    struct SystemTime {
        year: u16,
        month: u16,
        day_of_week: u16,
        day: u16,
        hour: u16,
        minute: u16,
        second: u16,
        milliseconds: u16,
    }
    #[link(name = "kernel32.dll", kind = "raw-dylib")]
    unsafe extern "system" {
        fn FileTimeToSystemTime(file_time: *const u64, system_time: *mut SystemTime) -> i32;
        fn SystemTimeToTzSpecificLocalTime(
            time_zone: *const std::ffi::c_void,
            universal: *const SystemTime,
            local: *mut SystemTime,
        ) -> i32;
    }
    // FILETIME counts 100 ns from 1601, which is this long before 1970.
    const UNIX_EPOCH: u64 = 116_444_736_000_000_000;
    let since = time.duration_since(std::time::UNIX_EPOCH).ok()?;
    let ticks = UNIX_EPOCH.checked_add(u64::try_from(since.as_nanos() / 100).ok()?)?;
    let (mut universal, mut local) = (SystemTime::default(), SystemTime::default());
    // SAFETY: each pointer refers to a live value of the size Windows expects,
    // and a null time zone means the current one.
    let converted = unsafe {
        FileTimeToSystemTime(&ticks, &mut universal) != 0
            && SystemTimeToTzSpecificLocalTime(std::ptr::null(), &universal, &mut local) != 0
    };
    if !converted {
        return None;
    }
    let part = |value: u16| i8::try_from(value).ok();
    jiff::civil::DateTime::new(
        i16::try_from(local.year).ok()?,
        part(local.month)?,
        part(local.day)?,
        part(local.hour)?,
        part(local.minute)?,
        part(local.second)?,
        0,
    )
    .ok()
}

/// The date and time at `time` in UTC, where the app only runs for tests.
#[cfg(not(windows))]
pub(crate) fn local_time(time: std::time::SystemTime) -> Option<jiff::civil::DateTime> {
    let timestamp = jiff::Timestamp::try_from(time).ok()?;
    Some(jiff::tz::Offset::UTC.to_datetime(timestamp))
}

/// Today's date where the user is.
pub(crate) fn today() -> jiff::civil::Date {
    local_time(std::time::SystemTime::now())
        .map_or(jiff::civil::date(2000, 1, 1), |time| time.date())
}

/// The contents of a font file in the Windows font folder, kept for the rest
/// of the run. Each file is opened once, however often it is asked for.
///
/// On Windows the file is mapped read-only and stays open without write
/// sharing, so its contents can't change while egui reads them. Elsewhere,
/// where the desktop app only runs for tests, the file is read into memory.
pub(crate) fn system_font(filename: &'static str) -> Option<&'static [u8]> {
    type Opened = (&'static str, Option<&'static [u8]>);
    static OPENED: Mutex<Vec<Opened>> = Mutex::new(Vec::new());
    let mut opened = OPENED.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(&(_, data)) = opened.iter().find(|(name, _)| *name == filename) {
        return data;
    }
    let data = std::env::var_os("WINDIR")
        .and_then(|root| map_file(&std::path::Path::new(&root).join("Fonts").join(filename)));
    opened.push((filename, data));
    data
}

#[cfg(windows)]
fn map_file(path: &std::path::Path) -> Option<&'static [u8]> {
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::io::AsRawHandle;
    #[link(name = "kernel32.dll", kind = "raw-dylib")]
    unsafe extern "system" {
        fn CreateFileMappingW(
            file: *mut std::ffi::c_void,
            attributes: *const std::ffi::c_void,
            protect: u32,
            size_high: u32,
            size_low: u32,
            name: *const u16,
        ) -> *mut std::ffi::c_void;
        fn MapViewOfFile(
            mapping: *mut std::ffi::c_void,
            access: u32,
            offset_high: u32,
            offset_low: u32,
            size: usize,
        ) -> *const u8;
        fn CloseHandle(handle: *mut std::ffi::c_void) -> i32;
    }
    const FILE_SHARE_READ: u32 = 1;
    const PAGE_READONLY: u32 = 2;
    const FILE_MAP_READ: u32 = 4;

    let file = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(path)
        .ok()?;
    let len = usize::try_from(file.metadata().ok()?.len()).ok()?;
    if len == 0 {
        return None;
    }
    // SAFETY: the mapping covers the whole file, which stays open without
    // write sharing for the rest of the run, so the view stays valid and its
    // bytes don't change. The view is never unmapped.
    unsafe {
        let mapping = CreateFileMappingW(
            file.as_raw_handle(),
            std::ptr::null(),
            PAGE_READONLY,
            0,
            0,
            std::ptr::null(),
        );
        if mapping.is_null() {
            return None;
        }
        let view = MapViewOfFile(mapping, FILE_MAP_READ, 0, 0, 0);
        // The view keeps the mapping alive after its handle is closed.
        CloseHandle(mapping);
        if view.is_null() {
            return None;
        }
        std::mem::forget(file);
        Some(std::slice::from_raw_parts(view, len))
    }
}

#[cfg(not(windows))]
fn map_file(path: &std::path::Path) -> Option<&'static [u8]> {
    std::fs::read(path)
        .ok()
        .map(|data| &*Box::leak(data.into_boxed_slice()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_time_is_within_a_day_of_utc() {
        let now = std::time::SystemTime::now();
        let local = local_time(now).unwrap();
        let utc = jiff::tz::Offset::UTC.to_datetime(jiff::Timestamp::try_from(now).unwrap());
        let offset = local.duration_since(utc).as_secs().abs();
        assert!(offset <= 14 * 3600, "{local} against {utc}");
    }
}
