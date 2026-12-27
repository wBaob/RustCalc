//! The Segoe faces from Windows and the embedded calculator icon font.

use eframe::egui::{Context, FontData, FontDefinitions, FontFamily};
use std::sync::Arc;

pub(crate) fn configure_fonts(ctx: &Context) {
    // Rasterize glyphs as the active view requests them.
    ctx.options_mut(|options| options.preload_font_glyphs = false);
    let mut fonts = FontDefinitions::default();
    let fallback = fonts.families[&FontFamily::Proportional].clone();
    fonts.font_data.insert(
        "calculator-icons".into(),
        Arc::new(FontData::from_static(include_bytes!(
            "assets/calculator-icons.ttf"
        ))),
    );
    let system_root = std::env::var_os("WINDIR").map(std::path::PathBuf::from);
    if let Some(root) = system_root {
        for (filename, label) in [
            ("segoeui.ttf", "segoe-ui"),
            ("seguisb.ttf", "segoe-semibold"),
            ("SegoeIcons.ttf", "segoe-icons"),
        ] {
            if let Ok(data) = std::fs::read(root.join("Fonts").join(filename)) {
                fonts
                    .font_data
                    .insert(label.into(), Arc::new(FontData::from_owned(data)));
            }
        }
    }
    let family = |first: &str| {
        let mut faces = fallback.clone();
        if fonts.font_data.contains_key(first) {
            faces.insert(0, first.to_owned());
        }
        faces
    };
    let mut proportional = family("segoe-ui");
    let light = fallback.clone();
    fonts
        .families
        .insert(FontFamily::Name("Light".into()), light);
    let bold = family("segoe-semibold");
    let mut icons = vec!["calculator-icons".to_owned()];
    if fonts.font_data.contains_key("segoe-icons") {
        icons.push("segoe-icons".to_owned());
    }
    proportional.extend(icons.iter().cloned());
    fonts
        .families
        .insert(FontFamily::Proportional, proportional);
    fonts
        .families
        .insert(FontFamily::Name("Segoe Semibold".into()), bold);
    fonts
        .families
        .insert(FontFamily::Name("Calculator Icons".into()), icons);
    ctx.set_fonts(fonts);
}

// The light face is used exclusively by converter amounts.
pub(crate) fn load_converter_font(ctx: &Context) {
    use eframe::egui::epaint::text::{FontInsert, FontPriority, InsertFontFamily};
    let path = std::env::var_os("WINDIR")
        .map(std::path::PathBuf::from)
        .map(|root| root.join("Fonts").join("segoeuil.ttf"));
    if let Some(data) = path.and_then(|path| std::fs::read(path).ok()) {
        ctx.add_font(FontInsert::new(
            "segoe-light",
            FontData::from_owned(data),
            vec![InsertFontFamily {
                family: FontFamily::Name("Light".into()),
                priority: FontPriority::Highest,
            }],
        ));
        // The added font is active at the start of the next egui pass.
        ctx.request_discard("load converter font");
    }
}
