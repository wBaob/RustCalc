//! The app icon, the Windows font files, and the rounded corners of the
//! window on Windows 11.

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
