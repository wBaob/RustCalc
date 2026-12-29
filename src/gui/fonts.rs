//! The faces from Windows and the embedded calculator icon font.
//!
//! The Windows files are mapped from the font folder instead of being read
//! into memory. egui then reads the glyphs straight from the file pages, which
//! Windows shares between processes, so the fonts cost no private memory and
//! no second copy is made when the glyph tables are parsed.
//!
//! The Windows build carries no other text fonts. Elsewhere, where the app
//! only runs for tests, egui's own stand in.

use eframe::egui::{Context, FontData, FontDefinitions, FontFamily};
use std::sync::Arc;

/// Faces that have what Segoe UI lacks: symbols, then Thai, for the sign of
/// the baht.
const FALLBACKS: [(&str, &str); 2] = [
    ("seguisym.ttf", "segoe-symbols"),
    ("leelawui.ttf", "leelawadee"),
];

pub(crate) fn configure_fonts(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    let built_in = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    fonts.font_data.insert(
        "calculator-icons".into(),
        Arc::new(FontData::from_static(include_bytes!(
            "assets/calculator-icons.ttf"
        ))),
    );
    let mut load = |filename, label: &str| {
        let data = crate::platform::system_font(filename);
        if let Some(data) = data {
            fonts
                .font_data
                .insert(label.into(), Arc::new(FontData::from_static(data)));
        }
        data.is_some()
    };
    // Any plain face serves should Segoe UI be missing.
    let _ = ["segoeui.ttf", "arial.ttf", "tahoma.ttf"]
        .into_iter()
        .any(|filename| load(filename, "segoe-ui"));
    load("seguisb.ttf", "segoe-semibold");
    for (filename, label) in FALLBACKS {
        load(filename, label);
    }
    // Windows 11's icons, then Windows 10's, which has no SegoeIcons.ttf.
    // The menu and window buttons use glyphs from these.
    load("SegoeIcons.ttf", "segoe-icons");
    load("segmdl2.ttf", "segoe-mdl2");

    let mut icons = vec!["calculator-icons".to_owned()];
    for name in ["segoe-icons", "segoe-mdl2"] {
        if fonts.font_data.contains_key(name) {
            icons.push(name.to_owned());
            break;
        }
    }
    // `first`, then Segoe UI and the faces that fill its gaps.
    let family = |first: &str| {
        let mut faces: Vec<String> = Vec::new();
        for name in [first, "segoe-ui"] {
            if fonts.font_data.contains_key(name) && !faces.iter().any(|face| face == name) {
                faces.push(name.to_owned());
            }
        }
        faces.extend(built_in.iter().cloned());
        faces.extend(
            FALLBACKS
                .iter()
                .filter(|(_, label)| fonts.font_data.contains_key(*label))
                .map(|(_, label)| (*label).to_owned()),
        );
        faces
    };
    let regular = family("segoe-ui");
    let bold = family("segoe-semibold");
    let with_icons: Vec<String> = regular.iter().chain(&icons).cloned().collect();
    for (name, faces) in [
        (FontFamily::Proportional, with_icons),
        (FontFamily::Monospace, regular.clone()),
        // Segoe UI until the converter loads the light face.
        (FontFamily::Name("Light".into()), regular),
        (FontFamily::Name("Segoe Semibold".into()), bold),
        (FontFamily::Name("Calculator Icons".into()), icons),
    ] {
        fonts.families.insert(name, faces);
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::FontId;

    /// The Windows build has no fonts but the ones Windows brings, so they
    /// have to cover every symbol the app writes.
    #[cfg(windows)]
    #[test]
    fn windows_fonts_cover_the_symbols_shown() {
        let ctx = Context::default();
        configure_fonts(&ctx);
        let mut output = ctx.run_ui(Default::default(), |_| {});
        output.textures_delta.clear();
        let symbols = "©«»°±²³µ·¹×÷ÅçłπЁё₁−→≤≥√…•—\u{2009}\u{202f}⁻\
                       £¥€฿₦₩₪₫₮₱₴₸₹₺₼₽₾";
        let missing: Vec<char> = ctx.fonts_mut(|fonts| {
            symbols
                .chars()
                .filter(|&c| !c.is_whitespace() && !fonts.has_glyph(&FontId::proportional(14.0), c))
                .collect()
        });
        assert!(missing.is_empty(), "no glyph for {missing:?}");
    }

    #[test]
    fn every_family_has_a_face() {
        let ctx = Context::default();
        configure_fonts(&ctx);
        let mut output = ctx.run_ui(Default::default(), |_| {});
        output.textures_delta.clear();
        for family in [
            FontFamily::Proportional,
            FontFamily::Monospace,
            FontFamily::Name("Light".into()),
            FontFamily::Name("Segoe Semibold".into()),
            FontFamily::Name("Calculator Icons".into()),
        ] {
            let font = FontId::new(14.0, family.clone());
            let drawn = ctx.fonts_mut(|fonts| {
                fonts.has_glyph(&font, '1') || fonts.has_glyph(&font, '\u{e94e}')
            });
            assert!(drawn, "{family:?}");
        }
    }
}
