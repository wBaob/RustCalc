//! Drawing primitives shared by every page: colors, keys and labels.

use crate::locale::{decimal, tr};
use eframe::egui::text::LayoutJob;
use eframe::egui::{
    self, Align, Align2, Color32, FontFamily, FontId, Pos2, Rect, Sense, Ui, Vec2, WidgetInfo,
};

#[derive(Clone, Copy)]
pub(crate) struct Palette {
    pub(crate) bg: Color32,
    pub(crate) layered: Color32,
    pub(crate) button: Color32,
    pub(crate) number: Color32,
    pub(crate) motion: Color32,
    pub(crate) accent: Color32,
    pub(crate) accent_hover: Color32,
    pub(crate) ink: Color32,
    pub(crate) secondary: Color32,
    pub(crate) muted: Color32,
    pub(crate) border: Color32,
    pub(crate) on_accent: Color32,
}

impl Palette {
    pub(crate) fn new(dark: bool) -> Self {
        if dark {
            Self {
                bg: Color32::from_gray(32),
                layered: Color32::from_gray(43),
                button: Color32::from_gray(50),
                number: Color32::from_gray(59),
                motion: Color32::from_gray(69),
                accent: Color32::from_rgb(76, 194, 255),
                accent_hover: Color32::from_rgb(60, 168, 212),
                ink: Color32::WHITE,
                secondary: Color32::from_gray(195),
                muted: Color32::from_gray(125),
                border: Color32::from_gray(48),
                on_accent: Color32::from_gray(16),
            }
        } else {
            Self {
                bg: Color32::from_rgb(243, 243, 243),
                layered: Color32::from_gray(249),
                button: Color32::from_gray(249),
                number: Color32::WHITE,
                motion: Color32::from_gray(234),
                accent: Color32::from_rgb(0, 103, 192),
                accent_hover: Color32::from_rgb(0, 91, 169),
                ink: Color32::from_gray(24),
                secondary: Color32::from_gray(78),
                muted: Color32::from_gray(152),
                border: Color32::from_gray(230),
                on_accent: Color32::WHITE,
            }
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) enum Tone {
    Clear,
    Fill,
    Number,
    Accent,
    Disabled,
}

pub(crate) struct Face<'a> {
    pub(crate) text: &'a str,
    pub(crate) name: &'a str,
    pub(crate) size: f32,
    pub(crate) icon: bool,
    pub(crate) leading_icon: Option<&'a str>,
}

pub(crate) fn caption<'a>(text: &'a str, name: &'a str, size: f32) -> Face<'a> {
    Face {
        text,
        name,
        size,
        icon: false,
        leading_icon: None,
    }
}

pub(crate) fn glyph<'a>(text: &'a str, name: &'a str, size: f32) -> Face<'a> {
    Face {
        icon: true,
        ..caption(text, name, size)
    }
}

pub(crate) fn nav_face<'a>(text: &'a str, symbol: &'a str) -> Face<'a> {
    Face {
        leading_icon: Some(symbol),
        ..caption(text, text, 14.0)
    }
}

pub(crate) fn control(
    ui: &mut Ui,
    bounds: Rect,
    face: Face<'_>,
    tone: Tone,
    palette: Palette,
) -> bool {
    let face = Face {
        text: tr(face.text),
        name: tr(face.name),
        ..face
    };
    let enabled = !matches!(tone, Tone::Disabled);
    let id = ui.make_persistent_id((face.name, bounds.min.x.to_bits(), bounds.min.y.to_bits()));
    let response = ui.interact(
        bounds,
        id,
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    response.widget_info(|| WidgetInfo::labeled(egui::Role::Button, enabled, face.name));
    if ui.is_rect_visible(bounds) {
        let fill = match (tone, response.hovered() || response.has_focus()) {
            (Tone::Accent, true) => palette.accent_hover,
            (Tone::Accent, false) => palette.accent,
            (Tone::Disabled, _) | (Tone::Clear, false) => Color32::TRANSPARENT,
            (_, true) => palette.motion,
            (Tone::Number, false) => palette.number,
            (Tone::Fill, false) => palette.button,
        };
        let border = if matches!(tone, Tone::Number | Tone::Fill) {
            egui::Stroke::new(1.0_f32, palette.border)
        } else {
            egui::Stroke::NONE
        };
        ui.painter()
            .rect(bounds, 4.0, fill, border, egui::StrokeKind::Inside);
        let color = match tone {
            Tone::Accent => palette.on_accent,
            Tone::Disabled => palette.muted,
            _ => palette.ink,
        };
        if let Some(icon) = face.leading_icon {
            ui.painter().text(
                bounds.left_center() + Vec2::new(20.0, 0.0),
                Align2::CENTER_CENTER,
                icon,
                icon_font(16.0),
                color,
            );
            ui.painter().text(
                bounds.left_center() + Vec2::new(45.0, 0.0),
                Align2::LEFT_CENTER,
                face.text,
                font(face.size),
                color,
            );
        } else {
            ui.painter().text(
                bounds.center()
                    + Vec2::new(
                        0.0,
                        if face.size == 18.0 || matches!(tone, Tone::Fill) && face.icon {
                            1.0
                        } else {
                            0.0
                        },
                    ),
                Align2::CENTER_CENTER,
                face.text,
                if face.icon {
                    icon_font(face.size)
                } else {
                    font(if face.text.chars().count() > 5 {
                        face.size
                            .min(bounds.width() / (face.text.chars().count() as f32 * 0.6))
                    } else {
                        face.size
                    })
                },
                color,
            );
        }
        if response.has_focus() && !response.hovered() {
            ui.painter().rect_stroke(
                bounds.shrink(2.0),
                4.0,
                egui::Stroke::new(1.0_f32, palette.secondary),
                egui::StrokeKind::Inside,
            );
        }
    }
    let activated = response.clicked();
    if face.name != face.text && enabled {
        response.on_hover_text(face.name);
    }
    #[cfg(test)]
    if enabled && ui.is_rect_visible(bounds) {
        crate::app::desktop_tests::CONTROLS
            .with_borrow_mut(|v| v.push((face.name.to_owned(), bounds.center(), activated)));
    }
    enabled && activated
}

pub(crate) fn label(
    ui: &mut Ui,
    bounds: Rect,
    text: &str,
    font: FontId,
    color: Color32,
    align: Align2,
) {
    let text = tr(text);
    let response = ui.interact(
        bounds,
        ui.scope_id()
            .with((bounds.min.x.to_bits(), bounds.min.y.to_bits(), "label")),
        Sense::hover(),
    );
    response.widget_info(|| WidgetInfo::labeled(egui::Role::Label, true, text));
    ui.painter()
        .with_clip_rect(bounds)
        .text(align.pos_in_rect(&bounds), align, text, font, color);
}

/// An entry of history or memory: right aligned, with the expression, if any,
/// above the value. Returns whether it was clicked.
pub(crate) fn entry(ui: &mut Ui, expression: Option<&str>, value: &str, size: f32) -> bool {
    // The value in full strength over a dimmer expression.
    let color = ui.visuals().strong_text_color();
    let width = ui.available_width();
    let galleys: Vec<_> = expression
        .map(|text| (text, false))
        .into_iter()
        .chain([(value, true)])
        .map(|(text, number)| {
            let color = if number {
                color
            } else {
                color.gamma_multiply(0.7)
            };
            let mut job = LayoutJob::simple(text.to_owned(), font(size), color, width - 12.0);
            // A long number breaks between any two digits, not at its point.
            job.wrap.break_anywhere = number;
            job.halign = Align::RIGHT;
            ui.painter().layout_job(job)
        })
        .collect();
    let height: f32 = galleys.iter().map(|galley| galley.size().y).sum();
    let (area, response) = ui.allocate_exact_size(Vec2::new(width, height + 12.0), Sense::click());
    response.widget_info(|| {
        let text = expression.map_or_else(|| value.to_owned(), |e| format!("{e}\n{value}"));
        WidgetInfo::labeled(egui::Role::Button, true, text)
    });
    if response.hovered() || response.has_focus() {
        ui.painter()
            .rect_filled(area, 4.0, ui.visuals().widgets.hovered.weak_bg_fill);
    }
    let mut top = area.top() + 6.0;
    for galley in galleys {
        let height = galley.size().y;
        ui.painter()
            .galley(Pos2::new(area.right() - 6.0, top), galley, color);
        top += height;
    }
    response.clicked()
}

pub(crate) fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
    Rect::from_min_size(Pos2::new(x, y), Vec2::new(width.max(0.0), height.max(0.0)))
}

/// Localizes an ASCII number or equation: the decimal separator, and − for
/// the minus sign.
pub(crate) fn localized(value: &str) -> String {
    decimal(&value.replace('-', "−"))
}

/// Groups the integer digits of an ASCII number as the display language
/// does, then localizes it.
pub(crate) fn group_number(value: &str) -> String {
    localized(&rustcalc::format::group_digits(
        value,
        crate::locale::group_separator(),
    ))
}

pub(crate) fn font(points: f32) -> FontId {
    FontId::proportional(points)
}
pub(crate) fn semibold(points: f32) -> FontId {
    FontId::new(points, FontFamily::Name("Segoe Semibold".into()))
}
pub(crate) fn icon_font(points: f32) -> FontId {
    FontId::new(points, FontFamily::Name("Calculator Icons".into()))
}

pub(crate) fn grid_cell(bounds: Rect, index: usize, columns: usize, rows: usize, gap: f32) -> Rect {
    let width = (bounds.width() - (columns - 1) as f32 * gap) / columns as f32;
    let height = (bounds.height() - (rows - 1) as f32 * gap) / rows as f32;
    rect(
        bounds.left() + (index % columns) as f32 * (width + gap),
        bounds.top() + (index / columns) as f32 * (height + gap),
        width,
        height,
    )
}
