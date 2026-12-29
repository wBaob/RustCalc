//! The unit and currency converter pages.

use super::Converter;
use super::currency::CurrencyData;
use super::currency_names;
use crate::locale::{russian, tr};
use crate::{Palette, Tone, caption, control, font, grid_cell, label, rect, semibold};
use bigdecimal::BigDecimal as D;
use eframe::egui::{self, Align2, Key, Rect, Ui, Vec2};
use rustcalc::format;
use rustcalc::units::Category;
use std::collections::BTreeMap;

pub(super) struct Conversion {
    kind: Converter,
    input: String,
    source: usize,
    target: usize,
    reverse: bool,
    replace: bool,
    /// The units last chosen in each converter, by their saved names.
    chosen: BTreeMap<String, (String, String)>,
    pub(super) currency: CurrencyData,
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
            chosen: BTreeMap::new(),
            currency: CurrencyData::default(),
        }
    }
}

impl Conversion {
    pub(super) fn save(&self, saved: &mut crate::state::Saved) {
        saved.converter_units.clone_from(&self.chosen);
        if let Some(choice) = self.choice() {
            saved
                .converter_units
                .insert(self.kind.title().into(), choice);
        }
    }

    pub(super) fn restore(&mut self, saved: &crate::state::Saved) {
        self.chosen.clone_from(&saved.converter_units);
        self.recall();
    }

    /// The names that unit `index` of the open converter is saved under.
    fn unit_name(&self, index: usize) -> Option<&str> {
        if self.kind == Converter::Currency {
            self.currency.rows.get(index).map(|r| r.quote.as_str())
        } else {
            self.kind.units().get(index).map(|u| u.name)
        }
    }

    /// The chosen units, once there is a list to choose from.
    fn choice(&self) -> Option<(String, String)> {
        Some((
            self.unit_name(self.source)?.to_owned(),
            self.unit_name(self.target)?.to_owned(),
        ))
    }

    /// Chooses the units with these names, keeping any that no longer exist.
    fn pick(&mut self, (source, target): &(String, String)) {
        let count = if self.kind == Converter::Currency {
            self.currency.rows.len()
        } else {
            self.kind.units().len()
        };
        let find = |name: &str| (0..count).find(|&i| self.unit_name(i) == Some(name));
        let (source, target) = (find(source), find(target));
        self.source = source.unwrap_or(self.source.min(count.saturating_sub(1)));
        self.target = target.unwrap_or(self.target.min(count.saturating_sub(1)));
    }

    /// Returns to the units last chosen in the open converter.
    fn recall(&mut self) {
        if let Some(choice) = self.chosen.get(self.kind.title()).cloned()
            && (self.kind != Converter::Currency || !self.currency.rows.is_empty())
        {
            self.pick(&choice);
        }
    }

    pub(super) fn show(&mut self, kind: Converter, ui: &mut Ui, palette: Palette, typing: bool) {
        if self.kind != kind {
            if let Some(choice) = self.choice() {
                self.chosen.insert(self.kind.title().into(), choice);
            }
            self.kind = kind;
            self.reverse = false;
            self.replace = false;
            self.input = "0".into();
            (self.source, self.target) = kind.default_units();
            self.recall();
        }
        if kind == Converter::Currency && !self.currency.started {
            self.currency.refresh(ui.ctx());
        }
        if kind == Converter::Currency {
            // New rates may list the currencies in another order, and saved
            // ones wait for the first list.
            let prior = self
                .choice()
                .or_else(|| self.chosen.get(kind.title()).cloned());
            self.currency.poll();
            if let Some(prior) = prior
                && !self.currency.rows.is_empty()
            {
                self.pick(&prior);
            }
        }
        let bounds = ui.max_rect();
        // Typing in the currency search box isn't an amount.
        if typing && !ui.ctx().text_edit_focused() {
            self.keyboard(ui);
        }

        let left = bounds.left() + 12.;
        let top = bounds.top();
        let money = kind == Converter::Currency;
        // Each choice's name and what else the search box finds it by.
        let names: Vec<(&str, &str)> = if money {
            self.currency
                .rows
                .iter()
                .map(|r| {
                    let name = if r.label.is_empty() {
                        currency_names::name(&r.quote, russian()).unwrap_or(&r.quote)
                    } else {
                        tr(&r.label)
                    };
                    (name, r.quote.as_str())
                })
                .collect()
        } else {
            kind.units().iter().map(|u| (tr(u.name), "")).collect()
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
                money,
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
                    format::currency(v, &self.currency.rows[b].quote)
                } else {
                    format::converted(v, &self.input)
                }
            })
            .unwrap_or_else(|| "—".into());
        for i in 0..2 {
            let active = (i == 1) == self.reverse;
            let value = crate::group_number(if active { &self.input } else { &shown });
            let y = top + 88. * i as f32;
            let offset = if money { 27. } else { 0. };
            if money {
                let row = self
                    .currency
                    .rows
                    .get(if i == 0 { self.source } else { self.target });
                let code = row.map_or("", |r| r.quote.as_str());
                let symbol = row
                    .map(|r| r.symbol.as_str())
                    .filter(|symbol| !symbol.is_empty())
                    .or_else(|| currency_names::symbol(code))
                    .unwrap_or(code);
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
                    .interact(r, ui.scope_id().with(("amount", i)), egui::Sense::click())
                    .clicked()
                && let Some(v) = &result
            {
                self.input = v.normalized().to_plain_string();
                self.reverse = !self.reverse;
                self.replace = true;
            }
        }
        let signed = kind.category().is_some_and(Category::signed);
        let other = match kind.category() {
            Some(category) => category.suggestions(a, b, &amount),
            None => Vec::new(),
        };
        if !other.is_empty() {
            label(
                ui,
                rect(left, top + 171., 270., 18.),
                "About equal to",
                font(12.),
                palette.secondary,
                Align2::LEFT_CENTER,
            );
            let mut x = left;
            for (n, unit) in other.iter().take(3) {
                let number = crate::group_number(n);
                let (english, russian) = unit.abbreviations();
                let unit = if crate::russian() { russian } else { english };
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
            self.show_rates(ui, a, b, left, top, palette);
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
                crate::glyph("\u{f898}", name, 16.)
            } else if text == "⌫" {
                crate::glyph("\u{e94f}", name, 16.0)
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

    /// The exchange rate, its date and the Update rates link.
    fn show_rates(
        &mut self,
        ui: &mut Ui,
        a: usize,
        b: usize,
        left: f32,
        top: f32,
        palette: Palette,
    ) {
        let message = if self.currency.loading.is_some() {
            "Updating rates…".to_owned()
        } else if self.currency.error {
            "Couldn't update rates".to_owned()
        } else if self.currency.offline {
            let date = self.currency.rate_date(self.source, self.target);
            format!(
                "{} {}",
                tr("Offline. Rates as of"),
                date.unwrap_or_default()
            )
        } else {
            self.currency
                .rate_date(self.source, self.target)
                .map(|date| {
                    if self.currency.rows[a].label.is_empty() {
                        format!("{} {date}", tr("Rates as of"))
                    } else {
                        format!("{} {date}", tr("Updated"))
                    }
                })
                .unwrap_or_default()
        };
        if let Some(rate) = self.currency.convert(&D::from(1), a, b) {
            let rate = format!(
                "1 {} = {} {}",
                self.currency.rows[a].quote,
                crate::decimal(&format::fixed(
                    &rate,
                    4 + (-format::magnitude(&rate)).max(0) as usize
                )),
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
            .interact(update, ui.scope_id().with("refresh"), egui::Sense::click())
            .clicked()
        {
            self.currency.refresh(ui.ctx());
        }
    }

    /// Typed digits, paste and copy.
    fn keyboard(&mut self, ui: &Ui) {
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
                egui::Event::Paste(text) => {
                    if let Some(value) = format::pasted_number(&text, russian())
                        && value.digits() < 512
                        && format::magnitude(&value).abs() < 512
                    {
                        self.input = value.to_plain_string();
                        self.replace = false;
                    }
                }
                egui::Event::Copy => ui.ctx().copy_text(crate::decimal(&self.input)),
                _ => {}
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

/// The list of units or currencies. With `search`, a box at the top narrows
/// the list by name or code.
fn combo(
    ui: &mut Ui,
    bounds: Rect,
    id: &str,
    index: &mut usize,
    names: &[(&str, &str)],
    search: bool,
) {
    ui.scope_builder(egui::UiBuilder::new().max_rect(bounds), |ui| {
        ui.visuals_mut().widgets.inactive.weak_bg_fill = egui::Color32::TRANSPARENT;
        let selected = names.get(*index).map_or(tr("Currency"), |&(name, _)| name);
        let wanted = ui.scope_id().with((id, "search"));
        let open = ui.scope_id().with((id, "open"));
        let mut combo = egui::ComboBox::from_id_salt(id)
            .selected_text(selected)
            .width(1.);
        if search {
            // A click in the search box keeps the list open.
            combo = combo
                .height(260.)
                .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
        }
        let shown = combo.show_ui(ui, |ui| {
            let mut text = ui
                .data(|d| d.get_temp::<String>(wanted))
                .unwrap_or_default();
            if search {
                let field = ui.add(
                    egui::TextEdit::singleline(&mut text)
                        .hint_text(tr("Search"))
                        .desired_width(230.),
                );
                if !ui.data(|d| d.get_temp::<bool>(open)).unwrap_or(false) {
                    field.request_focus();
                }
                ui.data_mut(|d| d.insert_temp(wanted, text.clone()));
            }
            let text = text.trim().to_lowercase();
            for (i, (name, code)) in names.iter().enumerate() {
                if !text.is_empty()
                    && !name.to_lowercase().contains(&text)
                    && !code.to_lowercase().contains(&text)
                {
                    continue;
                }
                if ui.selectable_value(index, i, *name).clicked() && search {
                    ui.close();
                }
            }
        });
        let is_open = shown.inner.is_some();
        ui.data_mut(|d| {
            d.insert_temp(open, is_open);
            // Each opening starts with the whole list.
            if !is_open {
                d.remove::<String>(wanted);
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remembers_the_units_of_each_converter() {
        let mut saved = crate::state::Saved::default();
        saved
            .converter_units
            .insert("Length".into(), ("Miles".into(), "Kilometers".into()));
        saved
            .converter_units
            .insert("Currency".into(), ("EUR".into(), "KZT".into()));
        saved
            .converter_units
            .insert("Area".into(), ("Gone".into(), "Acres".into()));
        let mut conversion = Conversion::default();
        conversion.restore(&saved);
        let chosen = |c: &Conversion| c.choice().unwrap();
        assert_eq!(chosen(&conversion), ("Miles".into(), "Kilometers".into()));

        // Currencies wait for their list, and saving keeps them until then.
        conversion.kind = Converter::Currency;
        conversion.recall();
        let mut stored = crate::state::Saved::default();
        conversion.save(&mut stored);
        assert_eq!(stored.converter_units, saved.converter_units);

        conversion.kind = Converter::Area;
        (conversion.source, conversion.target) = Converter::Area.default_units();
        let unchanged = chosen(&conversion).0;
        conversion.recall();
        assert_eq!(chosen(&conversion), (unchanged, "Acres".into()));
        conversion.save(&mut stored);
        assert_eq!(stored.converter_units["Area"], chosen(&conversion));
        assert_eq!(
            stored.converter_units["Length"],
            saved.converter_units["Length"]
        );
    }
}
