use crate::locale::tr;
use crate::modes::grid_cell;
use crate::{Palette, Tone, caption, control, font, glyph, label, rect, semibold};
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
            // Windows Calculator rejects shifts by the word size or more.
            Self::Lsh | Self::Rsh | Self::LogicalRsh if right >= u64::from(width) => {
                return Err("Result is undefined");
            }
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
    stack: Vec<Option<(u64, Op)>>,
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
            stack: Vec::new(),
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
                                    ui.close_menu();
                                }
                            }
                            if ui.button("NOT").clicked() {
                                self.command("NOT");
                                ui.close_menu();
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
                                        ui.close_menu();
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
                _ => glyph("\u{e61d}", "Memory", 16.),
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
                    2 => self.set_width(if self.width == 8 { 64 } else { self.width / 2 }),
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
                    .interact(b, ui.id().with("memory-clear"), egui::Sense::hover())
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
                let name = format!("{} {bit}", if crate::russian() { "Бит" } else { "Bit" });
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
                    self.value ^= 1u64 << bit;
                    self.error = None;
                    self.waiting = false;
                    self.replace = true;
                    self.repeat = None;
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
                let text = if text == "C" && self.value != 0 && !self.waiting && !self.replace {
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
                } => self.command("="),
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
        self.stack.clear();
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
            "(" => {
                self.stack.push(self.pending.take());
                self.value = 0;
                self.waiting = false;
                self.replace = true;
                self.repeat = None;
                self.equation.push('(');
            }
            ")" => {
                if let Some(pending) = self.stack.pop() {
                    if self.pending.is_some() {
                        self.equals();
                    }
                    self.pending = pending;
                    self.waiting = false;
                    self.replace = true;
                    self.repeat = None;
                }
            }
            "=" => {
                while !self.stack.is_empty() {
                    self.command(")");
                }
                self.equals();
            }
            "CE" => {
                self.set_value(0);
                self.replace = false;
            }
            "C" => {
                self.stack.clear();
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
        assert_eq!(Op::Ror.apply(3, 1, 8), Ok(129));
        assert_eq!(Op::Lsh.apply(1, 7, 8), Ok(128));
    }

    #[test]
    fn rejects_shifts_by_the_word_size_or_more() {
        for op in [Op::Lsh, Op::Rsh, Op::LogicalRsh] {
            assert_eq!(op.apply(1, 8, 8), Err("Result is undefined"));
            assert_eq!(op.apply(1, 64, 64), Err("Result is undefined"));
            // A negative amount is a large unsigned word.
            assert_eq!(op.apply(1, mask(8), 8), Err("Result is undefined"));
        }
        assert_eq!(Op::Lsh.apply(1, 63, 64), Ok(1 << 63));
    }
}
