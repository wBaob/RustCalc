use super::{evaluate, Angle};
use crate::locale::tr;
use crate::modes::{format_value, grid_cell};
use crate::{caption, control, font, glyph, label, rect, semibold, Palette, Tone};
use eframe::egui::{self, Align2, Key, Pos2, Rect, Ui, Vec2};

#[derive(Default)]
pub(crate) struct Scientific {
    expression: String,
    result: Option<Result<f64, &'static str>>,
    angle: Angle,
    secondary: bool,
    fixed: bool,
    memory: Vec<f64>,
    history: Vec<(String, f64)>,
    panel: Option<bool>,
}

impl Scientific {
    pub(crate) fn show(&mut self, ui: &mut Ui, palette: Palette) {
        let bounds = ui.max_rect();
        let left = bounds.left();
        let width = bounds.width();
        let top = bounds.top();
        for event in ui.input(|i| i.events.clone()) {
            match event {
                egui::Event::Text(t) if !ui.input(|i| i.modifiers.alt) => match t.as_str() {
                    "*" => self.command("×"),
                    "/" => self.command("÷"),
                    "=" => self.calculate(),
                    _ => self.command(&t),
                },
                egui::Event::Key {
                    key, pressed: true, ..
                } => match key {
                    Key::Enter => self.calculate(),
                    Key::Escape | Key::Delete => self.command("C"),
                    Key::Backspace => self.command("⌫"),
                    _ => {}
                },
                egui::Event::Paste(t) => {
                    self.expression = t.chars().take(512).collect();
                    self.result = None;
                }
                egui::Event::Copy => ui.ctx().copy_text(
                    self.current_value()
                        .map(format_value)
                        .unwrap_or_else(|| self.expression.clone()),
                ),
                _ => {}
            }
        }
        if self.result.is_some() {
            label(
                ui,
                rect(left, top - 6., width - 9., 20.),
                &format!("{} =", self.expression),
                font(14.),
                palette.secondary,
                Align2::RIGHT_CENTER,
            );
        }
        let display = match self.result {
            Some(Ok(v)) if self.fixed => format!("{v:.12e}"),
            Some(Ok(v)) => crate::decimal(&format_value(v)),
            Some(Err(e)) => tr(e).into(),
            None if self.expression.is_empty() => "0".into(),
            None => crate::decimal(&self.expression),
        };
        let size = (width / (display.chars().count().max(1) as f32 * 0.58)).clamp(14.0, 26.0);
        label(
            ui,
            rect(left, top + 16.0, width - 9., 42.0),
            &display,
            semibold(size),
            palette.ink,
            Align2::RIGHT_CENTER,
        );
        for (i, title) in [self.angle.title(), "F-E"].into_iter().enumerate() {
            if control(
                ui,
                rect(left + 52.0 * i as f32, top + 68.0, 52.0, 26.0),
                caption(title, title, 12.0),
                Tone::Clear,
                palette,
            ) {
                match i {
                    0 => self.angle = self.angle.next(),
                    1 => self.fixed = !self.fixed,
                    _ => self.toggle_panel(false),
                }
            }
        }

        let memory_width = width / 6.0;
        for (i, text) in ["MC", "MR", "M+", "M−", "MS", "M⌄"].into_iter().enumerate() {
            let enabled = !self.memory.is_empty() || (2..=4).contains(&i);
            if control(
                ui,
                rect(
                    left + i as f32 * memory_width,
                    top + 99.0,
                    memory_width,
                    27.0,
                ),
                if i == 5 {
                    glyph("\u{e61d}", "Memory", 12.0)
                } else {
                    caption(text, text, 12.0)
                },
                if enabled { Tone::Clear } else { Tone::Disabled },
                palette,
            ) {
                self.command(text);
            }
        }
        ui.scope_builder(
            egui::UiBuilder::new().max_rect(rect(left, top + 148.0, width, 29.0)),
            |ui| {
                ui.style_mut().override_font_id = Some(font(12.));
                ui.spacing_mut().button_padding = Vec2::new(9., 6.);
                ui.horizontal(|ui| {
                    ui.menu_button(
                        format!("\u{f892}   {}   \u{e70d}", tr("Trigonometry")),
                        |ui| {
                            egui::ScrollArea::vertical()
                                .max_height(200.0)
                                .show(ui, |ui| {
                                    for op in [
                                        "sin", "cos", "tan", "asin", "acos", "atan", "sinh",
                                        "cosh", "tanh", "asinh", "acosh", "atanh", "sec", "csc",
                                        "cot", "asec", "acsc", "acot", "sech", "csch", "coth",
                                        "asech", "acsch", "acoth",
                                    ] {
                                        if ui.button(op).clicked() {
                                            self.unary(op);
                                            ui.close_menu();
                                        }
                                    }
                                });
                        },
                    );
                    ui.menu_button(format!("\u{f893}   {}   \u{e70d}", tr("Function")), |ui| {
                        for (name, op) in [
                            ("Absolute value", "abs"),
                            ("Floor", "floor"),
                            ("Ceiling", "ceil"),
                            ("Integer part", "trunc"),
                            ("Fractional part", "frac"),
                        ] {
                            if ui.button(tr(name)).clicked() {
                                self.unary(op);
                                ui.close_menu();
                            }
                        }
                    });
                });
            },
        );
        ui.painter().hline(
            bounds.x_range(),
            top + 135.,
            egui::Stroke::new(1_f32, palette.border),
        );
        let keys = if self.secondary {
            [
                "2nd", "π", "e", "C", "⌫", "x³", "∛x", "|x|", "exp", "mod", "ʸ√x", "(", ")", "n!",
                "÷", "2ˣ", "7", "8", "9", "×", "logᵧ", "4", "5", "6", "−", "eˣ", "1", "2", "3",
                "+", "ln", "±", "0", ".", "=",
            ]
        } else {
            [
                "2nd", "π", "e", "C", "⌫", "x²", "1/x", "|x|", "exp", "mod", "√x", "(", ")", "n!",
                "÷", "xʸ", "7", "8", "9", "×", "10ˣ", "4", "5", "6", "−", "log", "1", "2", "3",
                "+", "ln", "±", "0", ".", "=",
            ]
        };
        let keypad = Rect::from_min_max(
            Pos2::new(bounds.left(), top + 176.0),
            bounds.max - Vec2::new(0.0, 4.0),
        );
        let show_keys = self.panel.is_none();
        for (i, text) in keys.into_iter().enumerate().filter(|_| show_keys) {
            let tone = if text == "=" {
                Tone::Accent
            } else if text.len() == 1 && (text == "." || text.as_bytes()[0].is_ascii_digit()) {
                Tone::Number
            } else {
                Tone::Fill
            };
            let face = key_face(text, tone);
            if control(ui, grid_cell(keypad, i, 5, 7, 2.0), face, tone, palette) {
                self.command(text);
            }
        }
        if let Some(memory) = self.panel {
            ui.painter().rect_filled(keypad, 4.0, palette.layered);
            ui.scope_builder(egui::UiBuilder::new().max_rect(keypad.shrink(6.0)), |ui| {
                egui::ScrollArea::vertical()
                    .max_height(keypad.height() - 36.0)
                    .show(ui, |ui| {
                        let values: Vec<_> = if memory {
                            self.memory.iter().map(|&v| (format_value(v), v)).collect()
                        } else {
                            self.history
                                .iter()
                                .rev()
                                .map(|(s, v)| (format!("{s} = {}", format_value(*v)), *v))
                                .collect()
                        };
                        if values.is_empty() {
                            ui.label(tr(if memory {
                                "There's nothing saved in memory."
                            } else {
                                "There's no history yet."
                            }));
                        }
                        for (key, value) in values {
                            if ui.button(key).clicked() {
                                self.load(value);
                                self.panel = None;
                            }
                        }
                    });
                ui.horizontal(|ui| {
                    if ui.button(tr("Clear")).clicked() {
                        if memory {
                            self.memory.clear();
                        } else {
                            self.history.clear();
                        }
                    }
                    if ui.button(tr("Close")).clicked() {
                        self.panel = None;
                    }
                });
            });
        }
    }

    fn command(&mut self, text: &str) {
        match text {
            "=" => self.calculate(),
            "C" => {
                self.result = None;
                self.expression.clear();
            }
            "⌫" => {
                self.result = None;
                self.expression.pop();
            }
            "2nd" => self.secondary = !self.secondary,
            "π" => self.term("pi"),
            "e" => self.term("e"),
            "x²" => self.wrap("(", ")^2"),
            "x³" => self.wrap("(", ")^3"),
            "√x" => self.unary("sqrt"),
            "∛x" => self.unary("cbrt"),
            "|x|" => self.unary("abs"),
            "1/x" => self.wrap("1/(", ")"),
            "±" => self.wrap("-(", ")"),
            "n!" => self.unary("fact"),
            "10ˣ" => self.wrap("10^(", ")"),
            "2ˣ" => self.wrap("2^(", ")"),
            "eˣ" => self.unary("exp"),
            "log" | "ln" => self.unary(text),
            "exp" | "EE" => self.op("e"),
            "ʸ√x" => self.prefix_binary("root"),
            "logᵧ" => self.prefix_binary("logbase"),
            "xʸ" => self.op("^"),
            "mod" => self.op("%"),
            "×" => self.op("*"),
            "÷" => self.op("/"),
            "−" => self.op("-"),
            "+" => self.op("+"),
            ")" => {
                self.result = None;
                self.expression.push(')');
            }
            "(" => self.term("("),
            "MC" => self.memory.clear(),
            "MR" => {
                if let Some(&value) = self.memory.first() {
                    self.load(value);
                }
            }
            "M⌄" => self.toggle_panel(true),
            "M+" | "M−" | "MS" => {
                if let Some(value) = self.current_value() {
                    match (text, self.memory.first_mut()) {
                        ("M+", Some(saved)) => *saved += value,
                        ("M−", Some(saved)) => *saved -= value,
                        ("M−", None) => self.memory.push(-value),
                        _ => self.memory.insert(0, value),
                    }
                }
            }
            _ => {
                if self.result.take().is_some() {
                    self.expression.clear();
                }
                if self.expression.len() < 512 {
                    self.expression
                        .push_str(if text == "." && crate::russian() {
                            ","
                        } else {
                            text
                        });
                }
            }
        }
    }

    fn current_value(&self) -> Option<f64> {
        self.result
            .and_then(Result::ok)
            .or_else(|| evaluate(&crate::locale::math_input(&self.expression), self.angle).ok())
    }

    fn load(&mut self, value: f64) {
        self.expression = value.to_string();
        self.result = None;
    }

    fn term(&mut self, text: &str) {
        if self.result.take().is_some() {
            self.expression.clear();
        }
        if self
            .expression
            .ends_with(|ch: char| ch.is_ascii_alphanumeric() || ch == ')')
        {
            self.expression.push('*');
        }
        self.expression.push_str(text);
    }

    fn op(&mut self, text: &str) {
        if let Some(Ok(value)) = self.result.take() {
            self.expression = value.to_string();
        }
        if self.expression.is_empty() && text != "-" {
            self.expression.push('0');
        }
        self.expression.push_str(text);
    }

    fn calculate(&mut self) {
        let mut expression = self.expression.trim().to_string();
        if expression.is_empty() {
            return;
        }
        let opens = expression.chars().filter(|&ch| ch == '(').count();
        let closes = expression.chars().filter(|&ch| ch == ')').count();
        expression.extend(std::iter::repeat_n(')', opens.saturating_sub(closes)));
        let result = evaluate(&crate::locale::math_input(&expression), self.angle);
        if let Ok(value) = result {
            if self
                .history
                .last()
                .is_none_or(|(previous, _)| previous != &expression)
            {
                self.history.push((expression, value));
            }
        }
        self.result = Some(result);
    }

    fn prefix_binary(&mut self, function: &str) {
        if let Some(value) = self.current_value() {
            self.expression = format!("{function}({value};");
            self.result = None;
        }
    }

    fn unary(&mut self, function: &str) {
        self.wrap(&format!("{function}("), ")");
    }
    fn wrap(&mut self, prefix: &str, suffix: &str) {
        if self.result.is_none() {
            let mut depth = 0;
            for (index, ch) in self.expression.char_indices().rev() {
                match ch {
                    ')' => depth += 1,
                    '(' if depth > 0 => depth -= 1,
                    '+' | '-' | '*' | '/' | '^' | '%' | '(' if depth == 0 && index > 0 => {
                        let split = index + ch.len_utf8();
                        let (start, last) = self.expression.split_at(split);
                        if !last.is_empty() {
                            self.expression = format!("{start}{prefix}{last}{suffix}");
                            return;
                        }
                    }
                    _ => {}
                }
            }
        }
        if let Some(input) = self.current_value() {
            self.expression = format!("{prefix}{input}{suffix}");
            self.calculate();
        } else if self.expression.is_empty() {
            self.expression = prefix.to_owned();
        }
    }

    pub(crate) fn toggle_panel(&mut self, memory: bool) {
        self.panel = if self.panel == Some(memory) {
            None
        } else {
            Some(memory)
        };
    }
}

pub(super) fn key_face(text: &str, tone: Tone) -> crate::Face<'_> {
    match text {
        "2nd" => glyph("\u{f897}", text, 14.),
        _ if matches!(tone, Tone::Number) => caption(text, text, 18.),
        "⌫" => glyph("\u{e94f}", "Backspace", 14.0),
        "π" => glyph("\u{f7cf}", text, 14.0),
        "x²" => glyph("\u{f7c8}", text, 14.0),
        "√x" => glyph("\u{f899}", text, 14.0),
        "xʸ" => glyph("\u{f7ca}", text, 14.0),
        "10ˣ" => glyph("\u{f7cc}", text, 14.0),
        "x³" => glyph("\u{f7cb}", text, 14.0),
        "∛x" => glyph("\u{f881}", text, 14.0),
        "ʸ√x" => glyph("\u{f7cd}", text, 14.0),
        "2ˣ" => glyph("\u{f882}", text, 14.0),
        "logᵧ" => glyph("\u{f883}", text, 14.0),
        "eˣ" => glyph("\u{f7ce}", text, 14.0),
        "1/x" => glyph("\u{f7c9}", text, 14.0),
        "|x|" => glyph("\u{f884}", text, 14.0),
        "n!" => glyph("\u{f887}", text, 14.0),
        "÷" => glyph("\u{e94a}", text, 14.0),
        "×" => glyph("\u{e947}", text, 14.0),
        "−" => glyph("\u{e949}", text, 14.0),
        "+" => glyph("\u{e948}", text, 14.0),
        "=" => glyph("\u{e94e}", text, 14.0),
        "±" => glyph("\u{f898}", text, 14.0),
        _ => caption(text, text, 14.0),
    }
}
