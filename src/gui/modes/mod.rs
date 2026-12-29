//! The pages other than Standard and Settings.

mod converter;
mod currency;
mod currency_names;
mod dates;
mod graph;
mod programmer;
mod scientific;

use crate::{Page, Palette};
use converter::Conversion;
use dates::Dates;
use eframe::egui::Ui;
use graph::Graph;
use programmer::Programmer;
use rustcalc::CalcError;
use rustcalc::precise::EvalError;
use rustcalc::units::{Category, Unit};
use scientific::Scientific;

#[derive(Default)]
pub struct Modes {
    scientific: Scientific,
    programmer: Programmer,
    graph: Graph,
    dates: Dates,
    converter: Conversion,
}

impl Modes {
    pub(crate) fn save(&self, saved: &mut crate::state::Saved) {
        self.scientific.save(saved);
        self.programmer.save(saved);
        self.graph.save(saved);
        self.converter.save(saved);
        saved.equations = self
            .graph
            .equations()
            .iter()
            .filter(|text| !text.is_empty())
            .cloned()
            .collect();
    }

    pub(crate) fn restore(&mut self, saved: &crate::state::Saved) {
        self.scientific.restore(saved);
        self.programmer.restore(saved);
        self.graph.restore(saved);
        self.graph.set_equations(&saved.equations);
        self.converter.restore(saved);
    }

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
    /// Scientific's history or memory, for the panel beside it.
    pub fn scientific_list(&mut self, ui: &mut Ui, memory: bool) {
        self.scientific.list(ui, memory);
    }
    pub fn clear_scientific(&mut self, memory: bool) {
        self.scientific.clear(memory);
    }
    /// The panel that Scientific asked to see, `true` for memory.
    pub fn take_scientific_panel(&mut self) -> Option<bool> {
        self.scientific.take_panel()
    }
    /// Draws `page`. With `typing`, the page also reads the keyboard.
    pub fn show(&mut self, page: Page, ui: &mut Ui, palette: Palette, typing: bool) {
        match page {
            Page::Scientific => self.scientific.show(ui, palette, typing),
            Page::Programmer => self.programmer.show(ui, palette, typing),
            Page::Graphing => self.graph.show(ui, palette, typing),
            Page::Date => self.dates.show(ui, palette),
            Page::Convert(kind) => self.converter.show(kind, ui, palette, typing),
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

    /// The unit category, or `None` for currencies.
    pub fn category(self) -> Option<Category> {
        Some(match self {
            Self::Volume => Category::Volume,
            Self::Length => Category::Length,
            Self::Weight => Category::Weight,
            Self::Temperature => Category::Temperature,
            Self::Energy => Category::Energy,
            Self::Area => Category::Area,
            Self::Speed => Category::Speed,
            Self::Time => Category::Time,
            Self::Power => Category::Power,
            Self::Data => Category::Data,
            Self::Pressure => Category::Pressure,
            Self::Angle => Category::Angle,
            Self::Currency => return None,
        })
    }

    fn units(self) -> &'static [Unit] {
        self.category().map_or(&[], Category::units)
    }

    fn default_units(self) -> (usize, usize) {
        self.category().map_or((0, 1), Category::default_units)
    }
}

/// The message that Scientific and Graphing show for an expression without
/// a value, in English for translation.
fn error_message(error: EvalError) -> &'static str {
    CalcError::from(error).english()
}

/// The angle unit saved as `name`, if it is one.
fn saved_angle(name: &str) -> Option<rustcalc::Angle> {
    use rustcalc::Angle::{Degrees, Gradians, Radians};
    [Degrees, Radians, Gradians]
        .into_iter()
        .find(|angle| angle.title() == name)
}

/// A graph axis number, written as Standard writes numbers.
fn format_value(value: f64) -> String {
    if value.is_finite() {
        rustcalc::format::standard(&value.to_string().parse().unwrap_or_default())
    } else {
        "Overflow".into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires access to the public Frankfurter API"]
    fn loads_live_currency_options() {
        let rows = match currency::fetch_rates() {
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
    #[ignore = "requires the installed Calculator currency tables"]
    fn installed_currency_pairs() {
        let rows = currency::windows_rates().expect("missing Windows rates");
        let n = rows.len();
        for a in 0..n {
            for b in 0..n {
                for amount in ["0", "0.01", "1", "7", "10000"] {
                    let amount: bigdecimal::BigDecimal = amount.parse().unwrap();
                    let v = rustcalc::currency::convert(&rows, &amount, a, b).unwrap();
                    let back = rustcalc::currency::convert(&rows, &v, b, a).unwrap();
                    assert!(
                        (amount - back).abs() < "1e-60".parse::<bigdecimal::BigDecimal>().unwrap()
                    );
                }
            }
        }
    }

    #[test]
    fn russian_unit_names_start_with_a_capital() {
        crate::Language::Russian.activate();
        for unit in Converter::ALL.iter().flat_map(|kind| kind.units()) {
            let name = crate::locale::tr(unit.name);
            assert!(
                name.starts_with(char::is_uppercase),
                "{}: {name}",
                unit.name
            );
        }
        crate::Language::System.activate();
    }

    #[test]
    fn every_converter_page_has_its_units() {
        for &kind in Converter::ALL {
            let (a, b) = kind.default_units();
            if kind == Converter::Currency {
                assert!(kind.units().is_empty());
            } else {
                assert!(a != b && b < kind.units().len(), "{}", kind.title());
            }
        }
    }
}
