use crate::grid_cell;
use crate::locale::{russian, tr};
use crate::{Palette, Tone, caption, control, font, glyph, label, rect, semibold};
use bigdecimal::BigDecimal as D;
use eframe::egui::text::{CCursor, CharIndex};
use eframe::egui::{self, Align2, Key, Pos2, Rect, Sense, Ui, Vec2, WidgetInfo};
use rustcalc::standard::HISTORY_LIMIT;
use rustcalc::{Angle, precise};

#[derive(Default)]
pub(crate) struct Scientific {
    /// The expression up to the cursor, which the keys edit.
    expression: String,
    /// The rest of the expression, after the cursor.
    tail: String,
    result: Option<Result<D, &'static str>>,
    angle: Angle,
    secondary: bool,
    hyperbolic: bool,
    inverse: bool,
    evaluated: bool,
    fixed: bool,
    memory: Vec<D>,
    history: std::collections::VecDeque<(String, D)>,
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
        saved.scientific_angle = self.angle.title().into();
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
        self.angle = super::saved_angle(&saved.scientific_angle).unwrap_or_default();
    }

    pub(crate) fn show(&mut self, ui: &mut Ui, palette: Palette, typing: bool) {
        let bounds = ui.max_rect();
        let left = bounds.left();
        let width = bounds.width();
        let top = bounds.top();
        if typing {
            self.keyboard(ui);
        }
        if self.result.is_some() {
            label(
                ui,
                rect(left, top - 1., width - 9., 20.),
                &format!(
                    "{}{}",
                    crate::decimal(&tidy(&self.expression)),
                    if self.evaluated { " =" } else { "" }
                ),
                font(14.),
                palette.secondary,
                Align2::RIGHT_CENTER,
            );
        }
        let area = rect(left, top + 18.0, width - 11., 42.0);
        if let Some(display) = self.shown_result() {
            let size = ((width - 18.) / (display.chars().count().max(1) as f32 * 0.59))
                .clamp(10.0, largest_text(width));
            label(
                ui,
                area,
                &display,
                semibold(size),
                palette.ink,
                Align2::RIGHT_CENTER,
            );
        } else {
            self.editor(ui, area.with_min_x(left + 9.), palette);
        }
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
                    _ => self.fixed = !self.fixed,
                }
            }
        }
        if self.fixed {
            ui.painter()
                .rect_filled(rect(left + 70., top + 90., 16., 3.), 2., palette.accent);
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
                                            ui.close();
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
                                    self.load(precise::random_unit());
                                } else {
                                    self.unary(op);
                                }
                                ui.close();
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
            self.show_panel(ui, keypad, memory, palette);
        }
    }

    /// A result or error as the big line shows it, with digits grouped.
    fn shown_result(&self) -> Option<String> {
        Some(match self.result.as_ref()? {
            Ok(v) if self.fixed => crate::group_number(&rustcalc::format::exponent(v)),
            Ok(v) => crate::group_number(&rustcalc::format::scientific(v)),
            Err(e) => tr(e).into(),
        })
    }

    /// The expression being typed. It scrolls to keep the cursor in view, and
    /// a click moves the cursor.
    fn editor(&mut self, ui: &mut Ui, area: Rect, palette: Palette) {
        let full = self.full();
        let text = if full.is_empty() {
            "0".to_owned()
        } else {
            crate::decimal(&full)
        };
        // Long expressions stay readable and scroll instead of shrinking on.
        let size = ((area.width() - 7.) / (text.chars().count().max(1) as f32 * 0.59))
            .clamp(16.0, largest_text(area.width()));
        let galley = ui
            .painter()
            .layout_no_wrap(text.clone(), semibold(size), palette.ink);
        let cursor = CCursor::new(CharIndex(self.expression.chars().count()));
        let caret = galley.pos_from_cursor(cursor).min.x;
        // Right aligned, unless that would hide the cursor.
        let x = (area.right() - galley.size().x).max(area.left() + 2.0 - caret);
        let origin = Pos2::new(x, area.center().y - galley.size().y / 2.0);
        let response = ui.interact(area, ui.scope_id().with("expression"), Sense::click());
        response.widget_info(|| WidgetInfo::labeled(egui::Role::Label, true, &text));
        if response.clicked()
            && !full.is_empty()
            && let Some(pointer) = response.interact_pointer_pos()
        {
            self.move_to(galley.cursor_from_pos(pointer - origin).index.0);
        }
        let painter = ui.painter().with_clip_rect(area);
        let height = galley.size().y;
        painter.galley(origin, galley, palette.ink);
        // At the end the cursor needs no mark: that is where typing goes.
        if !self.tail.is_empty() {
            painter.vline(
                x + caret,
                origin.y + 3.0..=origin.y + height - 3.0,
                egui::Stroke::new(1.5_f32, palette.accent),
            );
        }
    }

    /// The whole expression, on both sides of the cursor.
    fn full(&self) -> String {
        format!("{}{}", self.expression, self.tail)
    }

    /// Puts the cursor before the character at `position`.
    fn move_to(&mut self, position: usize) {
        self.evaluated = false;
        let full = self.full();
        let byte = full
            .char_indices()
            .nth(position)
            .map_or(full.len(), |(index, _)| index);
        self.tail = full[byte..].to_owned();
        self.expression = full;
        self.expression.truncate(byte);
    }

    /// Moves the cursor for an arrow, Home or End key.
    fn move_cursor(&mut self, key: Key) {
        // After a result the first press goes back to editing the expression.
        if self.result.take().is_some() {
            self.evaluated = false;
            if key != Key::Home {
                return;
            }
        }
        let cursor = self.expression.chars().count();
        self.move_to(match key {
            Key::ArrowLeft => cursor.saturating_sub(1),
            Key::ArrowRight => cursor + 1,
            Key::Home => 0,
            _ => usize::MAX,
        });
    }

    /// The memory or history list that covers the keypad.
    fn show_panel(&mut self, ui: &mut Ui, keypad: Rect, memory: bool, palette: Palette) {
        ui.painter().rect_filled(keypad, 4.0, palette.layered);
        ui.scope_builder(egui::UiBuilder::new().max_rect(keypad.shrink(6.0)), |ui| {
            egui::ScrollArea::vertical()
                .max_height(keypad.height() - 36.0)
                .show(ui, |ui| {
                    if self.list(ui, memory) {
                        self.panel = None;
                    }
                });
            ui.horizontal(|ui| {
                if ui.button(tr("Clear")).clicked() {
                    self.clear(memory);
                }
                if ui.button(tr("Close")).clicked() {
                    self.panel = None;
                }
            });
        });
    }

    /// The entries of memory or history. A click loads one and returns true.
    pub(crate) fn list(&mut self, ui: &mut Ui, memory: bool) -> bool {
        let number = |v: &D| crate::group_number(&rustcalc::format::scientific(v));
        let mut selected = None;
        if memory {
            for value in &self.memory {
                if ui.button(number(value)).clicked() {
                    selected = Some(value.clone());
                }
            }
        } else {
            for (expression, value) in self.history.iter().rev() {
                let label = format!(
                    "{} = {}",
                    crate::localized(&tidy(expression)),
                    number(value)
                );
                if ui.button(label).clicked() {
                    selected = Some(value.clone());
                }
            }
        }
        if (memory && self.memory.is_empty()) || (!memory && self.history.is_empty()) {
            ui.label(tr(if memory {
                "There's nothing saved in memory."
            } else {
                "There's no history yet."
            }));
        }
        let loaded = selected.is_some();
        if let Some(value) = selected {
            self.load(value);
        }
        loaded
    }

    pub(crate) fn clear(&mut self, memory: bool) {
        if memory {
            self.memory.clear();
        } else {
            self.history.clear();
        }
    }

    /// Closes the panel over the keys and returns which one it was.
    pub(crate) fn take_panel(&mut self) -> Option<bool> {
        self.panel.take()
    }

    /// Typed keys, shortcuts, paste and copy.
    fn keyboard(&mut self, ui: &Ui) {
        // Enter on a button that has focus presses that button.
        let focused = ui.memory(|m| m.focused().is_some());
        for event in ui.input(|i| i.events.clone()) {
            match event {
                egui::Event::Text(t) if !ui.input(|i| i.modifiers.alt) => self.typed(&t),
                egui::Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } => match key {
                    Key::Enter if !focused => self.calculate(),
                    // Arrows move focus between keys once one has it.
                    Key::ArrowLeft | Key::ArrowRight | Key::Home | Key::End if !focused => {
                        self.move_cursor(key);
                    }
                    Key::Escape => self.command("C"),
                    Key::Delete => self.command("CE"),
                    Key::Backspace => self.command("⌫"),
                    Key::F3 => self.angle = Angle::Degrees,
                    Key::F4 => self.angle = Angle::Radians,
                    Key::F5 => self.angle = Angle::Gradians,
                    Key::F9 => self.command("±"),
                    Key::M if modifiers.command => self.command("MS"),
                    Key::R if modifiers.command => self.command("MR"),
                    Key::L if modifiers.command => self.command("MC"),
                    Key::P if modifiers.command => self.command("M+"),
                    Key::Q if modifiers.command => self.command("M−"),
                    Key::H if modifiers.command => self.toggle_panel(false),
                    _ => {}
                },
                egui::Event::Paste(t) => self.paste(&t),
                egui::Event::Copy => ui.ctx().copy_text(crate::decimal(
                    &self
                        .current_value()
                        .as_ref()
                        .map(rustcalc::format::scientific)
                        .unwrap_or_else(|| self.full()),
                )),
                _ => {}
            }
        }
    }

    /// One typed character, or a word from an input method.
    fn typed(&mut self, text: &str) {
        match text {
            "-" => self.command("−"),
            "*" => self.command("×"),
            "/" => self.command("÷"),
            "=" => self.calculate(),
            "^" => self.command("xʸ"),
            "%" => self.command("mod"),
            "!" => self.command("n!"),
            "²" => self.command("x²"),
            "³" => self.command("x³"),
            "±" => self.command("±"),
            " " => {}
            // Letters spell names such as sin or pi, so they go in as typed
            // instead of acting as the constant keys.
            _ if text.chars().all(|c| c.is_ascii_alphabetic()) => {
                if self.result.take().is_some() {
                    self.expression.clear();
                }
                self.push(text);
            }
            // Other characters, such as letters of another keyboard layout,
            // can't be part of an expression.
            _ if text.chars().all(in_expression) => self.command(text),
            _ => {}
        }
    }

    /// A pasted number replaces or extends the expression in plain digits;
    /// other text is taken as it is.
    fn paste(&mut self, text: &str) {
        let number = rustcalc::format::pasted_number(text, russian());
        let text = match &number {
            Some(value) => literal(value),
            None => {
                let text = text.trim().trim_end_matches(['=', ' ']);
                // Text that can't be an expression changes nothing.
                if !text.chars().all(in_expression) {
                    return;
                }
                text.to_owned()
            }
        };
        // At a cursor inside the expression, and after an operator or
        // bracket, the pasted text goes in; otherwise it replaces it.
        let operator = self
            .expression
            .ends_with(['+', '-', '*', '/', '^', '%', '(', ';']);
        let extends = self.result.is_none() && (operator || !self.tail.is_empty());
        if !extends {
            self.expression.clear();
        }
        self.result = None;
        if extends && operator && text.starts_with('-') {
            self.push(&format!("({text})"));
        } else {
            self.push(&text);
        }
    }

    /// Appends as much of `text` as the display keeps.
    fn push(&mut self, text: &str) {
        let room = MAX_TYPED.saturating_sub(self.expression.len() + self.tail.len());
        if text.len() <= room {
            self.expression.push_str(text);
        }
    }

    /// The letters that end the expression, such as `pi` or `sin`.
    fn last_name(&self) -> &str {
        let start = self
            .expression
            .trim_end_matches(|c: char| c.is_ascii_alphanumeric() || c == '_')
            .len();
        &self.expression[start..]
    }

    fn command(&mut self, text: &str) {
        match text {
            "=" => self.calculate(),
            "CE" => {
                self.evaluated = false;
                self.result = None;
                let end = self
                    .expression
                    .trim_end_matches(|c: char| c.is_ascii_digit() || matches!(c, '.' | ','))
                    .len();
                self.expression.truncate(end);
                if end != 0 && self.tail.is_empty() {
                    self.expression.push('0');
                }
            }
            "C" => {
                self.result = None;
                self.expression.clear();
                self.tail.clear();
            }
            "⌫" => {
                self.result = None;
                self.expression.pop();
            }
            "2nd" => self.secondary = !self.secondary,
            "π" | "e" => {
                let constant = if text == "π" { "pi" } else { "e" };
                self.term(constant);
                if self.expression == constant && self.tail.is_empty() {
                    self.evaluated = false;
                    self.result = Some(self.evaluate_input(constant));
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
            "exp" | "EE" => self.exponent(),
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
            _ => self.enter(text),
        }
    }

    /// A digit, a decimal separator or another character.
    fn enter(&mut self, text: &str) {
        if self.result.take().is_some() {
            self.expression.clear();
        }
        // The comma separates arguments in English and decimals in Russian.
        let decimal = text == "." || (text == "," && russian());
        if decimal {
            let separators: &[char] = if russian() {
                &['+', '-', '*', '/', '^', '(', ';', '%']
            } else {
                &['+', '-', '*', '/', '^', '(', ';', '%', ',']
            };
            let token = self.expression.rsplit(separators).next().unwrap_or("");
            // The number may go on after the cursor.
            let after = |c: char| c.is_ascii_digit() || c == '.' || (c == ',' && russian());
            let following =
                &self.tail[..self.tail.len() - self.tail.trim_start_matches(after).len()];
            let number = format!("{token}{following}");
            if number.contains('.') || (russian() && number.contains(',')) {
                return;
            }
            if token.is_empty() {
                self.push("0");
            }
        }
        if text.len() == 1 && text.as_bytes()[0].is_ascii_digit() {
            if matches!(self.last_name(), "pi" | "e") {
                self.push("*");
            }
            let zero = ["+0", "-0", "*0", "/0", "(0", ";0"]
                .iter()
                .any(|p| self.expression.ends_with(p))
                || (!russian() && self.expression.ends_with(",0"));
            if self.expression == "0" || zero {
                self.expression.pop();
            }
        }
        self.push(if text == "." { tr(".") } else { text });
    }

    /// The EE key: a power of ten after the number.
    fn exponent(&mut self) {
        if let Some(Ok(value)) = self.result.take() {
            self.expression = literal(&value);
        }
        self.evaluated = false;
        let operand = &self.expression[last_operand(&self.expression)..];
        let number = self.last_name().starts_with(|c: char| c.is_ascii_digit())
            && !operand.contains(['e', 'E']);
        if self.expression.is_empty() {
            self.push("0e");
        } else if number || self.expression.ends_with(['.', ',']) {
            self.push("e");
        } else {
            self.push("*10^");
        }
    }

    fn current_value(&self) -> Option<D> {
        self.result
            .clone()
            .unwrap_or_else(|| self.evaluate_input(&self.full()))
            .ok()
    }

    fn load(&mut self, value: D) {
        self.expression = literal(&value);
        self.tail.clear();
        self.evaluated = false;
        self.result = Some(Ok(value));
    }

    fn term(&mut self, text: &str) {
        if self.result.take().is_some() {
            self.expression.clear();
        }
        // A bracket after a function name opens its arguments.
        let name = self
            .last_name()
            .trim_start_matches(|c: char| c.is_ascii_digit());
        let call = text == "(" && precise::is_function(name);
        if !call
            && self
                .expression
                .ends_with(|ch: char| ch.is_ascii_alphanumeric() || ch == ')')
        {
            self.push("*");
        }
        self.push(text);
    }

    fn op(&mut self, text: &str) {
        self.evaluated = false;
        if let Some(Ok(value)) = self.result.take() {
            self.expression = literal(&value);
            // A negative result raised to a power keeps its sign.
            if text == "^" && self.expression.starts_with('-') {
                self.expression = format!("({})", self.expression);
            }
        } else if text == "^" {
            // As does a number negated with ±.
            let start = last_operand(&self.expression);
            if self.expression[start..].starts_with("-(") {
                self.expression.insert(start, '(');
                self.push(")");
            }
        }
        if self.expression.is_empty() && self.tail.is_empty() && text != "-" {
            self.push("0");
        }
        self.push(text);
    }

    fn evaluate_input(&self, expression: &str) -> Result<D, &'static str> {
        let input = crate::locale::math_input(expression);
        precise::compute(&input, self.angle).map_err(super::error_message)
    }

    fn calculate(&mut self) {
        // = again repeats the last operation on the result, as in Windows
        // Calculator: 2 + 3 = = gives 8.
        if self.evaluated
            && let Some(Ok(value)) = &self.result
        {
            let start = last_operand(&self.expression);
            if let Some(operator) = self.expression[..start]
                .chars()
                .next_back()
                .filter(|c| "+-*/^%".contains(*c))
            {
                let mut left = literal(value);
                if operator == '^' && left.starts_with('-') {
                    left = format!("({left})");
                }
                self.expression = format!("{left}{operator}{}", &self.expression[start..]);
            }
        }
        self.evaluated = true;
        let tail = std::mem::take(&mut self.tail);
        self.expression.push_str(&tail);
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
                .back()
                .is_none_or(|(previous, _)| previous != &expression)
        {
            self.history.push_back((expression, value.clone()));
            // Keep the same number of entries as Standard.
            if self.history.len() > HISTORY_LIMIT {
                self.history.pop_front();
            }
        }
        self.result = Some(result);
    }

    fn prefix_binary(&mut self, function: &str) {
        if !self.tail.is_empty() {
            // The operand before the cursor becomes the first argument.
            self.wrap(&format!("{function}("), ";");
        } else if let Some(value) = self.current_value() {
            self.expression = format!("{function}({value};");
            self.result = None;
        }
    }

    fn unary(&mut self, function: &str) {
        self.wrap(&format!("{function}("), ")");
    }
    fn wrap(&mut self, prefix: &str, suffix: &str) {
        if !self.tail.is_empty() {
            // Inside an expression only its text changes, around the operand
            // before the cursor.
            let start = last_operand(&self.expression);
            if start < self.expression.len() {
                self.expression.insert_str(start, prefix);
                self.push(suffix);
            } else if prefix != "(" {
                self.push(prefix);
            }
            return;
        }
        if self.result.is_none() {
            let start = last_operand(&self.expression);
            if start > 0 && start < self.expression.len() {
                let (before, last) = self.expression.split_at(start);
                self.expression = format!("{before}{prefix}{last}{suffix}");
                return;
            }
        }
        if let Some(input) = self.current_value() {
            let input = literal(&input);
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

/// Whether a character can be part of an expression.
fn in_expression(c: char) -> bool {
    c.is_ascii_alphanumeric() || c.is_whitespace() || "_+-*/%^()!.,;²³π√∛−×÷·".contains(c)
}

/// The size of the big line's text, larger in a wide window.
fn largest_text(width: f32) -> f32 {
    if width >= 480.0 { 34.0 } else { 24.0 }
}

/// Longest expression that typing builds. Results used again can be longer.
const MAX_TYPED: usize = 8192;

/// A value as text to compute with again, keeping every digit.
fn literal(value: &D) -> String {
    let value = value.normalized();
    let (digits, scale) = value.as_bigint_and_exponent();
    // The plain form has the digits before and after the point.
    let length = if scale > 0 {
        value.digits().max(scale.unsigned_abs())
    } else {
        value.digits() + scale.unsigned_abs()
    };
    if length <= 120 {
        value.to_plain_string()
    } else {
        format!("{digits}e{}", -scale)
    }
}

/// The expression as the display shows it, with long numbers, such as
/// earlier results, rounded to the 32 digits that results show.
fn tidy(expression: &str) -> String {
    let decimal = |c: char| c == '.' || (c == ',' && russian());
    let mut shown = String::with_capacity(expression.len());
    let mut rest = expression;
    while let Some(start) = rest.find(|c: char| c.is_ascii_digit()) {
        shown.push_str(&rest[..start]);
        rest = &rest[start..];
        let mut end = rest
            .find(|c: char| !c.is_ascii_digit() && !decimal(c))
            .unwrap_or(rest.len());
        // An exponent belongs to its number.
        let tail = &rest.as_bytes()[end..];
        if matches!(tail.first(), Some(b'e' | b'E')) {
            let sign = usize::from(matches!(tail.get(1), Some(b'+' | b'-')));
            let digits = tail[1 + sign..]
                .iter()
                .take_while(|b| b.is_ascii_digit())
                .count();
            if digits > 0 {
                end += 1 + sign + digits;
            }
        }
        let number = &rest[..end];
        let long = number.bytes().filter(u8::is_ascii_digit).count() > 34;
        match number.replace(',', ".").parse::<D>() {
            Ok(value) if long => shown.push_str(&rustcalc::format::scientific(&value)),
            _ => shown.push_str(number),
        }
        rest = &rest[end..];
    }
    shown.push_str(rest);
    shown
}

/// Where the last operand of an expression starts: after the last operator or
/// open bracket outside brackets. A minus sign that negates belongs to its
/// operand, as does the sign of an exponent.
fn last_operand(expression: &str) -> usize {
    let mut depth = 0;
    for (index, ch) in expression.char_indices().rev() {
        match ch {
            ')' => depth += 1,
            '(' if depth > 0 => depth -= 1,
            '(' => return index + 1,
            ';' if depth == 0 => return index + 1,
            ',' if depth == 0 && !russian() => return index + 1,
            '+' | '-' | '*' | '/' | '^' | '%' if depth == 0 => {
                let before = &expression[..index];
                let binary =
                    before.ends_with(|c: char| c.is_alphanumeric() || ").,!²³".contains(c));
                let exponent = before.strip_suffix(['e', 'E']).is_some_and(|number| {
                    number
                        .trim_end_matches(|c: char| c.is_ascii_digit() || c == '.' || c == ',')
                        .len()
                        < number.len()
                });
                if binary && !exponent {
                    return index + 1;
                }
            }
            _ => {}
        }
    }
    0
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
    fn typed(text: &str) -> Scientific {
        let mut c = Scientific::default();
        for ch in text.chars() {
            c.typed(&ch.to_string());
        }
        c
    }

    fn shown(c: &Scientific) -> String {
        match &c.result {
            Some(Ok(v)) => rustcalc::format::scientific(v),
            other => format!("{other:?}"),
        }
    }

    #[test]
    fn typing_spells_functions_and_separates_arguments() {
        crate::Language::English.activate();
        for (text, want) in [
            ("sin(30)", "0.5"),
            ("exp(0)+1", "2"),
            ("root(8.5,1)", "8.5"),
            ("2e3", "2000"),
            ("5!", "120"),
            ("2^10", "1024"),
            ("7%3", "1"),
            ("1/3=*3=-1", "0"),
            ("5=!", "120"),
            ("2-7=^2", "25"),
            ("3=²", "9"),
        ] {
            let mut c = typed(text);
            c.calculate_once();
            assert_eq!(shown(&c), want, "{text}: {}", c.expression);
        }
        crate::Language::System.activate();
    }

    #[test]
    fn equals_again_repeats_the_last_operation() {
        let mut c = typed("2+3=");
        assert_eq!(shown(&c), "5");
        c.calculate();
        assert_eq!(shown(&c), "8");
        c.calculate();
        assert_eq!(shown(&c), "11");
        let mut c = typed("10-2*3==");
        assert_eq!(shown(&c), "12", "{}", c.expression);
        c.command("π");
        c.calculate();
        c.calculate();
        assert!(shown(&c).starts_with("3.14159"));
    }

    #[test]
    fn keys_after_constants_brackets_and_results_stay_valid() {
        let press = |keys: &str| {
            let mut c = Scientific::default();
            for key in keys.split_whitespace() {
                c.command(key);
            }
            c.calculate_once();
            shown(&c)
        };
        assert_eq!(press("e 2"), "2");
        assert_eq!(press("π exp 1"), "31.415926535897932384626433832795");
        assert_eq!(press("2 exp 4 0 = exp 2"), "2e+42");
        assert_eq!(press("2 exp − 3 x²"), "0.000004");
        assert_eq!(press("2 ± xʸ 2 ="), "4");
        assert_eq!(press("2 × 3 ± x² ="), "18");
        // A result of more digits than the old limit can be used again.
        assert_eq!(press("1 0 0 0 n! = ÷ 9 9 9 n! ="), "1000");
    }

    #[test]
    fn ignores_characters_that_expressions_cannot_hold() {
        crate::Language::English.activate();
        let mut c = typed("2+ы$?3#");
        assert_eq!(c.expression, "2+3");
        for text in ["$5 and ы", "{1}"] {
            c.paste(text);
            assert_eq!(c.expression, "2+3", "{text}");
        }
        c.calculate();
        c.typed("ы");
        assert_eq!(shown(&c), "5");
        c.paste("2 × 3 =");
        c.calculate_once();
        assert_eq!(shown(&c), "6");
        crate::Language::System.activate();
    }

    #[test]
    fn edits_at_the_cursor() {
        crate::Language::English.activate();
        let mut c = typed("12+34");
        c.move_cursor(Key::ArrowLeft);
        c.move_cursor(Key::ArrowLeft);
        c.command("⌫");
        c.typed("*");
        assert_eq!((c.expression.as_str(), c.tail.as_str()), ("12*", "34"));
        c.move_cursor(Key::Home);
        c.typed("(");
        c.move_cursor(Key::End);
        c.typed(")");
        assert_eq!(c.full(), "(12*34)");
        c.calculate();
        assert_eq!(shown(&c), "408");
        // The first press after a result goes back to the expression.
        c.move_cursor(Key::ArrowLeft);
        assert_eq!((c.result.is_none(), c.tail.as_str()), (true, ""));
        for _ in 0..4 {
            c.move_cursor(Key::ArrowLeft);
        }
        c.command("√x");
        assert_eq!(
            (c.expression.as_str(), c.tail.as_str()),
            ("(sqrt(12)", "*34)")
        );
        c.calculate();
        assert!(shown(&c).starts_with("117.77"), "{}", shown(&c));
        let mut c = typed("1.5");
        c.move_cursor(Key::ArrowLeft);
        c.move_cursor(Key::ArrowLeft);
        c.typed(".");
        assert_eq!(c.full(), "1.5");
        c.command("C");
        assert_eq!(c.full(), "");
        crate::Language::System.activate();
    }

    #[test]
    fn groups_the_digits_of_results_only() {
        crate::Language::English.activate();
        let mut c = typed("1234*1000");
        assert_eq!(c.full(), "1234*1000");
        c.calculate();
        assert_eq!(c.shown_result().as_deref(), Some("1,234,000"));
        c.typed("-");
        assert_eq!(c.full(), "1234000-");
        crate::Language::Russian.activate();
        let mut c = typed("0-1234,5=");
        assert_eq!(c.shown_result().as_deref(), Some("−1\u{a0}234,5"));
        c.fixed = true;
        assert_eq!(c.shown_result().as_deref(), Some("−1,2345e+3"));
        crate::Language::System.activate();
    }

    #[test]
    fn shows_long_numbers_rounded() {
        assert_eq!(tidy("2+3"), "2+3");
        assert_eq!(
            tidy("1024.4999999999999999999999999999999999999999999999999999999999998^10"),
            "1024.5^10"
        );
        assert_eq!(tidy("sin(1e-40)*5e2"), "sin(1e-40)*5e2");
    }

    #[test]
    fn pasting_reads_grouped_numbers() {
        crate::Language::English.activate();
        let mut c = typed("1+");
        c.paste(" 1,234.5\n");
        c.calculate_once();
        assert_eq!(shown(&c), "1235.5");
        c.paste("sin(30)*2");
        c.calculate_once();
        assert_eq!(shown(&c), "1");
        crate::Language::System.activate();
    }

    impl Scientific {
        /// = unless the last key already was =.
        fn calculate_once(&mut self) {
            if !self.evaluated || self.result.is_none() {
                self.calculate();
            }
        }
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
