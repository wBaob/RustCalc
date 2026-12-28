//! The date calculation page.

use crate::locale::{self, tr};
use crate::{Palette, font};
use eframe::egui::{self, RichText, Ui, Vec2};
use jiff::{Span, ZonedDateTime, civil::Date};
use rustcalc::dates;

pub(super) struct Dates {
    from: Date,
    to: Date,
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
        let today = ZonedDateTime::now().date();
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
    pub(super) fn show(&mut self, ui: &mut Ui, palette: Palette) {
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
                                                            ui.close();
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
                            dates::shift(self.from, self.delta, self.subtract)
                                .map(locale::long_date)
                                .unwrap_or_else(|| tr("Date out of range").into())
                        }
                    };
                ui.label(RichText::new(output).font(font(14.0)).color(palette.ink));
            },
        );
    }
}

fn calendar(ui: &mut Ui, date: &mut Date, id: &str) {
    ui.push_id(id, |ui| {
        let key = ui.scope_id().with("calendar-month");
        let mut month = ui
            .data(|d| d.get_temp::<Date>(key))
            .unwrap_or_else(|| date.first_of_month());
        ui.menu_button(format!("{}  \u{e787}", locale::short_date(*date)), |ui| {
            ui.horizontal(|ui| {
                if ui.small_button("<").clicked() {
                    month = month
                        .checked_sub(Span::new().months(1))
                        .ok()
                        .filter(|d| dates::YEARS.contains(&d.year()))
                        .unwrap_or(month);
                }
                ui.label(locale::month_name(month.month() as u32 - 1));
                let mut year = month.year();
                if ui
                    .add(egui::DragValue::new(&mut year).range(dates::YEARS))
                    .changed()
                {
                    month = month.with().year(year).build().unwrap_or(month);
                }
                if ui.small_button(">").clicked() {
                    month = month
                        .checked_add(Span::new().months(1))
                        .ok()
                        .filter(|d| dates::YEARS.contains(&d.year()))
                        .unwrap_or(month);
                }
            });
            let (weekdays, offset) = locale::weekdays(month.weekday());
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
                            .and_then(|index| month.with().day(index as i8 + 1).build().ok())
                        {
                            if ui
                                .selectable_label(day == *date, day.day().to_string())
                                .clicked()
                            {
                                *date = day;
                                ui.close();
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
                *date = ZonedDateTime::now().date();
                month = date.first_of_month();
                ui.close();
            }
            ui.data_mut(|d| d.insert_temp(key, month));
        });
    });
}

/// The difference as Windows Calculator writes it: the calendar parts, then
/// the total in days when it is a week or more.
fn describe_difference(from: Date, to: Date) -> String {
    let Some(part) = dates::difference(from, to) else {
        return tr("Same dates").into();
    };
    let display = [
        (part.years, "year"),
        (part.months, "month"),
        (part.weeks, "week"),
        (part.days, "day"),
    ]
    .into_iter()
    .filter(|&(count, _)| count > 0)
    .map(|(count, unit)| locale::duration(count, unit))
    .collect::<Vec<_>>()
    .join(", ");
    if part.total_days < 7 {
        display
    } else {
        format!("{display}\n{}", locale::duration(part.total_days, "day"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn describes_differences_in_calendar_units_and_days() {
        crate::Language::English.activate();
        let date = |y, m, d| Date::new(y, m, d).unwrap();
        assert_eq!(
            describe_difference(date(2024, 1, 31), date(2024, 2, 29)),
            "1 month\n29 days"
        );
        assert_eq!(
            describe_difference(date(2024, 1, 1), date(2025, 1, 1)),
            "1 year\n366 days"
        );
        assert_eq!(
            describe_difference(date(2024, 1, 1), date(2024, 1, 4)),
            "3 days"
        );
        assert_eq!(
            describe_difference(date(2008, 2, 29), date(2008, 3, 31)),
            "1 month, 2 days\n31 days"
        );
        assert_eq!(
            describe_difference(date(2024, 2, 29), date(2024, 3, 1)),
            "1 day"
        );
        assert_eq!(
            describe_difference(date(2024, 2, 29), date(2024, 2, 29)),
            "Same dates"
        );
        crate::Language::Russian.activate();
        assert_eq!(
            describe_difference(date(2024, 1, 1), date(2025, 1, 1)),
            "1 год\n366 дней"
        );
        crate::Language::System.activate();
    }
}
