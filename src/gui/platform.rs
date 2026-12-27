//! Windows integration: the app icon and the window's rounded corners.

#[cfg(windows)]
fn installed_icon(size: u32) -> Option<image::DynamicImage> {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetPackagesByPackageFamily(
            family: *const u16,
            count: *mut u32,
            names: *mut *mut u16,
            len: *mut u32,
            buf: *mut u16,
        ) -> u32;
        fn GetPackagePathByFullName(name: *const u16, len: *mut u32, path: *mut u16) -> u32;
    }
    let family: Vec<_> = "Microsoft.WindowsCalculator_8wekyb3d8bbwe\0"
        .encode_utf16()
        .collect();
    let mut names = [std::ptr::null_mut(); 16];
    let mut buf = [0u16; 4096];
    let mut count = names.len() as u32;
    let mut len = buf.len() as u32;
    // The returned names point into buf, which stays alive through the path lookup.
    if unsafe {
        GetPackagesByPackageFamily(
            family.as_ptr(),
            &mut count,
            names.as_mut_ptr(),
            &mut len,
            buf.as_mut_ptr(),
        )
    } != 0
    {
        return None;
    }
    for name in names.into_iter().take(count as usize) {
        let mut path = [0u16; 1024];
        let mut len = path.len() as u32;
        if unsafe { GetPackagePathByFullName(name, &mut len, path.as_mut_ptr()) } == 0 {
            let root = String::from_utf16_lossy(&path[..len as usize - 1]);
            let file =
                format!("{root}/Assets/CalculatorAppList.targetsize-{size}_altform-unplated.png");
            if let Ok(img) = image::open(file)
                && img.width() == size
                && img.height() == size
            {
                return Some(img);
            }
        }
    }
    None
}

pub(crate) fn app_icon(size: u32) -> image::DynamicImage {
    #[cfg(windows)]
    if let Some(icon) = installed_icon(size) {
        return icon;
    }
    let fallback: &[u8] = if size == 16 {
        include_bytes!("assets/icon16.png")
    } else {
        include_bytes!("assets/icon32.png")
    };
    image::load_from_memory(fallback).unwrap()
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
