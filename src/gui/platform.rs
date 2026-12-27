//! The app icon, and the rounded corners of the window on Windows 11.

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
