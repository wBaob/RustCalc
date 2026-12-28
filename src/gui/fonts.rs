//! The Segoe faces from Windows and the embedded calculator icon font.
//!
//! The Segoe files are mapped from the Windows font folder instead of being
//! read into memory. egui then reads the glyphs straight from the file pages,
//! which Windows shares between processes, so the fonts cost no private memory
//! and no second copy is made when the glyph tables are parsed.

use eframe::egui::{Context, FontData, FontDefinitions, FontFamily};
use std::sync::Arc;

pub(crate) fn configure_fonts(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    let fallback = fonts.families[&FontFamily::Proportional].clone();
    fonts.font_data.insert(
        "calculator-icons".into(),
        Arc::new(FontData::from_static(include_bytes!(
            "assets/calculator-icons.ttf"
        ))),
    );
    for (filename, label) in [
        ("segoeui.ttf", "segoe-ui"),
        ("seguisb.ttf", "segoe-semibold"),
        // Windows 11's icons, then Windows 10's, which has no SegoeIcons.ttf.
        // The menu and window buttons use glyphs from these.
        ("SegoeIcons.ttf", "segoe-icons"),
        ("segmdl2.ttf", "segoe-mdl2"),
    ] {
        if let Some(data) = crate::platform::system_font(filename) {
            fonts
                .font_data
                .insert(label.into(), Arc::new(FontData::from_static(data)));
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
    for name in ["segoe-icons", "segoe-mdl2"] {
        if fonts.font_data.contains_key(name) {
            icons.push(name.to_owned());
            break;
        }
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
    if let Some(data) = crate::platform::system_font("segoeuil.ttf") {
        ctx.add_font(FontInsert::new(
            "segoe-light",
            FontData::from_static(data),
            vec![InsertFontFamily {
                family: FontFamily::Name("Light".into()),
                priority: FontPriority::Highest,
            }],
        ));
        // The added font is active at the start of the next egui pass.
        ctx.request_discard("load converter font");
    }
}
