use crate::locale::tr;
use crate::modes::grid_cell;
use crate::{caption, control, font, glyph, label, rect, semibold, Palette, Tone};
use eframe::egui::{self, Align2, Key, Pos2, Rect, Ui, Vec2};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Op {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    And,
    Or,
    Xor,
    Nand,
    Nor,
    Lsh,
    Rsh,
    LogicalRsh,
    Rol,
    Ror,
}

impl Op {
    fn name(self) -> &'static str {
        match self {
            Self::Add => "+",
            Self::Sub => "−",
            Self::Mul => "×",
            Self::Div => "÷",
            Self::Mod => "mod",
            Self::And => "AND",
            Self::Or => "OR",
            Self::Xor => "XOR",
            Self::Nand => "NAND",
            Self::Nor => "NOR",
            Self::Lsh => "«",
            Self::Rsh => "»",
            Self::LogicalRsh => ">>>",
            Self::Rol => "RoL",
            Self::Ror => "RoR",
        }
    }

    fn apply(self, left: u64, right: u64, width: u32) -> Result<u64, &'static str> {
        let amount = (right % u64::from(width)) as u32;
        let a = signed(left, width);
        let b = signed(right, width);
        let value = match self {
            Self::Add => left.wrapping_add(right),
            Self::Sub => left.wrapping_sub(right),
            Self::Mul => left.wrapping_mul(right),
            Self::Div | Self::Mod if right == 0 => return Err("Cannot divide by zero"),
            Self::Div => a.wrapping_div(b) as u64,
            Self::Mod => a.wrapping_rem(b) as u64,
            Self::And => left & right,
            Self::Or => left | right,
            Self::Xor => left ^ right,
            Self::Nand => !(left & right),
            Self::Nor => !(left | right),
            Self::Lsh => left << amount,
            Self::Rsh => (a >> amount) as u64,
            Self::LogicalRsh => left >> amount,
            Self::Rol if amount > 0 => (left << amount) | (left >> (width - amount)),
            Self::Ror if amount > 0 => (left >> amount) | (left << (width - amount)),
            Self::Rol | Self::Ror => left,
        };
        Ok(value & mask(width))
    }
}
fn signed(value: u64, width: u32) -> i64 {
    ((value << (64 - width)) as i64) >> (64 - width)
}
fn mask(width: u32) -> u64 {
    u64::MAX >> (64 - width)
}

pub(crate) struct Programmer {
    value: u64,
    radix: u32,
    width: u32,
    pending: Option<(u64, Op)>,
    repeat: Option<(u64, Op)>,
    waiting: bool,
    replace: bool,
    equation: String,
    error: Option<&'static str>,
    memory: Option<u64>,
    bits: bool,
    shift: Op,
}

impl Default for Programmer {
    fn default() -> Self {
        Self {
            value: 0,
            radix: 10,
            width: 64,
            pending: None,
            repeat: None,
            waiting: false,
            replace: false,
            equation: String::new(),
            error: None,
            memory: None,
            bits: false,
            shift: Op::Rsh,
        }
    }
}

impl Programmer {
    pub(crate) fn show(&mut self, ui: &mut Ui, palette: Palette) {
        self.keyboard(ui);
        let bounds = ui.max_rect();
        let x = bounds.left();
        let y = bounds.top();
        let w = bounds.width();
        let display = self
            .error
            .map(str::to_owned)
            .unwrap_or_else(|| self.value_in(self.radix));
        let size = (w / (display.chars().count().max(1) as f32 * 0.53)).clamp(13.0, 35.0);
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
            rect(x + 4.0, y + 20.0, w - 13.0, 42.0),
            &display,
            semibold(size),
            palette.ink,
            Align2::RIGHT_CENTER,
        );
        for (i, (name, base)) in [("HEX", 16), ("DEC", 10), ("OCT", 8), ("BIN", 2)]
            .into_iter()
            .enumerate()
        {
            let row = y + 63.0 + 22.0 * i as f32;
            if control(
                ui,
                rect(x + 2.0, row, 42.0, 21.0),
                caption(name, name, 12.0),
                if base == self.radix {
                    Tone::Number
                } else {
                    Tone::Clear
                },
                palette,
            ) {
                self.radix = base;
            }
            let text = self.value_in(base);
            let size = ((w - 53.0) / (text.chars().count().max(1) as f32 * 0.54)).clamp(7.0, 13.0);
            label(
                ui,
                rect(x + 48.0, row, w - 52.0, 21.0),
                &text,
                font(size),
                palette.ink,
                Align2::LEFT_CENTER,
            );
        }
        ui.scope_builder(
            egui::UiBuilder::new().max_rect(rect(x + 3.0, y + 154.0, w - 6.0, 27.0)),
            |ui| {
                ui.horizontal(|ui| {
                    ui.menu_button(tr("Bitwise"), |ui| {
                        for op in [Op::And, Op::Or, Op::Xor, Op::Nand, Op::Nor] {
                            if ui.button(op.name()).clicked() {
                                self.choose(op);
                                ui.close_menu();
                            }
                        }
                        if ui.button("NOT").clicked() {
                            self.command("NOT");
                            ui.close_menu();
                        }
                    });
                    ui.menu_button(tr("Bit shift"), |ui| {
                        for (name, op) in [
                            ("Arithmetic shift", Op::Rsh),
                            ("Logical shift", Op::LogicalRsh),
                            ("Rotate", Op::Ror),
                        ] {
                            if ui.selectable_value(&mut self.shift, op, tr(name)).clicked() {
                                ui.close_menu();
                            }
                        }
                    });
                });
            },
        );
        let word = match self.width {
            64 => "QWORD",
            32 => "DWORD",
            16 => "WORD",
            _ => "BYTE",
        };
        for (i, (title, name)) in [
            (if self.bits { "Keypad" } else { "Bits" }, "Change keypad"),
            (word, "Word size"),
            ("MS", "Store"),
            ("MR", "Recall"),
            ("MC", "Clear memory"),
        ]
        .into_iter()
        .enumerate()
        {
            let cell = w / 5.0;
            if control(
                ui,
                rect(x + i as f32 * cell, y + 182.0, cell, 26.0),
                caption(title, name, 12.0),
                Tone::Clear,
                palette,
            ) {
                match i {
                    0 => self.bits = !self.bits,
                    1 => self.set_width(match self.width {
                        64 => 32,
                        32 => 16,
                        16 => 8,
                        _ => 64,
                    }),
                    2 => self.memory = Some(self.value),
                    3 => {
                        if let Some(n) = self.memory {
                            self.set_value(n);
                        }
                    }
                    _ => self.memory = None,
                }
            }
        }
        let keypad = Rect::from_min_max(Pos2::new(x, y + 213.0), bounds.max - Vec2::new(0.0, 4.0));
        if self.bits {
            let count = self.width as usize;
            for i in 0..count {
                let bit = count - 1 - i;
                let flag = self.value & (1u64 << bit) != 0;
                let name = format!("{} {bit}", if crate::russian() { "Бит" } else { "Bit" });
                if control(
                    ui,
                    grid_cell(keypad, i, 8, count / 8, 2.0),
                    caption(if flag { "1" } else { "0" }, &name, 14.0),
                    if flag { Tone::Accent } else { Tone::Fill },
                    palette,
                ) {
                    self.value ^= 1u64 << bit;
                    self.error = None;
                    self.waiting = false;
                }
            }
        } else {
            let keys = [
                "A", "«", "»", "C", "⌫", "B", "NOT", "AND", "%", "÷", "C₁", "7", "8", "9", "×",
                "D", "4", "5", "6", "−", "E", "1", "2", "3", "+", "F", "±", "0", "CE", "=",
            ];
            for (i, text) in keys.into_iter().enumerate() {
                let digit = if text == "C₁" {
                    Some('C')
                } else if text.len() == 1 && text != "C" {
                    text.chars().next().filter(char::is_ascii_hexdigit)
                } else {
                    None
                };
                let tone = if digit.is_some_and(|ch| !ch.is_digit(self.radix)) {
                    Tone::Disabled
                } else if text == "=" {
                    Tone::Accent
                } else if digit.is_some() {
                    Tone::Number
                } else {
                    Tone::Fill
                };
                let face = match text {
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
                } => self.equals(),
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
                egui::Event::Paste(text) => {
                    let text = text.trim().replace([' ', ','], "");
                    let parsed = if self.radix == 10 {
                        text.parse::<i64>().map(|v| v as u64)
                    } else {
                        u64::from_str_radix(&text, self.radix)
                    };
                    if let Ok(value) = parsed {
                        self.set_value(value);
                    }
                }
                _ => {}
            }
        }
    }

    fn set_value(&mut self, value: u64) {
        self.value = value & mask(self.width);
        self.replace = true;
        self.waiting = false;
        self.error = None;
    }

    fn set_width(&mut self, width: u32) {
        let signed_decimal = self.radix == 10;
        let current = if signed_decimal {
            signed(self.value, self.width) as u64
        } else {
            self.value
        };
        self.width = width;
        self.set_value(current);
        self.pending = None;
        self.repeat = None;
        self.equation.clear();
    }

    fn digit(&mut self, ch: char) {
        if let Some(digit) = ch.to_digit(self.radix) {
            let had_error = self.error.take().is_some();
            if self.waiting || self.replace || had_error {
                self.value = 0;
                self.waiting = false;
                self.replace = false;
                self.repeat = None;
            }
            let max = if self.radix == 10 {
                mask(self.width) >> 1
            } else {
                mask(self.width)
            };
            if let Some(value) = self
                .value
                .checked_mul(u64::from(self.radix))
                .and_then(|v| v.checked_add(u64::from(digit)))
                .filter(|&v| v <= max)
            {
                self.value = value;
            }
        }
    }

    fn choose(&mut self, op: Op) {
        if self.error.is_some() {
            return;
        }
        if self.pending.is_some() && !self.waiting {
            self.equals();
        }
        if self.error.is_some() {
            return;
        }
        self.pending = Some((self.value, op));
        self.equation = format!("{} {}", self.value_in(self.radix), op.name());
        self.waiting = true;
        self.repeat = None;
    }

    fn equals(&mut self) {
        if self.error.is_some() {
            return;
        }
        let operation = self
            .pending
            .take()
            .map(|(left, op)| (left, self.value, op))
            .or_else(|| self.repeat.map(|(right, op)| (self.value, right, op)));
        if let Some((left, right, op)) = operation {
            self.equation = format!(
                "{} {} {} =",
                number(left, self.radix, self.width),
                op.name(),
                number(right, self.radix, self.width)
            );
            match op.apply(left, right, self.width) {
                Ok(v) => {
                    self.set_value(v);
                    self.repeat = Some((right, op));
                }
                Err(error) => {
                    self.error = Some(error);
                    self.repeat = None;
                }
            }
        }
    }

    fn command(&mut self, key: &str) {
        match key {
            "=" => self.equals(),
            "CE" => {
                self.set_value(0);
                self.replace = false;
            }
            "C" => {
                self.set_value(0);
                self.pending = None;
                self.repeat = None;
                self.equation.clear();
                self.replace = false;
            }
            "⌫" if !self.waiting && !self.replace && self.error.is_none() => {
                self.value /= u64::from(self.radix)
            }
            "±" => self.set_value(0u64.wrapping_sub(self.value)),
            "NOT" => self.set_value(!self.value),
            "+" => self.choose(Op::Add),
            "−" | "-" => self.choose(Op::Sub),
            "×" | "*" => self.choose(Op::Mul),
            "÷" | "/" => self.choose(Op::Div),
            "%" => self.choose(Op::Mod),
            "&" | "AND" => self.choose(Op::And),
            "|" => self.choose(Op::Or),
            "^" => self.choose(Op::Xor),
            "«" | "<" => self.choose(if self.shift == Op::Ror {
                Op::Rol
            } else {
                Op::Lsh
            }),
            "»" | ">" => self.choose(self.shift),
            _ => {}
        }
    }

    fn value_in(&self, radix: u32) -> String {
        number(self.value, radix, self.width)
    }
}

fn number(value: u64, radix: u32, width: u32) -> String {
    let (text, grouping) = match radix {
        16 => (format!("{value:X}"), 4),
        8 => (format!("{value:o}"), 3),
        2 => (format!("{value:b}"), 4),
        _ => return signed(value, width).to_string(),
    };
    let mut output = String::new();
    for (i, ch) in text.chars().enumerate() {
        if i != 0 && (text.len() - i) % grouping == 0 {
            output.push(' ');
        }
        output.push(ch);
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wraps_signed_words_and_implements_shift_modes() {
        assert_eq!(signed(255, 8), -1);
        assert_eq!(Op::Add.apply(255, 1, 8), Ok(0));
        assert_eq!(Op::Rsh.apply(240, 2, 8), Ok(252));
        assert_eq!(Op::LogicalRsh.apply(240, 2, 8), Ok(60));
        assert_eq!(Op::Rol.apply(129, 1, 8), Ok(3));
    }
}
