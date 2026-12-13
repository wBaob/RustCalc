#![cfg_attr(all(target_os = "windows", not(test)), windows_subsystem = "windows")]

mod calculator;

use calculator::{format_number, Action, Calculator, Operator};
use eframe::egui::{
    self, Align, Button, Color32, Event, Frame, Key, Label, Layout, Margin, Modifiers, RichText,
    ScrollArea, Stroke, Ui, Vec2,
};

const BACKGROUND: Color32 = Color32::from_rgb(17, 25, 35);
const DISPLAY: Color32 = Color32::from_rgb(10, 19, 28);
const NUMBER: Color32 = Color32::from_rgb(36, 48, 63);
const FUNCTION: Color32 = Color32::from_rgb(26, 38, 52);
const OPERATOR: Color32 = Color32::from_rgb(32, 55, 64);
const ACCENT: Color32 = Color32::from_rgb(111, 225, 199);
const TEXT: Color32 = Color32::from_rgb(243, 249, 249);
const MUTED: Color32 = Color32::from_rgb(166, 187, 199);
const BORDER: Color32 = Color32::from_rgb(60, 80, 95);

use Action::*;
use Operator::*;

const KEYPAD: [[(&str, Action, &str); 4]; 6] = [
    [
        ("%", Percent, "Процент"),
        ("CE", ClearEntry, "Очистить ввод"),
        ("C", Clear, "Сбросить вычисление"),
        ("DEL", Backspace, "Удалить последний символ"),
    ],
    [
        ("1/x", Inverse, "Обратное число"),
        ("x²", Square, "Квадрат"),
        ("√x", Root, "Квадратный корень"),
        ("÷", Binary(Divide), "Деление"),
    ],
    [
        ("7", Digit('7'), ""),
        ("8", Digit('8'), ""),
        ("9", Digit('9'), ""),
        ("×", Binary(Multiply), "Умножение"),
    ],
    [
        ("4", Digit('4'), ""),
        ("5", Digit('5'), ""),
        ("6", Digit('6'), ""),
        ("−", Binary(Subtract), "Вычитание"),
    ],
    [
        ("1", Digit('1'), ""),
        ("2", Digit('2'), ""),
        ("3", Digit('3'), ""),
        ("+", Binary(Add), "Сложение"),
    ],
    [
        ("±", Negate, "Сменить знак"),
        ("0", Digit('0'), ""),
        (",", Decimal, "Десятичная запятая"),
        ("=", Equals, "Равно"),
    ],
];

const MEMORY_KEYS: [(&str, Action, &str); 5] = [
    ("MC", MemoryClear, "Очистить память"),
    ("MR", MemoryRecall, "Вставить число из памяти"),
    ("M+", MemoryAdd, "Прибавить к памяти"),
    ("M−", MemorySubtract, "Вычесть из памяти"),
    ("MS", MemoryStore, "Сохранить число в памяти"),
];

#[derive(Default)]
struct CalculatorApp {
    calculator: Calculator,
    show_history: bool,
}

impl CalculatorApp {
    fn keyboard(&mut self, context: &egui::Context) {
        let events = context.input(|input| input.events.clone());
        for event in events {
            let action = match event {
                Event::Text(text) => match text.as_str() {
                    "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" => {
                        Digit(text.as_bytes()[0] as char)
                    }
                    "." | "," => Decimal,
                    "+" => Binary(Add),
                    "-" | "−" => Binary(Subtract),
                    "*" | "×" => Binary(Multiply),
                    "/" | "÷" => Binary(Divide),
                    "=" => Equals,
                    "%" => Percent,
                    _ => continue,
                },
                Event::Key {
                    key,
                    pressed: true,
                    modifiers: Modifiers::NONE,
                    ..
                } => {
                    let action = match key {
                        Key::Enter
                            if self.show_history
                                && context.memory(|memory| memory.focused().is_some()) =>
                        {
                            continue
                        }
                        Key::Enter => Equals,
                        Key::Backspace => Backspace,
                        Key::Escape if self.show_history => {
                            self.show_history = false;
                            continue;
                        }
                        Key::Escape => Clear,
                        Key::Delete => ClearEntry,
                        Key::F9 => Negate,
                        _ => continue,
                    };
                    context.input_mut(|input| input.consume_key(Modifiers::NONE, key));
                    action
                }
                Event::Copy => {
                    if let Some(number) = self.calculator.number_for_clipboard() {
                        context.copy_text(number);
                    }
                    continue;
                }
                Event::Paste(text) => {
                    self.calculator.paste_number(&text);
                    self.show_history = false;
                    continue;
                }
                _ => continue,
            };
            self.calculator.press(action);
            self.show_history = false;
        }
    }

    fn header(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Калькулятор").size(23.0).strong().color(TEXT));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let label = if self.show_history {
                    "К кнопкам"
                } else {
                    "История"
                };
                if ui
                    .add(chip(label, true).min_size(Vec2::new(93.0, 31.0)))
                    .clicked()
                {
                    self.show_history = !self.show_history;
                }
            });
        });
    }

    fn display(&self, ui: &mut Ui) {
        Frame::new()
            .fill(DISPLAY)
            .stroke(Stroke::new(1.0_f32, BORDER))
            .corner_radius(17)
            .inner_margin(Margin::symmetric(17, 13))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let equation = if self.calculator.equation().is_empty() {
                    " "
                } else {
                    self.calculator.equation()
                };
                display_line(ui, equation, 16.0, MUTED, 23.0);
                let value = self.calculator.display();
                let font_size = (ui.available_width() / (value.chars().count() as f32 * 0.66))
                    .clamp(17.0, 49.0);
                display_line(ui, &value, font_size, TEXT, 61.0);
            });
    }

    fn keys(&mut self, ui: &mut Ui) {
        let width = ui.available_width();
        let gap = ui.spacing().item_spacing.x;
        ui.horizontal(|ui| {
            let key_width = (width - 4.0 * gap) / 5.0;
            for (label, action, hint) in MEMORY_KEYS {
                let enabled = !matches!(action, MemoryClear | MemoryRecall)
                    || self.calculator.memory.is_some();
                if ui
                    .add_enabled(
                        enabled,
                        chip(label, self.calculator.memory.is_some())
                            .min_size(Vec2::new(key_width, 32.0)),
                    )
                    .on_hover_text(hint)
                    .clicked()
                {
                    self.calculator.press(action);
                }
            }
        });
        ui.add_space(4.0);

        let key_width = (width - 3.0 * gap) / 4.0;
        let row_spacing = ui.spacing().item_spacing.y;
        let key_height = ((ui.available_height() - 5.0 * row_spacing) / 6.0).clamp(35.0, 96.0);
        for row in KEYPAD {
            ui.horizontal(|ui| {
                for (label, action, hint) in row {
                    let (fill, color, size) = match action {
                        Equals => (ACCENT, DISPLAY, 30.0),
                        Binary(_) => (OPERATOR, ACCENT, 27.0),
                        Digit(_) | Decimal => (NUMBER, TEXT, 25.0),
                        _ => (FUNCTION, MUTED, 19.0),
                    };
                    let button = Button::new(RichText::new(label).size(size).color(color))
                        .fill(fill)
                        .corner_radius(10);
                    let mut response = ui.add_sized([key_width, key_height], button);
                    if !hint.is_empty() {
                        response = response.on_hover_text(hint);
                    }
                    if response.clicked() {
                        self.calculator.press(action);
                    }
                }
            });
        }
    }

    fn history(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("История вычислений").size(18.0).color(TEXT));
            if !self.calculator.history.is_empty() {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.add(chip("Очистить", false)).clicked() {
                        self.calculator.history.clear();
                    }
                });
            }
        });
        if self.calculator.history.is_empty() {
            ui.label(RichText::new("Завершённые вычисления появятся здесь.").color(MUTED));
        }

        let mut recalled = None;
        ScrollArea::vertical().show(ui, |ui| {
            for (index, item) in self.calculator.history.iter().enumerate().rev() {
                let label = format!("{}\n{}", item.expression, format_number(item.result));
                if ui
                    .add_sized(
                        [ui.available_width(), 57.0],
                        Button::new(RichText::new(label).size(18.0).color(TEXT))
                            .fill(FUNCTION)
                            .corner_radius(10),
                    )
                    .clicked()
                {
                    recalled = Some(index);
                }
            }
        });
        if let Some(index) = recalled {
            self.calculator.recall_history(index);
            self.show_history = false;
        }
    }
}

impl eframe::App for CalculatorApp {
    fn update(&mut self, context: &egui::Context, _frame: &mut eframe::Frame) {
        self.keyboard(context);
        egui::CentralPanel::default()
            .frame(Frame::new().fill(BACKGROUND).inner_margin(Margin::same(16)))
            .show(context, |ui| {
                ui.spacing_mut().item_spacing = Vec2::new(7.0, 7.0);
                self.header(ui);
                ui.add_space(4.0);
                self.display(ui);
                ui.add_space(4.0);
                if self.show_history {
                    self.history(ui);
                } else {
                    self.keys(ui);
                }
            });
    }
}

fn display_line(ui: &mut Ui, text: &str, size: f32, color: Color32, height: f32) {
    let width = ui.available_width();
    ui.allocate_ui_with_layout(
        [width, height].into(),
        Layout::right_to_left(Align::Center),
        |ui| {
            ui.add(Label::new(RichText::new(text).size(size).color(color)).truncate());
        },
    );
}

fn chip(label: &str, active: bool) -> Button<'_> {
    let color = if active { ACCENT } else { MUTED };
    Button::new(RichText::new(label).size(14.0).color(color))
        .fill(FUNCTION)
        .corner_radius(8)
}

fn calculator_icon() -> egui::IconData {
    const SIDE: u32 = 32;
    let mut rgba = vec![0; (SIDE * SIDE * 4) as usize];
    for y in 0..SIDE {
        for x in 0..SIDE {
            let color = match (x, y) {
                (7..=24, 7..=12) | (20..=24, 16..=24) => ACCENT,
                (7..=11 | 13..=17, 16..=19 | 21..=24) => MUTED,
                (5..=26, 3..=28) | (3..=28, 5..=26) => OPERATOR,
                _ => continue,
            };
            let offset = ((y * SIDE + x) * 4) as usize;
            rgba[offset..offset + 4].copy_from_slice(&color.to_array());
        }
    }
    egui::IconData {
        rgba,
        width: SIDE,
        height: SIDE,
    }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Калькулятор • Rust")
            .with_inner_size([420.0, 610.0])
            .with_min_inner_size([345.0, 510.0])
            .with_icon(calculator_icon()),
        ..Default::default()
    };
    eframe::run_native(
        "Калькулятор • Rust",
        options,
        Box::new(|creation| {
            let mut visuals = egui::Visuals::dark();
            visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, ACCENT);
            visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, ACCENT);
            creation.egui_ctx.set_visuals(visuals);
            Ok(Box::new(CalculatorApp::default()))
        }),
    )
}
