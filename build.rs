//! Gives the Windows executables RustCalc's icon and version details.

fn main() {
    println!("cargo:rerun-if-changed=src/gui/assets/rustcalc.ico");
    // The resource compiler comes with the Windows SDK, so this runs only
    // when building on Windows for Windows.
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut resource = winresource::WindowsResource::new();
        resource
            .set_icon("src/gui/assets/rustcalc.ico")
            .set("ProductName", "RustCalc")
            .set("FileDescription", "RustCalc")
            .set("LegalCopyright", "MIT License");
        if let Err(error) = resource.compile() {
            panic!("Could not add the icon and version details: {error}");
        }
    }
}
