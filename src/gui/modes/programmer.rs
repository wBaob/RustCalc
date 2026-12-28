use crate::grid_cell;
use crate::locale::tr;
use crate::{Palette, Tone, caption, control, font, glyph, label, rect, semibold};
use eframe::egui::{self, Align2, Key, Pos2, Rect, Ui, Vec2};
use rustcalc::programmer::{self, Op};

/// The Programmer page: the keypad engine and whether the bit keypad shows.
#[derive(Default)]
pub(crate) struct Programmer {
    engine: programmer::Programmer,
    bits: bool,
}

impl std::ops::Deref for Programmer {
    type Target = programmer::Programmer;
    fn deref(&self) -> &Self::Target {
        &self.engine
    }
}

impl std::ops::DerefMut for Programmer {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.engine
    }
}

impl Programmer {
    pub(crate) fn save(&self, saved: &mut crate::state::Saved) {
        saved.radix = self.radix;
        saved.word_size = self.width;
    }

    pub(crate) fn restore(&mut self, saved: &crate::state::Saved) {
        if matches!(saved.radix, 2 | 8 | 10 | 16) {
            self.radix = saved.radix;
        }
        if matches!(saved.word_size, 8 | 16 | 32 | 64) {
            self.set_width(saved.word_size);
        }
    }

    pub(crate) fn show(&mut self, ui: &mut Ui, palette: Palette, typing: bool) {
        if typing {
            self.keyboard(ui);
        }
        let bounds = ui.max_rect();
        let x = bounds.left();
        let y = bounds.top();
        let w = bounds.width();
        let display = self
            .error
            .map(|error| tr(error.english()).to_owned())
            .unwrap_or_else(|| self.value_in(self.radix));
        let size = (w / (display.chars().count().max(1) as f32 * 0.53)).clamp(13.0, 26.0);
        label(
            ui,
            rect(x + 4.0, y, w - 13.0, 21.0),
            &self.equation,
            font(13.0),
            palette.secondary,
            Align2::RIGHT_CENTER,
        );
        label(
            ui,
            rect(x + 4.0, y + 11.0, w - 13.0, 38.0),
            &display,
            semibold(size),
            palette.ink,
            Align2::RIGHT_CENTER,
        );
        for (i, (name, base)) in [("HEX", 16), ("DEC", 10), ("OCT", 8), ("BIN", 2)]
            .into_iter()
            .enumerate()
        {
            let row = y + 56.0 + 23.0 * i as f32;
            if control(
                ui,
                rect(x + 1.0, row, 42.0, 21.0),
                caption(name, name, 12.0),
                Tone::Clear,
                palette,
            ) {
                self.radix = base;
            }
            if self.radix == base {
                ui.painter()
                    .rect_filled(rect(x, row + 4., 3., 13.), 2., palette.accent);
            }
            let text = self.value_in(base);
            let size = ((w - 53.0) / (text.chars().count().max(1) as f32 * 0.54)).clamp(7.0, 13.0);
            label(
                ui,
                rect(x + 55.0, row, w - 52.0, 21.0),
                &text,
                font(size),
                palette.ink,
                Align2::LEFT_CENTER,
            );
        }
        if !self.bits {
            ui.scope_builder(
                egui::UiBuilder::new().max_rect(rect(x + 3.0, y + 191.0, w - 6.0, 27.0)),
                |ui| {
                    ui.style_mut().override_font_id = Some(font(12.));
                    ui.spacing_mut().button_padding = Vec2::new(8., 6.);
                    ui.horizontal(|ui| {
                        ui.menu_button(format!("\u{f895}   {}   \u{e70d}", tr("Bitwise")), |ui| {
                            for op in [Op::And, Op::Or, Op::Xor, Op::Nand, Op::Nor] {
                                if ui.button(op.name()).clicked() {
                                    self.choose(op);
                                    ui.close();
                                }
                            }
                            if ui.button("NOT").clicked() {
                                self.command("NOT");
                                ui.close();
                            }
                        });
                        ui.menu_button(
                            format!("\u{e301}   {}   \u{e70d}", tr("Bit shift")),
                            |ui| {
                                for (name, op) in [
                                    ("Arithmetic shift", Op::Rsh),
                                    ("Logical shift", Op::LogicalRsh),
                                    ("Rotate", Op::Ror),
                                ] {
                                    if ui.selectable_value(&mut self.shift, op, tr(name)).clicked()
                                    {
                                        ui.close();
                                    }
                                }
                            },
                        );
                    });
                },
            );
        }
        let word = match self.width {
            64 => "QWORD",
            32 => "DWORD",
            16 => "WORD",
            _ => "BYTE",
        };
        let cell = w / 6.;
        for i in 0..5 {
            let b = rect(
                x + cell * [0., 1., 2., 4., 5.][i],
                y + 148.,
                cell * if i == 2 { 2. } else { 1. },
                29.,
            );
            let face = match i {
                0 => glyph("\u{e75f}", "Keypad", 16.),
                1 => glyph("\u{e80a}", "Bits", 16.),
                2 => caption(word, "Word size", 12.),
                3 => caption("MS", "Store", 12.),
                _ => glyph("\u{e61d}", "Memory: recall, right-click to clear", 16.),
            };
            if i == usize::from(self.bits) {
                ui.painter().rect_filled(
                    rect(b.center().x - 8., b.bottom() - 6., 16., 3.),
                    2.,
                    palette.accent,
                );
            }
            if control(
                ui,
                b,
                face,
                if i == 4 && self.memory.is_none() {
                    Tone::Disabled
                } else {
                    Tone::Clear
                },
                palette,
            ) {
                match i {
                    0 => self.bits = false,
                    1 => self.bits = true,
                    2 => {
                        let width = if self.width == 8 { 64 } else { self.width / 2 };
                        self.set_width(width);
                    }
                    3 => self.memory = Some(self.value),
                    _ => {
                        if let Some(v) = self.memory {
                            self.set_value(v)
                        }
                    }
                }
            }
            if i == 4
                && ui
                    .interact(b, ui.scope_id().with("memory-clear"), egui::Sense::hover())
                    .secondary_clicked()
            {
                self.memory = None;
            }
        }
        ui.painter().hline(
            bounds.x_range(),
            y + 178.,
            egui::Stroke::new(1_f32, palette.border),
        );
        let keypad = Rect::from_min_max(Pos2::new(x, y + 219.0), bounds.max - Vec2::new(0.0, 4.0));
        self.show_keypad(ui, bounds, keypad, palette);
    }

    /// The bit grid, or the keypad of operators and digits.
    fn show_keypad(&mut self, ui: &mut Ui, bounds: Rect, keypad: Rect, palette: Palette) {
        let (x, y) = (bounds.left(), bounds.top());
        if self.bits {
            let pad =
                Rect::from_min_max(Pos2::new(x + 2., y + 178.), bounds.max - Vec2::new(2., 4.));
            let cell = pad.width() / 4.;
            let row = pad.height() / 4.;
            for i in 0..64usize {
                let bit = 63 - i;
                let flag = self.value & (1u64 << bit) != 0;
                let enabled = bit < self.width as usize;
                let b = rect(
                    pad.left()
                        + cell * ((i / 4) % 4) as f32
                        + cell * (0.08 + 0.21 * (i % 4) as f32),
                    pad.top() + row * (i / 16) as f32,
                    cell * 0.21,
                    row * 0.60,
                );
                let name = format!("{} {bit}", tr("Bit"));
                let mut colors = palette;
                if flag {
                    colors.ink = palette.accent;
                }
                if control(
                    ui,
                    b,
                    caption("", &name, 18.),
                    if enabled { Tone::Clear } else { Tone::Disabled },
                    colors,
                ) {
                    self.toggle_bit(bit as u32);
                }
                ui.painter().text(
                    b.center(),
                    Align2::CENTER_CENTER,
                    if flag { "1" } else { "0" },
                    semibold(20.),
                    if enabled { colors.ink } else { palette.muted },
                );
                if bit % 4 == 0 {
                    ui.painter().text(
                        b.center() + Vec2::new(0., row * 0.36),
                        Align2::CENTER_CENTER,
                        bit.to_string(),
                        font(12.),
                        palette.secondary,
                    );
                }
            }
        } else {
            let keys = [
                "A", "«", "»", "C", "⌫", "B", "(", ")", "%", "÷", "C₁", "7", "8", "9", "×", "D",
                "4", "5", "6", "−", "E", "1", "2", "3", "+", "F", "±", "0", ".", "=",
            ];
            for (i, text) in keys.into_iter().enumerate() {
                let text = if text == "C" && self.is_entering() {
                    "CE"
                } else {
                    text
                };
                let digit = if text == "C₁" {
                    Some('C')
                } else if text.len() == 1 && text != "C" {
                    text.chars().next().filter(char::is_ascii_hexdigit)
                } else {
                    None
                };
                let tone = if text == "." || digit.is_some_and(|ch| !ch.is_digit(self.radix)) {
                    Tone::Disabled
                } else if text == "=" {
                    Tone::Accent
                } else if digit.is_some() {
                    Tone::Number
                } else {
                    Tone::Fill
                };
                if matches!(tone, Tone::Disabled) {
                    ui.painter()
                        .rect_filled(grid_cell(keypad, i, 5, 6, 2.), 4., palette.layered);
                }
                let face = match text {
                    "«" => glyph("\u{f88e}", text, 14.),
                    "»" => glyph("\u{f88f}", text, 14.),
                    "±" => glyph("\u{f898}", text, 14.),
                    "÷" => glyph("\u{e94a}", text, 14.),
                    "×" => glyph("\u{e947}", text, 14.),
                    "−" => glyph("\u{e949}", text, 14.),
                    "+" => glyph("\u{e948}", text, 14.),
                    "=" => glyph("\u{e94e}", text, 14.),
                    _ if digit.is_some_and(|c| c.is_ascii_digit()) => caption(text, text, 18.),
                    "⌫" => glyph("\u{e94f}", "Backspace", 14.0),
                    "C₁" => caption("C", "Hexadecimal C", 14.0),
                    _ => caption(text, text, 14.0),
                };
                if control(ui, grid_cell(keypad, i, 5, 6, 2.0), face, tone, palette) {
                    if let Some(ch) = digit {
                        self.digit(ch);
                    } else {
                        self.command(text);
                    }
                }
            }
        }
    }

    fn keyboard(&mut self, ui: &Ui) {
        // Enter on a button that has focus presses that button.
        let focused = ui.memory(|m| m.focused().is_some());
        for event in ui.input(|i| i.events.clone()) {
            match event {
                egui::Event::Text(text) => {
                    let mut chars = text.chars();
                    if let (Some(ch), None) = (chars.next(), chars.next()) {
                        if ch.is_ascii_hexdigit() {
                            self.digit(ch);
                        } else {
                            self.command(&text);
                        }
                    }
                }
                egui::Event::Key {
                    key: Key::Enter,
                    pressed: true,
                    ..
                } if !focused => self.command("="),
                // The base and word size keys of Windows Calculator.
                egui::Event::Key {
                    key: Key::F5,
                    pressed: true,
                    ..
                } => self.radix = 16,
                egui::Event::Key {
                    key: Key::F6,
                    pressed: true,
                    ..
                } => self.radix = 10,
                egui::Event::Key {
                    key: Key::F7,
                    pressed: true,
                    ..
                } => self.radix = 8,
                egui::Event::Key {
                    key: Key::F8,
                    pressed: true,
                    ..
                } => self.radix = 2,
                egui::Event::Key {
                    key: key @ (Key::F12 | Key::F2 | Key::F3 | Key::F4),
                    pressed: true,
                    ..
                } => self.set_width(match key {
                    Key::F12 => 64,
                    Key::F2 => 32,
                    Key::F3 => 16,
                    _ => 8,
                }),
                egui::Event::Key {
                    key: Key::Backspace,
                    pressed: true,
                    ..
                } => self.command("⌫"),
                egui::Event::Key {
                    key: Key::Escape,
                    pressed: true,
                    ..
                } => self.command("C"),
                egui::Event::Key {
                    key: Key::Delete,
                    pressed: true,
                    ..
                } => self.command("CE"),
                egui::Event::Copy => ui
                    .ctx()
                    .copy_text(self.value_in(self.radix).replace(' ', "")),
                // An overflow shows on the display; other text is ignored.
                egui::Event::Paste(text) => _ = self.engine.paste(&text),
                egui::Event::Key {
                    key: key @ (Key::M | Key::R | Key::L),
                    pressed: true,
                    modifiers,
                    ..
                } if modifiers.command => match key {
                    Key::M => self.engine.memory = Some(self.value),
                    Key::R => {
                        if let Some(v) = self.memory {
                            self.set_value(v)
                        }
                    }
                    _ => self.engine.memory = None,
                },
                _ => {}
            }
        }
    }
}
