use crate::grid_cell;
use crate::locale::tr;
use crate::{Palette, Tone, caption, control, font, glyph, label, rect, semibold};
use bigdecimal::BigDecimal as D;
use eframe::egui::{self, Align2, Key, Pos2, Rect, Ui, Vec2};
use rustcalc::standard::HISTORY_LIMIT;
use rustcalc::{Angle, precise};

#[derive(Default)]
pub(crate) struct Scientific {
    expression: String,
    result: Option<Result<D, &'static str>>,
    angle: Angle,
    secondary: bool,
    hyperbolic: bool,
    inverse: bool,
    evaluated: bool,
    fixed: bool,
    memory: Vec<D>,
    history: Vec<(String, D)>,
    panel: Option<bool>,
}

impl Scientific {
    pub(crate) fn save(&self, saved: &mut crate::state::Saved) {
        saved.scientific_history = self
            .history
            .iter()
            .map(|(expression, value)| (expression.clone(), value.to_string()))
            .collect();
        saved.scientific_memory = self.memory.iter().map(D::to_string).collect();
    }

    pub(crate) fn restore(&mut self, saved: &crate::state::Saved) {
        let number = |text: &String| text.parse::<D>().ok();
        self.history = saved
            .scientific_history
            .iter()
            .filter_map(|(expression, value)| Some((expression.clone(), number(value)?)))
            .collect();
        let excess = self.history.len().saturating_sub(HISTORY_LIMIT);
        self.history.drain(..excess);
        self.memory = saved.scientific_memory.iter().filter_map(number).collect();
    }

    pub(crate) fn show(&mut self, ui: &mut Ui, palette: Palette) {
        let bounds = ui.max_rect();
        let left = bounds.left();
        let width = bounds.width();
        let top = bounds.top();
        for event in ui.input(|i| i.events.clone()) {
            match event {
                egui::Event::Text(t) if !ui.input(|i| i.modifiers.alt) => match t.as_str() {
                    "-" => self.command("−"),
                    "*" => self.command("×"),
                    "/" => self.command("÷"),
                    "=" => self.calculate(),
                    _ => self.command(&t),
                },
                egui::Event::Key {
                    key, pressed: true, ..
                } => match key {
                    Key::Enter => self.calculate(),
                    Key::Escape => self.command("C"),
                    Key::Delete => self.command("CE"),
                    Key::Backspace => self.command("⌫"),
                    _ => {}
                },
                egui::Event::Paste(t) => {
                    self.expression = t.chars().take(512).collect();
                    self.result = None;
                }
                egui::Event::Copy => ui.ctx().copy_text(
                    self.current_value()
                        .as_ref()
                        .map(rustcalc::format::scientific)
                        .unwrap_or_else(|| self.expression.clone()),
                ),
                _ => {}
            }
        }
        if self.result.is_some() {
            label(
                ui,
                rect(left, top - 1., width - 9., 20.),
                &format!(
                    "{}{}",
                    self.expression,
                    if self.evaluated { " =" } else { "" }
                ),
                font(14.),
                palette.secondary,
                Align2::RIGHT_CENTER,
            );
        }
        let display = match &self.result {
            Some(Ok(v)) if self.fixed => {
                crate::decimal(&v.with_prec(32).normalized().to_scientific_notation())
            }
            Some(Ok(v)) => crate::decimal(&rustcalc::format::scientific(v)),
            Some(Err(e)) => tr(e).into(),
            None if self.expression.is_empty() => "0".into(),
            None => crate::decimal(&self.expression),
        };
        let size =
            ((width - 18.) / (display.chars().count().max(1) as f32 * 0.59)).clamp(10.0, 24.0);
        label(
            ui,
            rect(left, top + 18.0, width - 11., 42.0),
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
            egui::UiBuilder::new().max_rect(rect(left + 9., top + 147.0, width - 9., 29.0)),
            |ui| {
                ui.style_mut().override_font_id = Some(font(12.));
                ui.spacing_mut().button_padding = Vec2::new(9., 6.);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 16.;
                    ui.menu_button(
                        format!("\u{f892}   {}   \u{e70d}", tr("Trigonometry")),
                        |ui| {
                            let (grid, _) =
                                ui.allocate_exact_size(Vec2::new(258., 95.), egui::Sense::hover());
                            for (i, key) in ["2nd", "sin", "cos", "tan", "hyp", "sec", "csc", "cot"]
                                .into_iter()
                                .enumerate()
                            {
                                let toggle = i % 4 == 0;
                                let active = match i {
                                    0 => self.inverse,
                                    4 => self.hyperbolic,
                                    _ => false,
                                };
                                let op = if toggle {
                                    key.into()
                                } else {
                                    format!(
                                        "{}{}{}",
                                        if self.inverse { "a" } else { "" },
                                        key,
                                        if self.hyperbolic { "h" } else { "" }
                                    )
                                };
                                let title = if !toggle && self.inverse {
                                    format!("{}⁻¹", &op[1..])
                                } else {
                                    op.clone()
                                };
                                if control(
                                    ui,
                                    grid_cell(grid, i, 4, 2, 2.),
                                    if i == 0 {
                                        glyph("\u{f897}", key, 14.)
                                    } else {
                                        caption(&title, &op, 12.)
                                    },
                                    if active { Tone::Accent } else { Tone::Fill },
                                    palette,
                                ) {
                                    match i {
                                        0 => self.inverse = !self.inverse,
                                        4 => self.hyperbolic = !self.hyperbolic,
                                        _ => {
                                            self.unary(&op);
                                            ui.close_menu();
                                        }
                                    }
                                }
                            }
                        },
                    );
                    ui.menu_button(format!("\u{f893}   {}   \u{e70d}", tr("Function")), |ui| {
                        let (grid, _) =
                            ui.allocate_exact_size(Vec2::new(193., 95.), egui::Sense::hover());
                        for (i, (key, op)) in [
                            ("\u{f884}", "abs"),
                            ("\u{f885}", "floor"),
                            ("\u{f886}", "ceil"),
                            ("rand", "rand"),
                            ("→dms", "dms"),
                            ("→deg", "degrees"),
                        ]
                        .into_iter()
                        .enumerate()
                        {
                            if control(
                                ui,
                                grid_cell(grid, i, 3, 2, 2.),
                                if i < 3 {
                                    glyph(key, op, 14.)
                                } else {
                                    caption(key, op, 12.)
                                },
                                Tone::Fill,
                                palette,
                            ) {
                                if op == "rand" {
                                    let mut bytes = [0; 8];
                                    if getrandom::getrandom(&mut bytes).is_ok() {
                                        self.load(
                                            D::from(u64::from_le_bytes(bytes))
                                                / D::from(1u128 << 64),
                                        );
                                    }
                                } else {
                                    self.unary(op);
                                }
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
            let text = if text == "C"
                && self.result.is_none()
                && self
                    .expression
                    .ends_with(|ch: char| ch.is_ascii_digit() || matches!(ch, '.' | ','))
            {
                "CE"
            } else {
                text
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
                        let mut selected = None;
                        if memory {
                            for value in &self.memory {
                                let label = crate::localized(&rustcalc::format::scientific(value));
                                if ui.button(label).clicked() {
                                    selected = Some(value.clone());
                                }
                            }
                        } else {
                            for (expression, value) in self.history.iter().rev() {
                                let label = format!(
                                    "{} = {}",
                                    crate::localized(expression),
                                    crate::localized(&rustcalc::format::scientific(value))
                                );
                                if ui.button(label).clicked() {
                                    selected = Some(value.clone());
                                }
                            }
                        }
                        if (memory && self.memory.is_empty())
                            || (!memory && self.history.is_empty())
                        {
                            ui.label(tr(if memory {
                                "There's nothing saved in memory."
                            } else {
                                "There's no history yet."
                            }));
                        }
                        if let Some(value) = selected {
                            self.load(value);
                            self.panel = None;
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
            "CE" => {
                self.result = None;
                let end = self
                    .expression
                    .trim_end_matches(|c: char| c.is_ascii_digit() || matches!(c, '.' | ','))
                    .len();
                self.expression.truncate(end);
                if end != 0 {
                    self.expression.push('0');
                }
            }
            "C" => {
                self.result = None;
                self.expression.clear();
            }
            "⌫" => {
                self.result = None;
                self.expression.pop();
            }
            "2nd" => self.secondary = !self.secondary,
            "π" | "e" => {
                let literal = if text == "π" { "pi" } else { "e" };
                self.term(literal);
                if self.expression == literal {
                    self.evaluated = false;
                    self.result = Some(self.evaluate_input(literal));
                }
            }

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
                if let Some(value) = self.memory.first().cloned() {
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
                if matches!(text, "." | ",") {
                    let token = self
                        .expression
                        .rsplit(['+', '-', '*', '/', '^', '(', ';', '%'])
                        .next()
                        .unwrap_or("");
                    if token.contains(['.', ',']) {
                        return;
                    }
                    if token.is_empty() {
                        self.expression.push('0');
                    }
                }
                if text.len() == 1
                    && text.as_bytes()[0].is_ascii_digit()
                    && (self.expression == "0"
                        || ["+0", "-0", "*0", "/0", "(0"]
                            .iter()
                            .any(|p| self.expression.ends_with(p)))
                {
                    self.expression.pop();
                }
                if self.expression.len() < 512 {
                    self.expression
                        .push_str(if text == "." { tr(".") } else { text });
                }
            }
        }
    }

    fn current_value(&self) -> Option<D> {
        self.result
            .clone()
            .unwrap_or_else(|| self.evaluate_input(&self.expression))
            .ok()
    }

    fn load(&mut self, value: D) {
        self.expression = value.normalized().to_plain_string();
        self.result = Some(Ok(value));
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
            self.expression = value.normalized().to_plain_string();
        }
        if self.expression.is_empty() && text != "-" {
            self.expression.push('0');
        }
        self.expression.push_str(text);
    }

    fn evaluate_input(&self, expression: &str) -> Result<D, &'static str> {
        let input = crate::locale::math_input(expression);
        precise::compute(&input, self.angle).map_err(super::error_message)
    }

    fn calculate(&mut self) {
        self.evaluated = true;
        let mut expression = self.expression.trim().to_string();
        if expression.is_empty() {
            return;
        }
        let opens = expression.chars().filter(|&ch| ch == '(').count();
        let closes = expression.chars().filter(|&ch| ch == ')').count();
        expression.extend(std::iter::repeat_n(')', opens.saturating_sub(closes)));
        self.expression = expression.clone();
        let result = self.evaluate_input(&expression);
        if let Ok(value) = &result
            && self
                .history
                .last()
                .is_none_or(|(previous, _)| previous != &expression)
        {
            self.history.push((expression, value.clone()));
            // Keep the same number of entries as Standard.
            if self.history.len() > HISTORY_LIMIT {
                self.history.remove(0);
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
            let input = input.normalized().to_plain_string();
            self.expression = format!("{prefix}{input}{suffix}");
            self.evaluated = false;
            self.result = Some(self.evaluate_input(&self.expression));
        } else if self.expression.is_empty() {
            self.expression = format!("{prefix}0{suffix}");
            self.evaluated = false;
            self.result = Some(self.evaluate_input(&self.expression));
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keeps_large_product_when_chaining() {
        let mut calc = Scientific::default();
        for key in [
            "123456789",
            "×",
            "987654321",
            "=",
            "−",
            "121932631112635268",
            "=",
        ] {
            calc.command(key);
        }
        assert_eq!(calc.result, Some(Ok(D::from(1))));
    }

    #[test]
    fn memory_and_history_preserve_large_values() {
        let mut c = Scientific::default();
        for key in ["2", "xʸ", "100", "=", "MS", "C", "1", "M+", "C", "MR"] {
            c.command(key);
        }
        let saved = c.history[0].1.clone();
        assert_eq!(saved.to_plain_string(), "1267650600228229401496703205376");
        assert_eq!(c.current_value().unwrap() - saved, 1);
        for key in ["C", "1", "M−", "MR"] {
            c.command(key);
        }
        assert_eq!(c.current_value().unwrap(), c.history[0].1);
    }
    #[test]
    fn evaluates_parentheses_trigonometry_and_factorial() {
        let value = |text| {
            bigdecimal::ToPrimitive::to_f64(&precise::compute(text, Angle::Degrees).unwrap())
                .unwrap()
        };
        assert_eq!(value("(2 + 3)*4"), 20.0);
        assert!((value("sin(90)") - 1.0).abs() < 1e-12);
        assert_eq!(value("fact(5) + log(100)"), 122.0);
        assert_eq!(value("root(-8,3)"), -2.0);
    }

    #[test]
    fn scientific_sequences() {
        let evaluate = |expression: &str, angle| -> Result<f64, &'static str> {
            use bigdecimal::ToPrimitive;
            precise::compute(expression, angle)
                .map_err(super::super::error_message)
                .and_then(|v| v.to_f64().ok_or("Overflow"))
        };
        for (expression, want) in [
            ("dms(12.5)", 12.3),
            ("degrees(12.3)", 12.5),
            ("degrees(dms(-30.125))", -30.125),
            ("sin(180)", 0.),
            ("cos(90)", 0.),
        ] {
            assert!((evaluate(expression, Angle::Degrees).unwrap() - want).abs() < 1e-10);
        }
        assert!(evaluate("tan(90)", Angle::Degrees).is_err());
        for (keys, message) in [
            ("1 ÷ 0 =", "Cannot divide by zero"),
            ("1 0 xʸ 1 0 0 0 0 0 0 =", "Overflow"),
            ("2 ± √x", "Invalid input"),
        ] {
            let mut c = Scientific::default();
            for k in keys.split_whitespace() {
                c.command(k);
            }
            assert_eq!(c.result, Some(Err(message)), "{keys}");
        }
        for (keys, want) in [
            ("5 n!", 120.),
            ("2 + 3 × 4 =", 14.),
            ("2 + 5 CE 3 =", 5.),
            ("2 xʸ 8 =", 256.),
            ("9 √x", 3.),
            ("8 ʸ√x 3 =", 2.),
            ("2 7 ∛x", 3.),
            ("π", std::f64::consts::PI),
            ("5 mod 2 =", 1.),
            ("2 exp 3 =", 2000.),
            ("2 MS C MR", 2.),
            ("2 . . 5 =", 2.5),
        ] {
            let mut c = Scientific::default();
            for k in keys.split_whitespace() {
                c.command(k);
            }
            assert!(
                (c.current_value()
                    .unwrap()
                    .to_string()
                    .parse::<f64>()
                    .unwrap()
                    - want)
                    .abs()
                    < 1e-10,
                "{keys}: {}",
                c.expression
            );
        }
    }
}
