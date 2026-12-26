use crate::locale::tr;
use bigdecimal::{BigDecimal as D, Zero};
#[path = "advanced.rs"]
mod advanced;
#[path = "units.rs"]
mod units;

use super::{Page, Palette, Tone, caption, control, font, label, rect, semibold};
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
    pub fn release_graph_samples(&mut self) {
        self.graph.release_samples();
    }
    #[cfg(test)]
    pub fn prepare_audit(&mut self) {
        self.converter.currency.started = true;
    }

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
    factor: &'static str,
    offset: &'static str,
}

impl Unit {
    const fn new(name: &'static str, factor: &'static str, offset: &'static str) -> Self {
        Self {
            name,
            factor,
            offset,
        }
    }

    fn convert(self, quantity: &D, to: Self) -> D {
        if self.name == to.name {
            return quantity.clone();
        }
        let from = if self.name == "Fahrenheit" {
            (quantity - 32) * 5 / 9
        } else {
            quantity * dec(self.factor) + dec(self.offset)
        };
        if to.name == "Fahrenheit" {
            from * 9 / 5 + 32
        } else {
            (from - dec(to.offset)) / dec(to.factor)
        }
    }
}

/// Reads a unit ratio, written as a decimal or as a quotient a/b.
fn dec(n: &str) -> D {
    let parse = |text: &str| text.parse::<D>().expect("decimal constant");
    match n.split_once('/') {
        Some((numerator, denominator)) => parse(numerator) / parse(denominator),
        None => parse(n),
    }
}
fn magnitude(n: &D) -> i64 {
    n.digits() as i64 - n.fractional_digit_count() - 1
}
fn rate_decimal<'de, T: serde::Deserializer<'de>>(des: T) -> Result<D, T::Error> {
    let n = serde_json::Number::deserialize(des)?;
    let d = n
        .to_string()
        .parse::<D>()
        .map_err(serde::de::Error::custom)?;
    if d.fractional_digit_count().unsigned_abs() > 512 || d.digits() > 512 {
        return Err(serde::de::Error::custom("rate out of range"));
    }
    Ok(d)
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
        if kind == Converter::Currency {
            let prior = [self.source, self.target]
                .map(|i| self.currency.rows.get(i).map(|r| r.quote.clone()));
            self.currency.poll();
            for (index, code) in [&mut self.source, &mut self.target].into_iter().zip(prior) {
                if let Some(code) = code {
                    *index = self
                        .currency
                        .rows
                        .iter()
                        .position(|r| r.quote == code)
                        .unwrap_or(0);
                }
            }
        }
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
                    if text.trim().replace(',', ".").parse::<D>().is_ok_and(|v| {
                        v.fractional_digit_count().unsigned_abs() < 512 && v.digits() < 512
                    }) =>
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
                .map(|r| {
                    if r.label.is_empty() {
                        r.quote.as_str()
                    } else {
                        r.label.as_str()
                    }
                })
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
        let amount: D = self.input.parse().unwrap_or_default();
        let result = if money {
            self.currency.convert(&amount, a, b)
        } else {
            Some(kind.units()[a].convert(&amount, kind.units()[b]))
        };
        let shown = result
            .as_ref()
            .map(|v| {
                if money {
                    currency_amount(v, &self.currency.rows[b].quote)
                } else {
                    converted_value(v, &self.input)
                }
            })
            .unwrap_or_else(|| "—".into());
        for i in 0..2 {
            let active = (i == 1) == self.reverse;
            let value =
                crate::group_number(&if active { &self.input } else { &shown }.replace('-', "−"));
            let y = top + 88. * i as f32;
            let offset = if money { 27. } else { 0. };
            if money {
                let row = self
                    .currency
                    .rows
                    .get(if i == 0 { self.source } else { self.target });
                let code = row.map_or("", |r| r.quote.as_str());
                let symbol = match code {
                    _ if row.is_some_and(|r| !r.symbol.is_empty()) => row.unwrap().symbol.as_str(),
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
                && let Some(v) = &result
            {
                self.input = v.normalized().to_plain_string();
                self.reverse = !self.reverse;
                self.replace = true;
            }
        }
        let signed = matches!(
            kind,
            Converter::Temperature | Converter::Angle | Converter::Power
        );
        let other = if money {
            Vec::new()
        } else {
            suggestions(kind, a, b, amount, signed)
        };
        if !other.is_empty() {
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
            let mut x = left;
            for (n, unit) in other.iter().take(3) {
                let number = crate::group_number(&n.replace('-', "−"));
                let num = ui
                    .painter()
                    .layout_no_wrap(number, semibold(14.), palette.ink);
                let suffix =
                    ui.painter()
                        .layout_no_wrap(format!(" {unit}"), font(14.), palette.secondary);
                let w = num.size().x + suffix.size().x;
                if x + w > bounds.right() {
                    break;
                }
                let pos = egui::pos2(x, top + 190.);
                ui.painter()
                    .galley(pos + Vec2::new(num.size().x, 0.), suffix, palette.secondary);
                ui.painter().galley(pos, num, palette.ink);
                x += w + 30.;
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
                    .map(|date| {
                        if self.currency.rows[a].label.is_empty() {
                            format!("{} {date}", tr("Rates as of"))
                        } else {
                            format!(
                                "{} {date}",
                                if crate::russian() {
                                    "Обновлено"
                                } else {
                                    "Updated"
                                }
                            )
                        }
                    })
                    .unwrap_or_default()
            };
            if let Some(rate) = self.currency.convert(&D::from(1), a, b) {
                let rate = format!(
                    "1 {} = {} {}",
                    self.currency.rows[a].quote,
                    crate::decimal(&fixed(&rate, 4 + (-magnitude(&rate)).max(0) as usize)),
                    self.currency.rows[b].quote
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
        if matches!(edit, "-" | "±")
            && !matches!(
                self.kind,
                Converter::Temperature | Converter::Power | Converter::Angle
            )
        {
            return;
        }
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
            "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9"
                if self.input.bytes().filter(u8::is_ascii_digit).count() < 15 =>
            {
                if self.input == "0" || self.input == "-0" {
                    self.input.pop();
                }
                self.input.push_str(edit);
            }
            _ => {}
        }
    }
}

fn suggestions(
    kind: Converter,
    source: usize,
    target: usize,
    amount: D,
    signed: bool,
) -> Vec<(String, &'static str)> {
    let list = kind.units();
    let mut choices: Vec<_> = list
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != source && *i != target)
        .map(|(_, u)| {
            (
                list[source].convert(&amount, *u),
                units::abbreviation(u.name),
            )
        })
        .collect();
    choices.sort_by_cached_key(|(v, _)| {
        let a = v.abs();
        let rank = if a.is_zero() {
            D::new(1.into(), -2000)
        } else if a < 1 {
            D::from(1) / &a
        } else {
            a.clone()
        };
        (rank, std::cmp::Reverse(a))
    });
    if amount.is_zero() && kind == Converter::Power {
        choices.reverse();
    }
    choices
        .into_iter()
        .filter_map(|(v, u)| {
            let txt = fixed(
                &v,
                if v.abs() < 100 {
                    2
                } else if v.abs() < 1000 {
                    1
                } else {
                    0
                },
            );
            (signed || txt != "0").then_some((txt, u))
        })
        .collect()
}
fn fixed(n: &D, places: usize) -> String {
    n.with_scale_round(places as i64, bigdecimal::RoundingMode::HalfEven)
        .normalized()
        .to_plain_string()
}
fn currency_amount(n: &D, code: &str) -> String {
    let decimals = match code {
        "JPY" | "KRW" | "VND" | "ISK" | "CLP" | "BIF" | "DJF" | "GNF" | "KMF" | "PYG" | "RWF"
        | "UGX" | "VUV" | "XAF" | "XOF" | "XPF" => 0,
        "BHD" | "IQD" | "JOD" | "KWD" | "LYD" | "OMR" | "TND" => 3,
        _ => 2,
    };
    if !n.is_zero() && n.abs() < 1 {
        fixed(n, decimals.max(4 + (-magnitude(n)) as usize))
    } else {
        fixed(n, decimals)
    }
}
// Windows UnitConverter.cpp selects precision from the entered digits and integer part.
fn converted_value(n: &D, input: &str) -> String {
    if n.is_zero() {
        return "0".into();
    }
    if !(-14..15).contains(&magnitude(n)) {
        return format!("{n:.6e}");
    }
    let input = if input.contains('.') {
        input.trim_end_matches('0')
    } else {
        input
    };
    let count = input
        .bytes()
        .filter(u8::is_ascii_digit)
        .count()
        .clamp(7, 15);
    let whole = 1 + magnitude(n).max(0) as usize;
    fixed(
        n,
        if magnitude(n) < -6 {
            15
        } else {
            count.saturating_sub(whole)
        },
    )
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
    #[serde(default)]
    label: String,
    #[serde(default)]
    symbol: String,
    quote: String,
    date: String,
    #[serde(deserialize_with = "rate_decimal")]
    rate: D,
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
            crate::Language::System.activate();
            let _ = sender.send(windows_rates().map(Ok).unwrap_or_else(fetch_rates));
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

    fn convert(&self, value: &D, source: usize, dest: usize) -> Option<D> {
        let divisor = &self.rows.get(source)?.rate;
        if divisor.is_zero() {
            return None;
        }
        Some(value * &self.rows.get(dest)?.rate / divisor)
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

// Read only the two public currency tables used by the current user's Calculator.
fn windows_rates() -> Option<Vec<Rate>> {
    #[derive(Deserialize)]
    struct Quote {
        #[serde(rename = "An")]
        code: String,
        #[serde(rename = "Rt")]
        #[serde(deserialize_with = "rate_decimal")]
        value: D,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct Currency {
        country_name: String,
        currency_name: String,
        currency_code: String,
        #[serde(default)]
        currency_symbol: String,
    }
    let dir = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
        .join("Packages/Microsoft.WindowsCalculator_8wekyb3d8bbwe/LocalCache");
    let path = dir.join("CURRENCY_CONVERTER_ALL_RATIOS_DATA.txt");
    let modified = std::fs::metadata(&path).ok()?.modified().ok()?;
    let date = chrono::DateTime::<chrono::Local>::from(modified)
        .format(if crate::russian() {
            "%d.%m.%Y %H:%M"
        } else {
            "%-m/%-d/%Y %-I:%M %p"
        })
        .to_string();
    let quotes: Vec<Quote> = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
    let metadata: Vec<Currency> = serde_json::from_slice(
        &std::fs::read(dir.join("CURRENCY_CONVERTER_STATIC_DATA.txt")).ok()?,
    )
    .ok()?;
    let mut rows = Vec::new();
    for c in metadata {
        if let Some(q) = quotes
            .iter()
            .find(|q| q.code == c.currency_code && q.value > 0)
        {
            rows.push(Rate {
                label: format!("{} - {}", c.country_name, c.currency_name),
                symbol: c.currency_symbol,
                quote: c.currency_code,
                date: date.clone(),
                rate: q.value.clone(),
            });
        }
    }
    rows.sort_by_key(|r| {
        (
            match r.quote.as_str() {
                "USD" => 0,
                "KZT" => 1,
                _ => 2,
            },
            r.label.clone(),
        )
    });
    if rows.len() < 2 || rows[0].quote != "USD" {
        return None;
    }
    Some(rows)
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
    rows.retain(|r| r.rate > 0 && !r.quote.eq_ignore_ascii_case("USD"));
    rows.sort_by(|a, b| a.quote.cmp(&b.quote));
    if let Some(pos) = rows.iter().position(|r| r.quote == "KZT") {
        let local = rows.remove(pos);
        rows.insert(0, local);
    }
    rows.insert(
        0,
        Rate {
            label: String::new(),
            symbol: String::new(),
            quote: "USD".into(),
            rate: D::from(1),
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
                ui.add_space(28.0);
                let output =
                    match self.mode {
                        DateMode::Difference => {
                            ui.label(
                                RichText::new(tr("To"))
                                    .font(font(12.))
                                    .color(palette.secondary),
                            );
                            ui.add_space(4.0);
                            calendar(ui, &mut self.to, "to");
                            ui.add_space(29.0);
                            ui.label(
                                RichText::new(tr("Difference"))
                                    .font(font(12.))
                                    .color(palette.secondary),
                            );
                            describe_difference(self.from, self.to)
                        }
                        DateMode::Shift => {
                            ui.add_space(5.);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().icon_width = 20.;
                                ui.allocate_ui_with_layout(
                                    Vec2::new(94., 26.),
                                    egui::Layout::left_to_right(egui::Align::Center)
                                        .with_cross_justify(true),
                                    |ui| {
                                        ui.radio_value(&mut self.subtract, false, tr("Add"));
                                    },
                                );
                                ui.radio_value(&mut self.subtract, true, tr("Subtract"));
                            });
                            ui.add_space(28.);
                            ui.columns(3, |columns| {
                                for (i, (cell, name)) in columns
                                    .iter_mut()
                                    .zip(["Years", "Months", "Days"])
                                    .enumerate()
                                {
                                    cell.label(
                                        RichText::new(tr(name))
                                            .font(font(12.))
                                            .color(palette.secondary),
                                    );
                                    cell.spacing_mut().interact_size.y = 32.;
                                    cell.visuals_mut().widgets.inactive.weak_bg_fill =
                                        palette.layered;
                                    cell.spacing_mut().button_padding.x = 10.;
                                    egui::ComboBox::from_id_salt(("duration", i))
                                        .width(cell.available_width() - 7.)
                                        .selected_text(self.delta[i].to_string())
                                        .show_ui(cell, |ui| {
                                            egui::ScrollArea::vertical()
                                                .max_height(185.)
                                                .show_rows(ui, 26., 1000, |ui, rows| {
                                                    for n in rows {
                                                        if ui
                                                            .selectable_value(
                                                                &mut self.delta[i],
                                                                n as u32,
                                                                n.to_string(),
                                                            )
                                                            .clicked()
                                                        {
                                                            ui.close_menu();
                                                        }
                                                    }
                                                });
                                        });
                                }
                            });
                            ui.add_space(31.);
                            ui.label(
                                RichText::new(tr("Date"))
                                    .font(font(12.))
                                    .color(palette.secondary),
                            );
                            shift_date(self.from, self.delta, self.subtract)
                                .map(|d| {
                                    if crate::russian() {
                                        date_text(d)
                                    } else {
                                        d.format("%A, %B %-d, %Y").to_string()
                                    }
                                })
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
                    month = month
                        .checked_sub_months(Months::new(1))
                        .filter(|d| d.year() >= 1601)
                        .unwrap_or(month);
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
                    .add(egui::DragValue::new(&mut year).range(1601..=9999))
                    .changed()
                {
                    month = month.with_year(year).unwrap_or(month);
                }
                if ui.small_button(">").clicked() {
                    month = month
                        .checked_add_months(Months::new(1))
                        .filter(|d| d.year() <= 9999)
                        .unwrap_or(month);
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
    let years = Months::new(delta[0].checked_mul(12)?);
    let months = Months::new(delta[1]);
    let days = Days::new(u64::from(delta[2]));
    // Match the order used by DateCalculationEngine when clamping month ends.
    if subtract {
        start
            .checked_sub_days(days)?
            .checked_sub_months(months)?
            .checked_sub_months(years)
    } else {
        start
            .checked_add_months(years)?
            .checked_add_months(months)?
            .checked_add_days(days)
    }
    .filter(|d| (1601..=9999).contains(&d.year()))
}

fn describe_difference(from: NaiveDate, to: NaiveDate) -> String {
    if from == to {
        return tr("Same dates").into();
    }
    let (start, end) = (from.min(to), from.max(to));
    let mut years = (end.year() - start.year()) as u32;
    let mut pivot = start.checked_add_months(Months::new(years * 12)).unwrap();
    if pivot > end {
        years -= 1;
        pivot = start.checked_add_months(Months::new(years * 12)).unwrap();
    }
    let mut months =
        ((end.year() - pivot.year()) * 12 + end.month() as i32 - pivot.month() as i32) as u32;
    let mut anchor = pivot.checked_add_months(Months::new(months)).unwrap();
    if anchor > end {
        months -= 1;
        anchor = pivot.checked_add_months(Months::new(months)).unwrap();
    }
    let remainder = (end - anchor).num_days() as u32;
    let display = [
        (years, "year"),
        (months, "month"),
        (remainder / 7, "week"),
        (remainder % 7, "day"),
    ]
    .into_iter()
    .filter(|&(count, _)| count > 0)
    .map(|(count, unit)| duration(count, unit))
    .collect::<Vec<_>>()
    .join(", ");
    let days = (end - start).num_days();
    if days < 7 {
        display
    } else {
        format!("{display}\n{}", duration(days as u32, "day"))
    }
}

pub(super) fn format_value(value: f64) -> String {
    if value.is_finite() {
        super::calculator::format_number(&value.to_string().parse().unwrap_or_default())
            .replace(',', ".")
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
        assert!(
            rows.iter()
                .any(|row| row.quote == "EUR" && !row.date.is_empty())
        );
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
        assert_eq!(foot.convert(&D::from(1), *meter), dec("0.3048"));
        let c = Converter::Temperature.units()[0];
        let f = Converter::Temperature.units()[1];
        assert_eq!(c.convert(&D::from(100), f), 212);
        assert_eq!(f.convert(&D::from(-40), c), -40);
    }

    #[test]
    fn converts_reference_values_exactly() {
        let unit = |kind: Converter, name: &str| {
            *kind
                .units()
                .iter()
                .find(|u| u.name == name)
                .unwrap_or_else(|| panic!("{name}"))
        };
        for (kind, from, amount, to, expected) in [
            (Converter::Length, "Miles", "1", "Kilometers", "1.609344"),
            (Converter::Length, "Nautical miles", "1", "Meters", "1852"),
            (Converter::Length, "Feet", "3", "Yards", "1"),
            (Converter::Weight, "Pounds", "1", "Kilograms", "0.45359237"),
            (Converter::Weight, "Pounds", "16", "Ounces", "256"),
            (
                Converter::Volume,
                "Gallons (US)",
                "1",
                "Liters",
                "3.785411784",
            ),
            (Converter::Volume, "Gallons (UK)", "1", "Liters", "4.54609"),
            (
                Converter::Area,
                "Acres",
                "1",
                "Square meters",
                "4046.8564224",
            ),
            (Converter::Area, "Hectares", "1", "Square meters", "10000"),
            (
                Converter::Energy,
                "Kilowatt-hours",
                "1",
                "Joules",
                "3600000",
            ),
            (
                Converter::Energy,
                "Food calories",
                "1",
                "Thermal calories",
                "1000",
            ),
            (Converter::Time, "Weeks", "1", "Hours", "168"),
            (
                Converter::Data,
                "Gibibytes",
                "1",
                "Megabytes",
                "1073.741824",
            ),
            (Converter::Data, "Bytes", "1", "Bits", "8"),
            (Converter::Temperature, "Celsius", "0", "Kelvin", "273.15"),
            (
                Converter::Temperature,
                "Fahrenheit",
                "212",
                "Kelvin",
                "373.15",
            ),
            (Converter::Temperature, "Fahrenheit", "32", "Celsius", "0"),
            (
                Converter::Speed,
                "Miles per hour",
                "1",
                "Centimeters per second",
                "44.704",
            ),
            (
                Converter::Energy,
                "Electron volts",
                "1",
                "Joules",
                "1.602176634e-19",
            ),
            (
                Converter::Data,
                "Yobibytes",
                "1",
                "Bytes",
                "1208925819614629174706176",
            ),
            (Converter::Data, "Exbibits", "8", "Exbibytes", "1"),
        ] {
            let value = unit(kind, from).convert(&dec(amount), unit(kind, to));
            assert_eq!(value, dec(expected), "{amount} {from} in {to}");
        }
    }

    #[test]
    fn follows_unit_definitions_that_are_not_finite_decimals() {
        let unit = |kind: Converter, name: &str| {
            *kind
                .units()
                .iter()
                .find(|u| u.name == name)
                .unwrap_or_else(|| panic!("{name}"))
        };
        for (kind, from, amount, to, expected) in [
            (
                Converter::Speed,
                "Kilometers per hour",
                "3.6",
                "Meters per second",
                "1",
            ),
            (
                Converter::Speed,
                "Knots",
                "1",
                "Kilometers per hour",
                "1.852",
            ),
            (
                Converter::Speed,
                "Miles per hour",
                "100",
                "Kilometers per hour",
                "160.9344",
            ),
            (Converter::Pressure, "Atmospheres", "1", "Pascals", "101325"),
            (Converter::Pressure, "Bars", "1", "Kilopascals", "100"),
            (
                Converter::Pressure,
                "Millimeters of mercury ",
                "1",
                "Pascals",
                "133.322387415",
            ),
            (
                Converter::Pressure,
                "Pounds per square inch",
                "1",
                "Pascals",
                "6894.757293168361336722673445346890693781",
            ),
            (Converter::Area, "Pyeong", "121", "Square meters", "400"),
            (
                Converter::Volume,
                "Teaspoons (UK)",
                "48",
                "Fluid ounces (UK)",
                "10",
            ),
            (
                Converter::Power,
                "Horsepower (US)",
                "1",
                "Foot-pounds/minute",
                "33000",
            ),
        ] {
            let value = unit(kind, from).convert(&dec(amount), unit(kind, to));
            assert!(
                (&value - dec(expected)).abs() < dec("1e-30"),
                "{amount} {from} in {to}: {value}"
            );
        }
    }

    #[test]
    fn date_arithmetic_clamps_month_end_and_handles_leap_year() {
        let jan = NaiveDate::from_ymd_opt(2024, 1, 31).unwrap();
        let feb = NaiveDate::from_ymd_opt(2024, 2, 29).unwrap();
        assert_eq!(shift_date(jan, [0, 1, 0], false), Some(feb));
        assert_eq!(describe_difference(jan, feb), "1 month\n29 days");
        let date = |y, m, d| NaiveDate::from_ymd_opt(y, m, d).unwrap();
        // Subtraction removes days first, then months, as Windows Calculator does.
        assert_eq!(
            shift_date(date(2024, 3, 31), [0, 1, 1], true),
            Some(date(2024, 2, 29))
        );
        assert_eq!(
            shift_date(date(2023, 2, 28), [1, 0, 0], false),
            Some(date(2024, 2, 28))
        );
        // Results stay within the years the calendar shows.
        assert_eq!(shift_date(date(9999, 12, 31), [0, 0, 1], false), None);
        assert_eq!(shift_date(date(1601, 1, 1), [0, 0, 1], true), None);
        assert_eq!(shift_date(date(2024, 1, 1), [u32::MAX, 0, 0], false), None);
        assert_eq!(
            describe_difference(date(2024, 1, 1), date(2025, 1, 1)),
            "1 year\n366 days"
        );
        assert_eq!(
            describe_difference(date(2024, 1, 1), date(2024, 1, 4)),
            "3 days"
        );
    }

    #[test]
    fn converts_cross_rates_through_dollar_base() {
        let data = CurrencyData {
            rows: vec![
                Rate {
                    label: String::new(),
                    symbol: String::new(),
                    quote: "EUR".into(),
                    date: "2026-12-10".into(),
                    rate: dec("0.8"),
                },
                Rate {
                    label: String::new(),
                    symbol: String::new(),
                    quote: "GBP".into(),
                    date: "2026-12-11".into(),
                    rate: dec("0.7"),
                },
            ],
            ..Default::default()
        };
        assert_eq!(data.convert(&D::from(100), 0, 1).unwrap(), dec("87.5"));
        assert_eq!(data.rate_date(0, 1), Some("2026-12-10"));
    }

    #[test]
    fn all_unit_pairs_round_trip() {
        let mut pairs = 0;
        for kind in &Converter::ALL[1..] {
            let units = kind.units();
            let (i, j) = kind.default_units();
            assert!(i != j && i < units.len() && j < units.len());
            println!(
                "{}: {} units, {} pairs",
                kind.title(),
                units.len(),
                units.len().pow(2)
            );
            for from in units {
                for to in units {
                    pairs += 1;
                    for x in [0., 0.000001, 1., 7., 12345.678, 1e10] {
                        let x = dec(&x.to_string());
                        let converted = from.convert(&x, *to);
                        let back = to.convert(&converted, *from);
                        assert!(
                            (&x - back).abs() < dec("1e-60"),
                            "{} {} {x}",
                            from.name,
                            to.name
                        );
                        assert!(!converted_value(&converted, &x.to_string()).is_empty());
                    }
                }
            }
        }
        println!("unit pairs={pairs}");
    }
    #[test]
    #[ignore = "requires the installed Calculator currency tables"]
    fn installed_currency_pairs() {
        let rows = windows_rates().expect("missing Windows rates");
        let n = rows.len();
        let data = CurrencyData {
            rows,
            ..Default::default()
        };
        let codes = data
            .rows
            .iter()
            .map(|r| &r.quote)
            .collect::<std::collections::HashSet<_>>();
        println!(
            "Windows currency entries={n}, codes={}, ordered pairs={}",
            codes.len(),
            n * n
        );
        for a in 0..n {
            for b in 0..n {
                for amount in [0., 0.01, 1., 7., 10000.] {
                    let amount = dec(&amount.to_string());
                    let v = data.convert(&amount, a, b).unwrap();

                    let back = data.convert(&v, b, a).unwrap();
                    assert!((amount - back).abs() < dec("1e-60"));
                }
            }
        }
    }
    #[test]
    fn reference_dates_and_time() {
        let suggestions = suggestions(Converter::Time, 4, 3, D::from(1), false);
        assert_eq!(
            &suggestions[..3],
            &[
                ("0.04".into(), "d"),
                ("0.01".into(), "wk"),
                ("3600".into(), "s")
            ]
        );
        let d = |y, m, d| NaiveDate::from_ymd_opt(y, m, d).unwrap();
        assert_eq!(
            shift_date(d(2024, 2, 29), [1, 1, 0], false),
            Some(d(2025, 3, 28))
        );
        assert_eq!(
            shift_date(d(2007, 3, 10), [0, 1, 10], true),
            Some(d(2007, 1, 28))
        );
        assert_eq!(
            shift_date(d(2008, 3, 31), [0, 1, 10], false),
            Some(d(2008, 5, 10))
        );
        assert_eq!(shift_date(d(9999, 12, 30), [0, 0, 2], false), None);
        assert_eq!(shift_date(d(1601, 1, 1), [0, 0, 2], true), None);
        assert_eq!(
            shift_date(d(2008, 1, 31), [0, 1, 10], false),
            Some(d(2008, 3, 10))
        );
        assert_eq!(
            shift_date(d(2008, 3, 10), [0, 1, 10], true),
            Some(d(2008, 1, 29))
        );
        assert_eq!(
            describe_difference(d(2008, 2, 29), d(2008, 3, 31)),
            "1 month, 2 days\n31 days"
        );
        assert_eq!(describe_difference(d(2024, 2, 29), d(2024, 3, 1)), "1 day");
        for (i, seconds) in [1e-6, 1e-3, 1., 60., 3600., 86400., 604800., 31557600.]
            .into_iter()
            .enumerate()
        {
            assert_eq!(
                units::TIME[i].convert(&D::from(1), units::TIME[2]),
                dec(&seconds.to_string())
            );
        }
        assert_eq!(
            converted_value(&dec("0.017453292519943295"), "1"),
            "0.017453"
        );
        assert_eq!(converted_value(&(D::from(1) / 3), "1"), "0.333333");
        assert_eq!(
            converted_value(&dec("1.23456789"), "1.23456789"),
            "1.23456789"
        );
    }
}
