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
    pub fn toggle_history(&mut self) {
        self.scientific.toggle_panel(false);
    }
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
            Self::Volume => ("Teaspoons (US)", "Milliliters"),
            Self::Length => ("Inches", "Centimeters"),
            Self::Weight => ("Pounds", "Kilograms"),
            Self::Temperature => ("Fahrenheit", "Celsius"),
            Self::Energy => ("Joules", "Food calories"),
            Self::Area => ("Square feet", "Square meters"),
            Self::Speed => ("Miles per hour", "Kilometers per hour"),
            Self::Time => ("Hours", "Minutes"),
            Self::Power => ("Kilowatts", "Horsepower"),
            Self::Data => ("Gigabytes", "Megabytes"),
            Self::Pressure => ("Atmospheres", "Bars"),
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
    reverse: bool,
    replace: bool,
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
            reverse: false,
            replace: false,
            currency: CurrencyData::default(),
        }
    }
}

impl Conversion {
    fn show(&mut self, kind: Converter, ui: &mut Ui, palette: Palette) {
        if self.kind != kind {
            self.kind = kind;
            self.reverse = false;
            self.replace = false;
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

        let left = bounds.left() + 12.;
        let top = bounds.top();
        let money = kind == Converter::Currency;
        let names: Vec<_> = if money {
            self.currency
                .rows
                .iter()
                .map(|r| r.quote.as_str())
                .collect()
        } else {
            kind.units().iter().map(|u| u.name).collect()
        };
        for i in 0..2 {
            combo(
                ui,
                rect(
                    left - 5.,
                    top + 59. + 88. * i as f32,
                    bounds.width() - 20.,
                    29.,
                ),
                if i == 0 { "from" } else { "to" },
                if i == 0 {
                    &mut self.source
                } else {
                    &mut self.target
                },
                &names,
            );
        }
        let (a, b) = if self.reverse {
            (self.target, self.source)
        } else {
            (self.source, self.target)
        };
        let amount = self.input.parse().unwrap_or(0.);
        let result = if money {
            self.currency.convert(amount, a, b)
        } else {
            Some(kind.units()[a].convert(amount, kind.units()[b]))
        };
        let shown = result.map(compact).unwrap_or_else(|| "—".into());
        for i in 0..2 {
            let active = (i == 1) == self.reverse;
            let value = crate::decimal(if active { &self.input } else { &shown });
            let y = top + 88. * i as f32;
            let offset = if money { 27. } else { 0. };
            if money {
                let code = names
                    .get(if i == 0 { self.source } else { self.target })
                    .copied()
                    .unwrap_or("");
                let symbol = match code {
                    "USD" => "$",
                    "KZT" => "₸",
                    "EUR" => "€",
                    "RUB" => "₽",
                    "GBP" => "£",
                    "JPY" => "¥",
                    _ => code,
                };
                label(
                    ui,
                    rect(left, y + 4., 27., 52.),
                    symbol,
                    font(if symbol.len() > 2 && symbol.is_ascii() {
                        11.
                    } else {
                        20.
                    }),
                    palette.ink,
                    Align2::LEFT_CENTER,
                );
            }
            let r = rect(left + offset, y - 2., bounds.width() - 22. - offset, 52.);
            let size = (r.width() / (value.chars().count().max(1) as f32 * 0.56)).clamp(14., 40.);
            label(
                ui,
                r,
                &value,
                if active {
                    semibold(size)
                } else {
                    egui::FontId::new(size, egui::FontFamily::Name("Light".into()))
                },
                palette.ink,
                Align2::LEFT_CENTER,
            );
            if !active
                && ui
                    .interact(r, ui.id().with(("amount", i)), egui::Sense::click())
                    .clicked()
            {
                if let Some(v) = result {
                    self.input = v.to_string();
                    self.reverse = !self.reverse;
                    self.replace = true;
                }
            }
        }
        let signed = matches!(
            kind,
            Converter::Temperature | Converter::Angle | Converter::Power
        );
        if signed {
            let extra: &[(&str, &str)] = match kind {
                Converter::Temperature => &[("Kelvin", "K")],
                Converter::Power => &[
                    ("BTUs/minute", "BTU/min"),
                    ("Foot-pounds/minute", "ft•lb/min"),
                    ("Watts", "W"),
                ],
                _ => &[("Gradians", "grad")],
            };
            label(
                ui,
                rect(left, top + 171., 270., 18.),
                if crate::russian() {
                    "Примерно равно"
                } else {
                    "About equal to"
                },
                font(12.),
                palette.secondary,
                Align2::LEFT_CENTER,
            );
            for (i, (name, unit)) in extra.iter().enumerate() {
                if let Some(u) = kind.units().iter().find(|u| u.name == *name) {
                    let n = kind.units()[a].convert(amount, *u);
                    let txt = format!(
                        "{} {unit}",
                        crate::decimal(&rounded(n, if n.abs() < 100. { 3 } else { 4 }))
                    );
                    label(
                        ui,
                        rect(left + 98. * i as f32, top + 188., 98., 22.),
                        &txt,
                        font(14.),
                        palette.ink,
                        Align2::LEFT_CENTER,
                    );
                }
            }
        }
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
            if let Some(rate) = self.currency.convert(1., a, b) {
                let rate = format!(
                    "1 {} = {} {}",
                    names[a],
                    crate::decimal(&compact(rate)),
                    names[b]
                );
                label(
                    ui,
                    rect(left, top + 171., 280., 17.),
                    &rate,
                    font(12.),
                    palette.secondary,
                    Align2::LEFT_CENTER,
                );
            }
            label(
                ui,
                rect(left, top + 187., 280., 17.),
                &message,
                font(12.),
                palette.secondary,
                Align2::LEFT_CENTER,
            );
            let update = rect(left, top + 205., 190., 21.);
            label(
                ui,
                update,
                tr("Update rates"),
                font(14.),
                palette.accent,
                Align2::LEFT_CENTER,
            );
            if ui
                .interact(update, ui.id().with("refresh"), egui::Sense::click())
                .clicked()
            {
                self.currency.refresh(ui.ctx());
            }
        }

        let keypad_bounds = Rect::from_min_max(
            egui::pos2(bounds.left(), top + if money { 228. } else { 221. }),
            bounds.max - Vec2::new(0.0, 4.0),
        );
        let buttons = [
            ("", ""),
            ("CE", "Clear entry"),
            ("⌫", "Backspace"),
            ("7", "7"),
            ("8", "8"),
            ("9", "9"),
            ("4", "4"),
            ("5", "5"),
            ("6", "6"),
            ("1", "1"),
            ("2", "2"),
            ("3", "3"),
            ("±", "Change sign"),
            ("0", "0"),
            (".", "Decimal separator"),
        ];
        for (index, (text, name)) in buttons.into_iter().enumerate() {
            if index == 0 || (index == 12 && !signed) {
                continue;
            }
            let face = if text == "±" {
                super::glyph("\u{f898}", name, 16.)
            } else if text == "⌫" {
                super::glyph("\u{e94f}", name, 16.0)
            } else {
                caption(text, name, if index < 3 { 14. } else { 18. })
            };
            let tone = if index < 3 { Tone::Fill } else { Tone::Number };
            if control(
                ui,
                grid_cell(keypad_bounds, index, 3, 5, 2.0),
                face,
                tone,
                palette,
            ) {
                {
                    self.edit(if name == "Backspace" { name } else { text });
                }
            }
        }
    }

    fn edit(&mut self, edit: &str) {
        if self.replace {
            self.input = "0".into();
            self.replace = false;
        }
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

fn rounded(n: f64, digits: i32) -> String {
    if n == 0. {
        return "0".into();
    }
    let places = digits - 1 - n.abs().log10().floor() as i32;
    if !(-12..=14).contains(&places) {
        return format!("{n:.5e}");
    }
    let scale = 10f64.powi(places);
    ((n * scale).round() / scale).to_string()
}
fn compact(n: f64) -> String {
    if (0.000001..1.).contains(&n.abs()) {
        ((n * 1e6).round() / 1e6).to_string()
    } else {
        rounded(n, 6)
    }
}
fn unit_name(n: &str) -> &str {
    match (crate::russian(), n) {
        (false, "USD") => "United States - Dollar",
        (false, "KZT") => "Kazakhstan - Tenge",
        (false, "EUR") => "Euro Area - Euro",
        (false, "RUB") => "Russia - Ruble",
        (true, "USD") => "США - Доллар",
        (true, "KZT") => "Казахстан - Тенге",
        (true, "EUR") => "Еврозона - Евро",
        (true, "RUB") => "Россия - Рубль",
        _ => tr(n),
    }
}
fn combo(ui: &mut Ui, bounds: Rect, id: &str, index: &mut usize, names: &[&str]) {
    ui.scope_builder(egui::UiBuilder::new().max_rect(bounds), |ui| {
        ui.visuals_mut().widgets.inactive.weak_bg_fill = egui::Color32::TRANSPARENT;
        egui::ComboBox::from_id_salt(id)
            .selected_text(unit_name(names.get(*index).copied().unwrap_or("Currency")))
            .width(1.)
            .show_ui(ui, |ui| {
                for (i, name) in names.iter().enumerate() {
                    ui.selectable_value(index, i, unit_name(name));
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
    if let Some(pos) = rows.iter().position(|r| r.quote == "KZT") {
        let local = rows.remove(pos);
        rows.insert(0, local);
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
            egui::UiBuilder::new().max_rect(ui.max_rect().shrink2(Vec2::new(12.0, 0.0))),
            |ui| {
                ui.visuals_mut().widgets.inactive.weak_bg_fill = egui::Color32::TRANSPARENT;
                ui.spacing_mut().interact_size.y = 26.;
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
                ui.add_space(17.0);
                ui.label(
                    RichText::new(tr("From"))
                        .font(font(12.))
                        .color(palette.secondary),
                );
                ui.add_space(4.0);
                calendar(ui, &mut self.from, "from");
                ui.add_space(24.0);
                let output = match self.mode {
                    DateMode::Difference => {
                        ui.label(
                            RichText::new(tr("To"))
                                .font(font(12.))
                                .color(palette.secondary),
                        );
                        ui.add_space(4.0);
                        calendar(ui, &mut self.to, "to");
                        ui.add_space(25.0);
                        ui.label(
                            RichText::new(tr("Difference"))
                                .font(font(12.))
                                .color(palette.secondary),
                        );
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
                        ui.label(
                            RichText::new(tr("Date"))
                                .font(font(12.))
                                .color(palette.secondary),
                        );
                        shift_date(self.from, self.delta, self.subtract)
                            .map(date_text)
                            .unwrap_or_else(|| tr("Date out of range").into())
                    }
                };
                ui.label(RichText::new(output).font(font(14.0)).color(palette.ink));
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
        date.format("%B %-d, %Y").to_string()
    }
}

fn calendar(ui: &mut Ui, date: &mut NaiveDate, id: &str) {
    ui.push_id(id, |ui| {
        let key = ui.id().with("calendar-month");
        let mut month = ui
            .data(|d| d.get_temp::<NaiveDate>(key))
            .unwrap_or_else(|| date.with_day(1).unwrap());
        ui.menu_button(format!("{}  \u{e787}", date_text(*date)), |ui| {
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
