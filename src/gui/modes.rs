use crate::locale::tr;
#[path = "advanced.rs"]
mod advanced;
#[path = "units.rs"]
mod units;

use super::{caption, control, font, label, rect, semibold, Page, Palette, Tone};
use chrono::{Datelike, Days, Months, NaiveDate};
use eframe::egui::{self, Align2, Key, Rect, RichText, Ui, Vec2};
use serde::Deserialize;
use std::{sync::mpsc, time::Duration};

#[derive(Default)]
pub struct Modes {
    scientific: advanced::Scientific,
    programmer: advanced::Programmer,
    graph: advanced::Graph,
    dates: Dates,
    converter: Conversion,
}

impl Modes {
    pub fn show(&mut self, page: Page, ui: &mut Ui, palette: Palette) {
        match page {
            Page::Scientific => self.scientific.show(ui, palette),
            Page::Programmer => self.programmer.show(ui, palette),
            Page::Graphing => self.graph.show(ui, palette),
            Page::Date => self.dates.show(ui, palette),
            Page::Convert(kind) => self.converter.show(kind, ui, palette),
            Page::Standard | Page::Settings => unreachable!(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Converter {
    Currency,
    Volume,
    Length,
    Weight,
    Temperature,
    Energy,
    Area,
    Speed,
    Time,
    Power,
    Data,
    Pressure,
    Angle,
}

impl Converter {
    pub const ALL: &[Self] = &[
        Self::Currency,
        Self::Volume,
        Self::Length,
        Self::Weight,
        Self::Temperature,
        Self::Energy,
        Self::Area,
        Self::Speed,
        Self::Time,
        Self::Power,
        Self::Data,
        Self::Pressure,
        Self::Angle,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Self::Currency => "Currency",
            Self::Volume => "Volume",
            Self::Length => "Length",
            Self::Weight => "Weight and mass",
            Self::Temperature => "Temperature",
            Self::Energy => "Energy",
            Self::Area => "Area",
            Self::Speed => "Speed",
            Self::Time => "Time",
            Self::Power => "Power",
            Self::Data => "Data",
            Self::Pressure => "Pressure",
            Self::Angle => "Angle",
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            Self::Currency => "\u{eb0d}",
            Self::Volume => "\u{f1aa}",
            Self::Length => "\u{ecc6}",
            Self::Weight => "\u{f4c1}",
            Self::Temperature => "\u{e7a3}",
            Self::Energy => "\u{ecad}",
            Self::Area => "\u{e809}",
            Self::Speed => "\u{eada}",
            Self::Time => "\u{e917}",
            Self::Power => "\u{e945}",
            Self::Data => "\u{f20f}",
            Self::Pressure => "\u{ec4a}",
            Self::Angle => "\u{f515}",
        }
    }

    fn units(self) -> &'static [Unit] {
        match self {
            Self::Volume => units::VOLUME,
            Self::Length => units::LENGTH,
            Self::Weight => units::WEIGHT,
            Self::Temperature => units::TEMPERATURE,
            Self::Energy => units::ENERGY,
            Self::Area => units::AREA,
            Self::Speed => units::SPEED,
            Self::Time => units::TIME,
            Self::Power => units::POWER,
            Self::Data => units::DATA,
            Self::Pressure => units::PRESSURE,
            Self::Angle => units::ANGLE,
            Self::Currency => &[],
        }
    }

    fn default_units(self) -> (usize, usize) {
        let pair = match self {
            Self::Volume => ("Liters", "Gallons (US)"),
            Self::Length => ("Centimeters", "Inches"),
            Self::Weight => ("Kilograms", "Pounds"),
            Self::Temperature => ("Fahrenheit", "Celsius"),
            Self::Energy => ("Joules", "Calories"),
            Self::Area => ("Square meters", "Square feet"),
            Self::Speed => ("Miles per hour", "Kilometers per hour"),
            Self::Time => ("Hours", "Minutes"),
            Self::Power => ("Kilowatts", "Horsepower"),
            Self::Data => ("Gigabytes", "Megabytes"),
            Self::Pressure => ("Atmospheres", "Kilopascals"),
            Self::Angle => ("Degrees", "Radians"),
            Self::Currency => return (0, 1),
        };
        let units = self.units();
        let first = units
            .iter()
            .position(|u| u.name.contains(pair.0))
            .unwrap_or(0);
        let second = units
            .iter()
            .position(|u| u.name.contains(pair.1))
            .unwrap_or(1);
        (first, second)
    }
}

#[derive(Clone, Copy)]
struct Unit {
    name: &'static str,
    factor: f64,
    offset: f64,
}

impl Unit {
    const fn new(name: &'static str, factor: f64, offset: f64) -> Self {
        Self {
            name,
            factor,
            offset,
        }
    }

    fn convert(self, quantity: f64, to: Self) -> f64 {
        (quantity * self.factor + self.offset - to.offset) / to.factor
    }
}

struct Conversion {
    kind: Converter,
    input: String,
    source: usize,
    target: usize,
    currency: CurrencyData,
}

impl Default for Conversion {
    fn default() -> Self {
        let (source, target) = Converter::Length.default_units();
        Self {
            kind: Converter::Length,
            input: "0".into(),
            source,
            target,
            currency: CurrencyData::default(),
        }
    }
}

impl Conversion {
    fn show(&mut self, kind: Converter, ui: &mut Ui, palette: Palette) {
        if self.kind != kind {
            self.kind = kind;
            self.input = "0".into();
            (self.source, self.target) = kind.default_units();
        }
        if kind == Converter::Currency && !self.currency.started {
            self.currency.refresh(ui.ctx());
        }
        self.currency.poll();
        let bounds = ui.max_rect();
        let focus = ui.memory(|m| m.focused().is_some());
        for event in ui.input(|i| i.events.clone()) {
            match event {
                egui::Event::Text(text) if text.len() == 1 => self.edit(&text),
                egui::Event::Key {
                    key: Key::Backspace,
                    pressed: true,
                    ..
                } => self.edit("Backspace"),
                egui::Event::Key {
                    key: Key::Delete | Key::Escape,
                    pressed: true,
                    ..
                } => self.edit("CE"),
                egui::Event::Paste(text)
                    if text
                        .trim()
                        .replace(',', ".")
                        .parse::<f64>()
                        .is_ok_and(f64::is_finite) =>
                {
                    self.input = text.trim().replace(',', ".");
                }
                egui::Event::Copy if !focus => ui.ctx().copy_text(crate::decimal(&self.input)),
                _ => {}
            }
        }

        let left = bounds.left() + 9.0;
        let top = bounds.top() + 7.0;
        let amount = self.input.parse().unwrap_or(0.0);
        let names: Vec<&str> = if kind == Converter::Currency {
            self.currency
                .rows
                .iter()
                .map(|row| row.quote.as_str())
                .collect()
        } else {
            kind.units().iter().map(|u| u.name).collect()
        };
        label(
            ui,
            rect(left, top, bounds.width() - 20.0, 52.0),
            &crate::decimal(&self.input),
            semibold(38.0),
            palette.ink,
            Align2::LEFT_CENTER,
        );
        combo(
            ui,
            rect(left, top + 55.0, bounds.width() - 22.0, 27.0),
            "from",
            &mut self.source,
            &names,
        );
        let result = if kind == Converter::Currency {
            self.currency.convert(amount, self.source, self.target)
        } else {
            let units = kind.units();
            Some(units[self.source].convert(amount, units[self.target]))
        };
        let shown = result.map(format_value).unwrap_or_else(|| "—".into());
        label(
            ui,
            rect(left, top + 83.0, bounds.width() - 20.0, 52.0),
            &crate::decimal(&shown),
            semibold(38.0),
            palette.ink,
            Align2::LEFT_CENTER,
        );
        combo(
            ui,
            rect(left, top + 136.0, bounds.width() - 22.0, 27.0),
            "to",
            &mut self.target,
            &names,
        );

        if kind == Converter::Currency {
            let message = if self.currency.loading.is_some() {
                "Updating rates…".to_owned()
            } else if self.currency.error {
                "Couldn't update rates".to_owned()
            } else {
                self.currency
                    .rate_date(self.source, self.target)
                    .map(|date| format!("{} {date}", tr("Rates as of")))
                    .unwrap_or_default()
            };
            label(
                ui,
                rect(left, top + 163.0, bounds.width() - 81.0, 24.0),
                &message,
                font(11.0),
                palette.secondary,
                Align2::LEFT_CENTER,
            );
            if control(
                ui,
                rect(bounds.right() - 74.0, top + 163.0, 64.0, 25.0),
                caption("Update", "Update rates", 12.0),
                Tone::Clear,
                palette,
            ) {
                self.currency.refresh(ui.ctx());
            }
        }

        let keypad_bounds = Rect::from_min_max(
            egui::pos2(bounds.left(), top + 192.0),
            bounds.max - Vec2::new(0.0, 4.0),
        );
        let buttons = [
            ("CE", "Clear entry"),
            ("⌫", "Backspace"),
            ("±", "Change sign"),
            ("7", "7"),
            ("8", "8"),
            ("9", "9"),
            ("4", "4"),
            ("5", "5"),
            ("6", "6"),
            ("1", "1"),
            ("2", "2"),
            ("3", "3"),
            ("0", "0"),
            (".", "Decimal separator"),
            ("⇄", "Swap units"),
        ];
        for (index, (text, name)) in buttons.into_iter().enumerate() {
            let face = if text == "⌫" {
                super::glyph("\u{e94f}", name, 16.0)
            } else {
                caption(text, name, 16.0)
            };
            let tone = if index < 3 || index == 14 {
                Tone::Fill
            } else {
                Tone::Number
            };
            if control(
                ui,
                grid_cell(keypad_bounds, index, 3, 5, 2.0),
                face,
                tone,
                palette,
            ) {
                if index == 14 {
                    std::mem::swap(&mut self.source, &mut self.target);
                    if let Some(value) = result {
                        self.input = format_value(value);
                    }
                } else {
                    self.edit(if name == "Backspace" { name } else { text });
                }
            }
        }
    }

    fn edit(&mut self, edit: &str) {
        match edit {
            "CE" => self.input = "0".into(),
            "Backspace" => {
                self.input.pop();
                if self.input.is_empty() || self.input == "-" {
                    self.input = "0".into();
                }
            }
            "±" | "-" => {
                if self.input.starts_with('-') {
                    self.input.remove(0);
                } else {
                    self.input.insert(0, '-');
                }
            }
            "." | "," if !self.input.contains('.') => self.input.push('.'),
            "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" if self.input.len() < 17 => {
                if self.input == "0" || self.input == "-0" {
                    self.input.pop();
                }
                self.input.push_str(edit);
            }
            _ => {}
        }
    }
}

fn combo(ui: &mut Ui, bounds: Rect, id: &str, index: &mut usize, names: &[&str]) {
    ui.scope_builder(egui::UiBuilder::new().max_rect(bounds), |ui| {
        egui::ComboBox::from_id_salt(id)
            .selected_text(tr(names.get(*index).copied().unwrap_or("Currency")))
            .width(bounds.width().min(236.0))
            .show_ui(ui, |ui| {
                for (i, name) in names.iter().enumerate() {
                    ui.selectable_value(index, i, tr(name));
                }
            });
    });
}

#[derive(Deserialize)]
struct Rate {
    quote: String,
    date: String,
    rate: f64,
}

type RateResult = Result<Vec<Rate>, ureq::Error>;

#[derive(Default)]
struct CurrencyData {
    started: bool,
    loading: Option<mpsc::Receiver<RateResult>>,
    rows: Vec<Rate>,
    error: bool,
}

impl CurrencyData {
    fn refresh(&mut self, ctx: &egui::Context) {
        if self.loading.is_some() {
            return;
        }
        self.started = true;
        self.error = false;
        let (sender, receiver) = mpsc::channel();
        let context = ctx.clone();
        self.loading = Some(receiver);
        std::thread::spawn(move || {
            let _ = sender.send(fetch_rates());
            context.request_repaint();
        });
    }

    fn poll(&mut self) {
        if let Some(receiver) = &self.loading {
            match receiver.try_recv() {
                Ok(Ok(rows)) => {
                    self.rows = rows;
                    self.loading = None;
                }
                Ok(Err(_)) | Err(mpsc::TryRecvError::Disconnected) => {
                    self.error = true;
                    self.loading = None;
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
    }

    fn convert(&self, value: f64, source: usize, dest: usize) -> Option<f64> {
        Some(value / self.rows.get(source)?.rate * self.rows.get(dest)?.rate)
    }

    fn rate_date(&self, source: usize, dest: usize) -> Option<&str> {
        let a = self.rows.get(source)?.date.as_str();
        let b = self.rows.get(dest)?.date.as_str();
        Some(if a.is_empty() {
            b
        } else if b.is_empty() {
            a
        } else {
            a.min(b)
        })
    }
}

fn fetch_rates() -> RateResult {
    use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
    let agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(12)))
        .tls_config(
            TlsConfig::builder()
                .provider(TlsProvider::NativeTls)
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .build()
        .new_agent();
    let mut rows: Vec<Rate> = agent
        .get("https://api.frankfurter.dev/v2/rates?base=USD")
        .call()?
        .body_mut()
        .read_json()?;
    rows.retain(|r| r.rate.is_finite() && r.rate > 0.0 && !r.quote.eq_ignore_ascii_case("USD"));
    rows.sort_by(|a, b| a.quote.cmp(&b.quote));
    if let Some(pos) = rows.iter().position(|r| r.quote == "EUR") {
        let eur = rows.remove(pos);
        rows.insert(0, eur);
    }
    rows.insert(
        0,
        Rate {
            quote: "USD".into(),
            rate: 1.0,
            date: String::new(),
        },
    );
    Ok(rows)
}

struct Dates {
    from: NaiveDate,
    to: NaiveDate,
    delta: [u32; 3],
    mode: DateMode,
    subtract: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DateMode {
    Difference,
    Shift,
}

impl Default for Dates {
    fn default() -> Self {
        let today = chrono::Local::now().date_naive();
        Self {
            from: today,
            to: today,
            delta: [0; 3],
            mode: DateMode::Difference,
            subtract: false,
        }
    }
}

impl Dates {
    fn show(&mut self, ui: &mut Ui, palette: Palette) {
        ui.add_space(5.0);
        ui.scope_builder(
            egui::UiBuilder::new().max_rect(ui.max_rect().shrink2(Vec2::new(6.0, 0.0))),
            |ui| {
                egui::ComboBox::from_id_salt("date-mode")
                    .selected_text(if self.mode == DateMode::Difference {
                        tr("Difference between dates")
                    } else {
                        tr("Add or subtract days")
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut self.mode,
                            DateMode::Difference,
                            tr("Difference between dates"),
                        );
                        ui.selectable_value(
                            &mut self.mode,
                            DateMode::Shift,
                            tr("Add or subtract days"),
                        );
                    });
                ui.add_space(23.0);
                ui.label(tr("From"));
                ui.add_space(4.0);
                calendar(ui, &mut self.from, "from");
                ui.add_space(17.0);
                let output = match self.mode {
                    DateMode::Difference => {
                        ui.label(tr("To"));
                        ui.add_space(4.0);
                        calendar(ui, &mut self.to, "to");
                        ui.add_space(20.0);
                        ui.label(tr("Difference"));
                        describe_difference(self.from, self.to)
                    }
                    DateMode::Shift => {
                        ui.horizontal(|ui| {
                            ui.radio_value(&mut self.subtract, false, tr("Add"));
                            ui.radio_value(&mut self.subtract, true, tr("Subtract"));
                        });
                        ui.horizontal(|ui| {
                            for (i, name) in ["Years", "Months", "Days"].into_iter().enumerate() {
                                ui.vertical(|ui| {
                                    ui.label(tr(name));
                                    ui.add(
                                        egui::DragValue::new(&mut self.delta[i])
                                            .range(0..=if i == 0 { 9999 } else { 36600 }),
                                    );
                                });
                            }
                        });
                        ui.add_space(18.0);
                        ui.label(tr("Date"));
                        shift_date(self.from, self.delta, self.subtract)
                            .map(date_text)
                            .unwrap_or_else(|| tr("Date out of range").into())
                    }
                };
                ui.label(
                    RichText::new(output)
                        .font(semibold(24.0))
                        .color(palette.ink),
                );
            },
        );
    }
}

fn duration(count: u32, unit: &str) -> String {
    if !crate::russian() {
        return format!("{count} {unit}{}", if count == 1 { "" } else { "s" });
    }
    let forms = match unit {
        "year" => ["год", "года", "лет"],
        "month" => ["месяц", "месяца", "месяцев"],
        "week" => ["неделя", "недели", "недель"],
        _ => ["день", "дня", "дней"],
    };
    let index = match (count % 100, count % 10) {
        (11..=14, _) => 2,
        (_, 1) => 0,
        (_, 2..=4) => 1,
        _ => 2,
    };
    format!("{count} {}", forms[index])
}

fn date_text(date: NaiveDate) -> String {
    if crate::russian() {
        date.format("%d.%m.%Y").to_string()
    } else {
        date.format("%A, %B %e, %Y").to_string()
    }
}

fn calendar(ui: &mut Ui, date: &mut NaiveDate, id: &str) {
    ui.push_id(id, |ui| {
        let key = ui.id().with("calendar-month");
        let mut month = ui
            .data(|d| d.get_temp::<NaiveDate>(key))
            .unwrap_or_else(|| date.with_day(1).unwrap());
        ui.menu_button(date_text(*date), |ui| {
            let ru = crate::russian();
            ui.horizontal(|ui| {
                if ui.small_button("<").clicked() {
                    month = month.checked_sub_months(Months::new(1)).unwrap_or(month);
                }
                let names = [
                    "Январь",
                    "Февраль",
                    "Март",
                    "Апрель",
                    "Май",
                    "Июнь",
                    "Июль",
                    "Август",
                    "Сентябрь",
                    "Октябрь",
                    "Ноябрь",
                    "Декабрь",
                ];
                ui.label(if ru {
                    names[month.month0() as usize].to_owned()
                } else {
                    month.format("%B").to_string()
                });
                let mut year = month.year();
                if ui
                    .add(egui::DragValue::new(&mut year).range(1..=9999))
                    .changed()
                {
                    month = month.with_year(year).unwrap_or(month);
                }
                if ui.small_button(">").clicked() {
                    month = month.checked_add_months(Months::new(1)).unwrap_or(month);
                }
            });
            let weekdays = if ru {
                ["Пн", "Вт", "Ср", "Чт", "Пт", "Сб", "Вс"]
            } else {
                ["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"]
            };
            let offset = if ru {
                month.weekday().num_days_from_monday()
            } else {
                month.weekday().num_days_from_sunday()
            };
            egui::Grid::new("days")
                .min_col_width(23.0)
                .spacing(Vec2::new(2.0, 2.0))
                .show(ui, |ui| {
                    for name in weekdays {
                        ui.label(name);
                    }
                    ui.end_row();
                    for i in 0..42u32 {
                        if let Some(day) = i
                            .checked_sub(offset)
                            .and_then(|index| month.with_day(index + 1))
                        {
                            if ui
                                .selectable_label(day == *date, day.day().to_string())
                                .clicked()
                            {
                                *date = day;
                                ui.close_menu();
                            }
                        } else {
                            ui.label("");
                        }
                        if i % 7 == 6 {
                            ui.end_row();
                        }
                    }
                });
            if ui.button(tr("Today")).clicked() {
                *date = chrono::Local::now().date_naive();
                month = date.with_day(1).unwrap();
                ui.close_menu();
            }
            ui.data_mut(|d| d.insert_temp(key, month));
        });
    });
}

fn shift_date(start: NaiveDate, delta: [u32; 3], subtract: bool) -> Option<NaiveDate> {
    let months = Months::new(delta[0] * 12 + delta[1]);
    let days = Days::new(u64::from(delta[2]));
    if subtract {
        start.checked_sub_months(months)?.checked_sub_days(days)
    } else {
        start.checked_add_months(months)?.checked_add_days(days)
    }
}

fn describe_difference(from: NaiveDate, to: NaiveDate) -> String {
    if from == to {
        return tr("Same dates").into();
    }
    let (start, end) = (from.min(to), from.max(to));
    let mut months = ((end.year() - start.year()) * 12 + end.month() as i32 - start.month() as i32)
        .max(0) as u32;
    let mut anchor = start
        .checked_add_months(Months::new(months))
        .unwrap_or(start);
    if anchor > end && months > 0 {
        months -= 1;
        anchor = start
            .checked_add_months(Months::new(months))
            .unwrap_or(start);
    }
    let remainder = (end - anchor).num_days() as u32;
    let display = [
        (months / 12, "year"),
        (months % 12, "month"),
        (remainder / 7, "week"),
        (remainder % 7, "day"),
    ]
    .into_iter()
    .filter(|&(count, _)| count > 0)
    .map(|(count, unit)| duration(count, unit))
    .collect::<Vec<_>>()
    .join(", ");
    let days = (end - start).num_days();
    format!("{display}\n{}", duration(days as u32, "day"))
}

pub(super) fn format_value(value: f64) -> String {
    if value.is_finite() {
        super::calculator::format_number(value).replace(',', ".")
    } else {
        "Overflow".into()
    }
}

pub(super) fn grid_cell(bounds: Rect, index: usize, columns: usize, rows: usize, gap: f32) -> Rect {
    let width = (bounds.width() - (columns - 1) as f32 * gap) / columns as f32;
    let height = (bounds.height() - (rows - 1) as f32 * gap) / rows as f32;
    rect(
        bounds.left() + (index % columns) as f32 * (width + gap),
        bounds.top() + (index / columns) as f32 * (height + gap),
        width,
        height,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires access to the public Frankfurter API"]
    fn loads_live_currency_options() {
        let rows = match fetch_rates() {
            Ok(rows) => rows,
            Err(error) => panic!("Currency request failed: {error}"),
        };
        assert_eq!(rows[0].quote, "USD");
        assert!(rows
            .iter()
            .any(|row| row.quote == "EUR" && !row.date.is_empty()));
    }

    #[test]
    fn uses_upstream_factors_and_affine_temperature_conversion() {
        let foot = Converter::Length
            .units()
            .iter()
            .find(|u| u.name == "Feet")
            .unwrap();
        let meter = Converter::Length
            .units()
            .iter()
            .find(|u| u.name == "Meters")
            .unwrap();
        assert_eq!(foot.convert(1.0, *meter), 0.3048);
        let c = Converter::Temperature.units()[0];
        let f = Converter::Temperature.units()[1];
        assert!((c.convert(100.0, f) - 212.0).abs() < 1e-10);
        assert!((f.convert(-40.0, c) + 40.0).abs() < 1e-10);
    }

    #[test]
    fn date_arithmetic_clamps_month_end_and_handles_leap_year() {
        let jan = NaiveDate::from_ymd_opt(2024, 1, 31).unwrap();
        let feb = NaiveDate::from_ymd_opt(2024, 2, 29).unwrap();
        assert_eq!(shift_date(jan, [0, 1, 0], false), Some(feb));
        assert_eq!(describe_difference(jan, feb), "1 month\n29 days");
    }

    #[test]
    fn converts_cross_rates_through_dollar_base() {
        let data = CurrencyData {
            rows: vec![
                Rate {
                    quote: "EUR".into(),
                    date: "2026-12-10".into(),
                    rate: 0.8,
                },
                Rate {
                    quote: "GBP".into(),
                    date: "2026-12-11".into(),
                    rate: 0.7,
                },
            ],
            ..Default::default()
        };
        assert!((data.convert(100.0, 0, 1).unwrap() - 87.5).abs() < 1e-10);
        assert_eq!(data.rate_date(0, 1), Some("2026-12-10"));
    }
}
