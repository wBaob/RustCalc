use super::format_value;
use crate::locale::tr;
use crate::{Palette, font, rect};
use bigdecimal::{BigDecimal as D, ToPrimitive};
use eframe::egui::{self, Align2, Color32, Pos2, Rect, RichText, Sense, Stroke, Ui, Vec2};
use rustcalc::expr::Expr;
use rustcalc::plot::Program;
use rustcalc::{Angle, precise};
use std::{
    borrow::Cow,
    cell::RefCell,
    sync::{Arc, Mutex},
};

pub(crate) struct Graph {
    equations: Vec<String>,
    center: [f64; 2],
    half_width: f64,
    angle: Angle,
    trace: bool,
    grid: bool,
    editing: bool,
    active: usize,
    second: bool,
    settings: bool,
    /// Copy graph was pressed; the next frame asks for a screenshot.
    copy_pending: bool,
    /// Where the screenshot for Copy graph arrives.
    screenshot: Option<Arc<Mutex<Option<Arc<egui::ColorImage>>>>>,
    key_points: bool,
    parsed: Vec<Parsed>,
    samples: SampleCache,
}
impl Default for Graph {
    fn default() -> Self {
        Self {
            equations: vec![String::new()],
            center: [0.0, 0.0],
            half_width: 10.0,
            angle: Angle::Radians,
            trace: false,
            grid: true,
            editing: false,
            active: 0,
            second: false,
            settings: false,
            copy_pending: false,
            screenshot: None,
            key_points: false,
            parsed: Vec::new(),
            samples: SampleCache::default(),
        }
    }
}
#[derive(PartialEq)]
struct ViewportKey {
    bounds: Rect,
    center: [f64; 2],
    half_width: f64,
    angle: Angle,
    russian: bool,
}

struct CachedSamples {
    equation: String,
    values: Vec<f64>,
}

#[derive(Default)]
struct SampleCache {
    viewport: Option<ViewportKey>,
    // At most four cached curves. Other equations are sampled normally.
    entries: [Option<CachedSamples>; 4],
    // Key points of the equations they were found for, in this viewport.
    points: Option<(Vec<String>, Vec<KeyPoint>)>,
}

impl SampleCache {
    fn prepare(&mut self, viewport: ViewportKey) {
        if self.viewport.as_ref() != Some(&viewport) {
            self.entries = Default::default();
            self.points = None;
            self.viewport = Some(viewport);
        }
    }

    fn values(
        &mut self,
        index: usize,
        equation: &str,
        sample: impl FnOnce() -> Vec<f64>,
    ) -> Cow<'_, [f64]> {
        let Some(entry) = self.entries.get_mut(index) else {
            return Cow::Owned(sample());
        };
        if entry
            .as_ref()
            .is_none_or(|cached| cached.equation != equation)
        {
            *entry = Some(CachedSamples {
                equation: equation.to_owned(),
                values: sample(),
            });
        }
        Cow::Borrowed(&entry.as_ref().unwrap().values)
    }
}

impl Graph {
    pub(crate) fn equations(&self) -> &[String] {
        &self.equations
    }

    pub(crate) fn set_equations(&mut self, equations: &[String]) {
        self.equations = equations
            .iter()
            .filter(|text| !text.is_empty())
            .take(8)
            .map(|text| text.chars().take(512).collect())
            .collect();
        if self.equations.is_empty() {
            self.equations.push(String::new());
        }
        self.active = 0;
    }

    pub(crate) fn save(&self, saved: &mut crate::state::Saved) {
        saved.graph_angle = self.angle.title().into();
        saved.graph_grid = Some(self.grid);
        saved.graph_key_points = self.key_points;
    }

    pub(crate) fn restore(&mut self, saved: &crate::state::Saved) {
        self.angle = super::saved_angle(&saved.graph_angle).unwrap_or(Angle::Radians);
        self.grid = saved.graph_grid.unwrap_or(true);
        self.key_points = saved.graph_key_points;
    }

    /// Moves and zooms the plot from the keyboard: arrows, + and −, and 0 or
    /// Home for the view it opens with.
    fn keyboard(&mut self, ui: &Ui) {
        // Arrows and + move the focus and type in other widgets.
        if ui.memory(|m| m.focused().is_some()) {
            return;
        }
        let step = self.half_width / 10.0;
        for event in ui.input(|i| i.events.clone()) {
            match event {
                egui::Event::Text(text) => match text.as_str() {
                    "+" | "=" => self.zoom(1.0 / 1.5),
                    "-" | "−" => self.zoom(1.5),
                    "0" => self.reset_view(),
                    _ => {}
                },
                egui::Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } if !modifiers.command && !modifiers.alt => match key {
                    egui::Key::ArrowLeft => self.center[0] -= step,
                    egui::Key::ArrowRight => self.center[0] += step,
                    egui::Key::ArrowUp => self.center[1] += step,
                    egui::Key::ArrowDown => self.center[1] -= step,
                    egui::Key::Home => self.reset_view(),
                    _ => {}
                },
                _ => {}
            }
        }
    }

    fn zoom(&mut self, factor: f64) {
        self.half_width = (self.half_width * factor).clamp(0.001, 1e7);
    }

    fn reset_view(&mut self) {
        self.center = [0.0, 0.0];
        self.half_width = 10.0;
    }

    pub(crate) fn release_samples(&mut self) {
        self.samples = SampleCache::default();
    }

    pub(crate) fn show(&mut self, ui: &mut Ui, palette: Palette, typing: bool) {
        if typing && !self.editing {
            self.keyboard(ui);
        }
        let bounds = ui.max_rect();
        let right = bounds.right();
        let top = bounds.top();
        for i in 0..2 {
            let b = rect(right - 76. + 32. * i as f32, top - 44., 32., 30.);
            let on = self.editing == (i == 1);
            if crate::control(
                ui,
                b,
                if i == 0 {
                    crate::glyph("\u{f770}", "Graphing", 16.)
                } else {
                    crate::glyph("\u{f893}", "Enter an expression", 16.)
                },
                if on {
                    crate::Tone::Accent
                } else {
                    crate::Tone::Fill
                },
                palette,
            ) {
                self.editing = i == 1;
            }
        }
        if self.editing {
            self.show_editor(ui, palette);
        } else {
            self.show_plot(ui, palette);
        }
    }

    /// The plot with its zoom, trace, copy and settings buttons.
    fn show_plot(&mut self, ui: &mut Ui, palette: Palette) {
        let bounds = ui.max_rect();
        let right = bounds.right();
        let top = bounds.top();
        let dark = palette.ink == Color32::WHITE;
        let mut paper = Palette::new(dark);
        if dark {
            paper.layered = Color32::from_gray(28);
            paper.border = Color32::from_gray(58);
            paper.muted = Color32::from_gray(200);
        } else {
            paper.layered = Color32::WHITE;
            paper.border = Color32::from_gray(227);
            paper.muted = Color32::BLACK;
        }
        self.plot(ui, bounds, paper);
        if self.copy_pending {
            // Capture this frame without the buttons, which aren't drawn yet.
            self.copy_pending = false;
            let slot = Arc::new(Mutex::new(None));
            let (sink, ctx) = (Arc::clone(&slot), ui.ctx().clone());
            ui.ctx().request_screenshot(move |image| {
                if let Ok(mut sink) = sink.lock() {
                    *sink = Some(image);
                }
                ctx.request_repaint();
            });
            self.screenshot = Some(slot);
            return;
        }
        let shot = self
            .screenshot
            .as_ref()
            .and_then(|slot| slot.lock().ok()?.take());
        if let Some(image) = shot {
            ui.ctx()
                .copy_image(image.region(&bounds, Some(ui.ctx().pixels_per_point())));
            self.screenshot = None;
        }
        for (i, (symbol, name)) in [
            ("+", "Zoom in"),
            ("−", "Zoom out"),
            ("\u{e45e}", "Reset view"),
            ("\u{e3b3}", "Trace"),
            ("\u{e72d}", "Copy graph"),
            ("\u{e3b4}", "Settings"),
        ]
        .into_iter()
        .enumerate()
        {
            let b = if i < 3 {
                rect(
                    right - 48.,
                    bounds.bottom() - 120. + 37. * i as f32,
                    40.,
                    38.,
                )
            } else {
                rect(right - 120. + 37. * (i - 3) as f32, top + 8., 38., 40.)
            };
            if crate::control(
                ui,
                b,
                if i < 2 {
                    crate::caption(symbol, name, 18.)
                } else {
                    crate::glyph(symbol, name, 16.)
                },
                if i == 3 && self.trace {
                    crate::Tone::Accent
                } else {
                    crate::Tone::Fill
                },
                Palette::new(true),
            ) {
                match i {
                    0 => self.zoom(1.0 / 1.5),
                    1 => self.zoom(1.5),
                    2 => self.reset_view(),
                    3 => self.trace = !self.trace,
                    4 => {
                        self.copy_pending = true;
                        ui.ctx().request_repaint();
                    }
                    _ => self.settings = !self.settings,
                }
            }
        }
        if self.settings {
            egui::Window::new(tr("Settings"))
                .collapsible(false)
                .resizable(false)
                // Under its button, clear of the title bar and the page's
                // own buttons.
                .pivot(Align2::RIGHT_TOP)
                .default_pos(Pos2::new(right - 6., top + 52.))
                .open(&mut self.settings)
                .show(ui.ctx(), |ui| {
                    if ui.button(self.angle.title()).clicked() {
                        self.angle = self.angle.next();
                    }
                    ui.checkbox(&mut self.grid, tr("Grid"));
                    ui.checkbox(&mut self.trace, tr("Trace"));
                    ui.checkbox(&mut self.key_points, tr("Key points"));
                });
        }
    }

    /// The expression list, the entry line and its keypad.
    fn show_editor(&mut self, ui: &mut Ui, palette: Palette) {
        let bounds = ui.max_rect();
        let right = bounds.right();
        let top = bounds.top();
        let keypad = Rect::from_min_max(
            egui::pos2(
                bounds.left() + 4.,
                top + 174. + (bounds.height() - 423.).max(0.) * 0.45,
            ),
            bounds.max - Vec2::splat(4.),
        );
        let entry = Rect::from_min_max(
            bounds.min + Vec2::new(5., 0.),
            egui::pos2(right - 5., keypad.top() - 42.),
        );
        let mut next = None;
        ui.painter().hline(
            bounds.x_range(),
            keypad.top() - 41.,
            Stroke::new(1_f32, palette.border),
        );
        ui.scope_builder(
            egui::UiBuilder::new().max_rect(rect(
                bounds.left() + 5.,
                keypad.top() - 34.,
                bounds.width() - 10.,
                32.,
            )),
            |ui| {
                ui.style_mut().override_font_id = Some(font(12.));
                ui.horizontal(|ui| {
                    for (title, ops) in [
                        (
                            format!("\u{f892}  {}  \u{e70d}", tr("Trigonometry")),
                            &[
                                "sin", "cos", "tan", "asin", "acos", "atan", "sinh", "cosh", "tanh",
                            ][..],
                        ),
                        (
                            format!("\u{f894}  {}  \u{e70d}", tr("Inequalities")),
                            &["<", "≤", ">", "≥"][..],
                        ),
                        (
                            format!("\u{f893}  {}", tr("Function")),
                            &["abs", "floor", "ceil", "exp", "ln", "sqrt"][..],
                        ),
                    ] {
                        ui.menu_button(title, |ui| {
                            for &op in ops {
                                if ui.button(op).clicked() {
                                    next = Some(op);
                                    ui.close();
                                }
                            }
                        });
                    }
                });
            },
        );
        let mut keys = [
            "2nd", "π", "e", "C", "⌫", "x²", "1/x", "|x|", "x", "y", "√x", "(", ")", "=", "÷",
            "xʸ", "7", "8", "9", "×", "10ˣ", "4", "5", "6", "−", "log", "1", "2", "3", "+", "ln",
            "±", "0", ".", "Enter",
        ];
        if self.second {
            for (i, k) in [
                (5, "x³"),
                (10, "∛x"),
                (15, "ʸ√x"),
                (20, "2ˣ"),
                (25, "logᵧ"),
                (30, "eˣ"),
            ] {
                keys[i] = k;
            }
        }
        for (i, key) in keys.into_iter().enumerate() {
            use crate::Tone;
            let tone = if i == 34 {
                Tone::Accent
            } else if key == "." || key.parse::<u8>().is_ok() {
                Tone::Number
            } else {
                Tone::Fill
            };
            let face = if i == 34 {
                crate::glyph("\u{e751}", key, 16.)
            } else {
                super::scientific::key_face(key, tone)
            };
            if crate::control(
                ui,
                crate::grid_cell(keypad, i, 5, 7, 2.),
                face,
                tone,
                palette,
            ) {
                next = Some(key);
            }
        }
        match next {
            Some("2nd") => self.second = !self.second,
            Some("Enter") => self.editing = false,
            Some(key) => self.type_key(ui.ctx(), key),
            None => {}
        }

        ui.scope_builder(egui::UiBuilder::new().max_rect(entry), |ui| {
            let mut remove = None;
            egui::ScrollArea::vertical()
                .max_height(entry.height())
                .show(ui, |ui| {
                    for (i, equation) in self.equations.iter_mut().enumerate() {
                        ui.horizontal(|ui| {
                            let badge = ui.add_sized(
                                [42., 44.],
                                egui::Button::new(
                                    RichText::new("\u{f893}").font(crate::icon_font(19.)),
                                )
                                .fill(if equation.is_empty() {
                                    palette.muted
                                } else {
                                    color(i)
                                }),
                            );
                            if badge.clicked() {
                                self.active = i;
                            }
                            let field = ui.add_sized(
                                [entry.width() - 75., 44.],
                                egui::TextEdit::singleline(equation)
                                    .id(equation_id(i))
                                    .align(egui::Align2::LEFT_CENTER)
                                    .hint_text(tr("Enter an expression"))
                                    .desired_width(entry.width() - 62.0)
                                    .char_limit(512),
                            );
                            if field.has_focus() || field.clicked() {
                                self.active = i;
                            }
                            if field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                                self.editing = false;
                            }
                            if !equation.is_empty()
                                && ui
                                    .small_button("×")
                                    .on_hover_text(tr("Remove expression"))
                                    .clicked()
                            {
                                remove = Some(i);
                            }
                        });
                        let problem = parsed(&mut self.parsed, i, equation, self.angle).problem;
                        if let Some(problem) = problem {
                            ui.label(
                                RichText::new(tr(problem))
                                    .color(palette.secondary)
                                    .size(12.0),
                            );
                        }
                    }
                    if self.equations.len() < 8
                        && self.equations.iter().all(|s| !s.is_empty())
                        && ui.button(tr("+ Add expression")).clicked()
                    {
                        self.equations.push(String::new());
                        self.active = self.equations.len() - 1;
                    }
                });
            if let Some(index) = remove {
                self.equations.remove(index);
                self.active = 0;
                if self.equations.is_empty() {
                    self.equations.push(String::new());
                    self.active = self.equations.len() - 1;
                }
            }
        });
    }

    /// Enters a keypad key into the active expression where its cursor is, as
    /// typing would.
    fn type_key(&mut self, ctx: &egui::Context, key: &str) {
        let id = equation_id(self.active);
        let equation = &mut self.equations[self.active];
        let mut state = egui::TextEdit::load_state(ctx, id).unwrap_or_default();
        let length = equation.chars().count();
        let selection = state.cursor.char_range().map_or(length..length, |range| {
            let [start, end] = range.sorted_cursors();
            start.index.0.min(length)..end.index.0.min(length)
        });
        let cursor = match key {
            "C" => {
                equation.clear();
                0
            }
            "⌫" if selection.is_empty() => replace_chars(
                equation,
                selection.start.saturating_sub(1)..selection.end,
                "",
            ),
            "⌫" => replace_chars(equation, selection, ""),
            _ if equation.len() < 512 => replace_chars(equation, selection, &key_text(key)),
            _ => return,
        };
        let cursor = egui::text::CCursor::new(egui::text::CharIndex(cursor));
        state
            .cursor
            .set_char_range(Some(egui::text::CCursorRange::one(cursor)));
        state.store(ctx, id);
    }

    fn plot(&mut self, ui: &Ui, bounds: Rect, palette: Palette) {
        let response = ui.interact(bounds, ui.scope_id().with("plot"), Sense::click_and_drag());
        let pointer = ui.input(|i| i.pointer.hover_pos());
        if response.hovered() {
            // The wheel arrives as a scroll; a pinch or Ctrl+wheel as a zoom.
            let (scroll, pinch) = ui.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta()));
            let factor = (-f64::from(scroll) * 0.006).exp() / f64::from(pinch);
            if factor != 1.0 {
                // Keep the point under the cursor in place while zooming.
                let anchor = pointer.unwrap_or(bounds.center()) - bounds.center();
                let before = self.half_width;
                self.zoom(factor);
                let per_point = (before - self.half_width) * 2.0 / f64::from(bounds.width());
                self.center[0] += per_point * f64::from(anchor.x);
                self.center[1] -= per_point * f64::from(anchor.y);
            }
        }
        // One scale for both axes, so that a circle looks round in any window.
        let scale = f64::from(bounds.width()) / (2.0 * self.half_width);
        let half_height = f64::from(bounds.height()) / (2.0 * scale);
        if response.dragged() {
            let delta = ui.input(|i| i.pointer.delta());
            self.center[0] -= f64::from(delta.x) / scale;
            self.center[1] += f64::from(delta.y) / scale;
        }
        let painter = ui.painter().with_clip_rect(bounds);
        painter.rect_filled(bounds, 3.0, palette.layered);
        let center = self.center;
        let point = |x: f64, y: f64| {
            Pos2::new(
                bounds.center().x + ((x - center[0]) * scale) as f32,
                bounds.center().y - ((y - center[1]) * scale) as f32,
            )
        };
        let step = 10.0_f64.powf((self.half_width / 4.0).log10().floor());
        let step = if self.half_width / step > 15.0 {
            5.0 * step
        } else if self.half_width / step > 7.0 {
            2.0 * step
        } else {
            step
        };
        let xmin = self.center[0] - self.half_width;
        let xmax = self.center[0] + self.half_width;
        let ymin = self.center[1] - half_height;
        let ymax = self.center[1] + half_height;
        let label = |value: f64| crate::localized(&format_value(value));
        for i in 0..40 {
            let x = (xmin / step).ceil() * step + f64::from(i) * step;
            if x > xmax {
                break;
            }
            let p = point(x, 0.0);
            if self.grid {
                painter.line_segment(
                    [
                        Pos2::new(p.x, bounds.top()),
                        Pos2::new(p.x, bounds.bottom()),
                    ],
                    Stroke::new(1.0_f32, palette.border),
                );
            }
            if x.abs() > step * 0.01 {
                painter.text(
                    Pos2::new(
                        p.x + 2.0,
                        p.y.clamp(bounds.top() + 2.0, bounds.bottom() - 13.0) + 2.0,
                    ),
                    Align2::LEFT_TOP,
                    label(x),
                    font(9.0),
                    palette.secondary,
                );
            }
        }
        for i in 0..200 {
            let y = (ymin / step).ceil() * step + f64::from(i) * step;
            if y > ymax {
                break;
            }
            let p = point(0.0, y);
            if self.grid {
                painter.line_segment(
                    [
                        Pos2::new(bounds.left(), p.y),
                        Pos2::new(bounds.right(), p.y),
                    ],
                    Stroke::new(1.0_f32, palette.border),
                );
            }
            // The arrow and the y label take the top edge.
            if y.abs() > step * 0.01 && p.y > bounds.top() + 16.0 {
                painter.text(
                    Pos2::new(
                        p.x.clamp(bounds.left(), bounds.right() - 30.0) + 2.0,
                        p.y + 2.0,
                    ),
                    Align2::LEFT_TOP,
                    label(y),
                    font(9.0),
                    palette.secondary,
                );
            }
        }
        let origin = point(0.0, 0.0);
        painter.line_segment(
            [
                Pos2::new(origin.x, bounds.top()),
                Pos2::new(origin.x, bounds.bottom()),
            ],
            Stroke::new(1.0_f32, palette.muted),
        );
        painter.line_segment(
            [
                Pos2::new(bounds.left(), origin.y),
                Pos2::new(bounds.right(), origin.y),
            ],
            Stroke::new(1.0_f32, palette.muted),
        );
        for (p, t) in [
            (origin + Vec2::new(-11., 9.), "0"),
            (Pos2::new(bounds.right() - 8., origin.y + 12.), "x"),
            (Pos2::new(origin.x - 12., bounds.top() + 8.), "y"),
        ] {
            painter.text(p, Align2::CENTER_CENTER, t, font(12.), palette.ink);
        }
        for d in [-1., 1.] {
            let p = Pos2::new(bounds.right() - 2., origin.y);
            painter.line_segment(
                [p, p + Vec2::new(-6., 6. * d)],
                Stroke::new(1_f32, palette.ink),
            );
            let p = Pos2::new(origin.x, bounds.top() + 2.);
            painter.line_segment(
                [p, p + Vec2::new(6. * d, 6.)],
                Stroke::new(1_f32, palette.ink),
            );
        }
        let samples = bounds.width().clamp(180.0, 900.0) as usize;
        self.samples.prepare(ViewportKey {
            bounds,
            center: self.center,
            half_width: self.half_width,
            angle: self.angle,
            russian: crate::russian(),
        });
        for entry in self.samples.entries.iter_mut().skip(self.equations.len()) {
            *entry = None;
        }
        self.parsed.truncate(self.equations.len());
        let angle = self.angle;
        let sample_x = |count: usize| xmin + (xmax - xmin) * count as f64 / samples as f64;
        for (i, text) in self.equations.iter().enumerate() {
            let shape = &parsed(&mut self.parsed, i, text, angle).shape;
            let (curve, vertical) = match shape {
                Shape::Empty | Shape::Invalid => continue,
                Shape::Region(curve, relation) => {
                    let to_world = |screen: Pos2| {
                        (
                            center[0] + f64::from(screen.x - bounds.center().x) / scale,
                            center[1] - f64::from(screen.y - bounds.center().y) / scale,
                        )
                    };
                    let values = self.samples.values(i, text, || {
                        relation_samples(bounds, |screen| {
                            let (x, y) = to_world(screen);
                            curve.at(angle, Some(x), Some(y)).unwrap_or(f64::NAN)
                        })
                    });
                    draw_relation(&painter, bounds, color(i), *relation, &values);
                    continue;
                }
                Shape::Line(curve, vertical) => (curve, *vertical),
            };
            let stroke = Stroke::new(2.0_f32, color(i));
            if vertical {
                if let Some(x) = curve.at(angle, None, None) {
                    let px = point(x, 0.0).x;
                    if px.is_finite() {
                        painter.line_segment(
                            [Pos2::new(px, bounds.top()), Pos2::new(px, bounds.bottom())],
                            stroke,
                        );
                    }
                }
                continue;
            }
            let eval = |x| curve.y(angle, x);
            let values = self.samples.values(i, text, || {
                (0..=samples).map(|count| eval(sample_x(count))).collect()
            });
            let points = values.iter().enumerate().map(|(count, &y)| {
                (y.is_finite() && (y - self.center[1]).abs() < half_height * 5.0)
                    .then(|| point(sample_x(count), y))
            });
            for run in unbroken_runs(points, bounds.height() * 0.7) {
                painter.line(run, stroke);
            }
            if self.trace
                && let Some(pointer) = pointer.filter(|p| bounds.contains(*p))
            {
                let x = self.center[0] + f64::from(pointer.x - bounds.center().x) / scale;
                let y = eval(x);
                let trace = point(x, y);
                if y.is_finite() && bounds.contains(trace) {
                    painter.circle_filled(trace, 3.5, color(i));
                    painter.text(
                        trace + Vec2::new(6.0, -6.0),
                        Align2::LEFT_BOTTOM,
                        coordinates(x, y),
                        font(11.0),
                        palette.ink,
                    );
                }
            }
        }
        if !self.key_points {
            return;
        }
        let lines: Vec<(usize, &Curve)> = self
            .parsed
            .iter()
            .enumerate()
            .filter_map(|(i, parsed)| match &parsed.shape {
                Shape::Line(curve, false) => Some((i, curve)),
                _ => None,
            })
            .collect();
        let texts: Vec<String> = lines
            .iter()
            .map(|&(i, _)| self.equations[i].clone())
            .collect();
        if self
            .samples
            .points
            .as_ref()
            .is_none_or(|(equations, _)| *equations != texts)
        {
            let curves: Vec<(usize, &Curve, Cow<'_, [f64]>)> = lines
                .iter()
                .map(|&(i, curve)| {
                    let values = match self.samples.entries.get(i) {
                        Some(Some(cached)) => Cow::Borrowed(cached.values.as_slice()),
                        _ => Cow::Owned(
                            (0..=samples)
                                .map(|count| curve.y(angle, sample_x(count)))
                                .collect(),
                        ),
                    };
                    (i, curve, values)
                })
                .collect();
            let found = find_key_points(&curves, angle, [xmin, xmax], half_height);
            self.samples.points = Some((texts, found));
        }
        let Some((_, found)) = &self.samples.points else {
            return;
        };
        let mut hovered = None;
        for key in found {
            let p = point(key.x, key.y);
            if !bounds.shrink(2.0).contains(p) {
                continue;
            }
            painter.circle(
                p,
                4.0,
                palette.layered,
                Stroke::new(2.0_f32, color(key.curve)),
            );
            if pointer.is_some_and(|pointer| pointer.distance(p) < 9.0) {
                hovered = Some((p, key));
            }
        }
        if let Some((p, key)) = hovered {
            let text = format!("{}  {}", tr(key.kind.name()), coordinates(key.x, key.y));
            let galley = painter.layout_no_wrap(text, font(11.0), palette.ink);
            let left = p.x + 8.0 + galley.size().x + 8.0 < bounds.right();
            let anchor = if left {
                p + Vec2::new(8.0, -8.0 - galley.size().y)
            } else {
                p + Vec2::new(-8.0 - galley.size().x, -8.0 - galley.size().y)
            };
            let frame = Rect::from_min_size(anchor, galley.size()).expand(3.0);
            painter.rect_filled(frame, 3.0, palette.layered);
            painter.rect_stroke(
                frame,
                3.0,
                Stroke::new(1.0_f32, palette.border),
                egui::StrokeKind::Outside,
            );
            painter.galley(anchor, galley, palette.ink);
        }
    }
}

/// Splits sampled points into the lines to draw, breaking where a sample has
/// no value or the curve jumps by `jump` or more, as at a pole.
///
/// Each run is drawn as one line: egui rounds a short horizontal segment on its
/// own to nothing, which hid lines such as `y=3`.
fn unbroken_runs(points: impl Iterator<Item = Option<Pos2>>, jump: f32) -> Vec<Vec<Pos2>> {
    let mut runs = Vec::new();
    let mut run: Vec<Pos2> = Vec::new();
    for point in points {
        let joins = match (run.last(), point) {
            (Some(before), Some(point)) => (before.y - point.y).abs() < jump,
            _ => false,
        };
        if !joins && !run.is_empty() {
            let finished = std::mem::take(&mut run);
            if finished.len() > 1 {
                runs.push(finished);
            }
        }
        run.extend(point);
    }
    if run.len() > 1 {
        runs.push(run);
    }
    runs
}

/// A point as the display language writes one, such as `(1.5, 2)` or
/// `(1,5; 2)`.
fn coordinates(x: f64, y: f64) -> String {
    let number = |value: f64| {
        let text = format!("{value:.3}");
        let text = text.trim_end_matches('0').trim_end_matches('.');
        crate::localized(if text == "-0" { "0" } else { text })
    };
    let separator = if crate::russian() { "; " } else { ", " };
    format!("({}{separator}{})", number(x), number(y))
}

/// An equation parsed once, then reused until its text, the angle unit or
/// the language changes.
struct Parsed {
    text: String,
    angle: Angle,
    russian: bool,
    shape: Shape,
    problem: Option<&'static str>,
}

enum Shape {
    Empty,
    Invalid,
    /// An equation or inequality in both `x` and `y`.
    Region(Curve, Relation),
    /// `y = f(x)`, or a vertical line `x = c` when the flag is set.
    Line(Curve, bool),
}

impl Parsed {
    fn new(text: &str, angle: Angle) -> Self {
        let (shape, problem) = if text.trim().is_empty() {
            (Shape::Empty, None)
        } else if let Some((curve, relation)) = graph_relation(text) {
            (Shape::Region(curve, relation), None)
        } else {
            match graph_expression(text) {
                Some((curve, vertical)) if curve.supports(!vertical, false) => {
                    let problem = constant_error(&curve, angle);
                    (Shape::Line(curve, vertical), problem)
                }
                _ => (Shape::Invalid, Some("Invalid expression")),
            }
        };
        Self {
            text: text.to_owned(),
            angle,
            russian: crate::russian(),
            shape,
            problem,
        }
    }
}

fn equation_id(index: usize) -> egui::Id {
    egui::Id::unique(("graph-equation", index))
}

/// What a keypad key writes into an expression.
fn key_text(key: &str) -> Cow<'_, str> {
    Cow::Borrowed(match key {
        "x²" => "²",
        "x³" => "³",
        "√x" => "sqrt(",
        "∛x" => "cbrt(",
        "1/x" => "1/(",
        "|x|" => "abs(",
        "xʸ" => "^",
        "ʸ√x" => "root(",
        "10ˣ" => "10^(",
        "2ˣ" => "2^(",
        "eˣ" => "exp(",
        "logᵧ" => "logbase(",
        "±" => "-",
        "log" => "log(",
        "ln" => "ln(",
        // Other words are function names.
        _ if key.len() > 1 && key.is_ascii() => return Cow::Owned(format!("{key}(")),
        _ => key,
    })
}

/// Replaces the characters in `range` with `text` and returns the character
/// position after it.
fn replace_chars(target: &mut String, range: std::ops::Range<usize>, text: &str) -> usize {
    let byte = |at: usize| {
        target
            .char_indices()
            .nth(at)
            .map_or(target.len(), |(index, _)| index)
    };
    let bytes = byte(range.start)..byte(range.end);
    target.replace_range(bytes, text);
    range.start + text.chars().count()
}

/// The parsed form of equation `index`, parsing it again only when it
/// changed.
fn parsed<'a>(cache: &'a mut Vec<Parsed>, index: usize, text: &str, angle: Angle) -> &'a Parsed {
    while cache.len() <= index {
        cache.push(Parsed::new("", angle));
    }
    let entry = &mut cache[index];
    if entry.text != text || entry.angle != angle || entry.russian != crate::russian() {
        *entry = Parsed::new(text, angle);
    }
    entry
}

/// Why an expression without `x` or `y`, such as `y=1/0`, draws nothing.
fn constant_error(curve: &Curve, angle: Angle) -> Option<&'static str> {
    if !curve.supports(false, false) {
        return None;
    }
    precise::evaluate(&curve.expr, angle, None, None, &mut Vec::new())
        .err()
        .map(super::error_message)
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum PointKind {
    Root,
    Minimum,
    Maximum,
    Intercept,
    Intersection,
}

impl PointKind {
    fn name(self) -> &'static str {
        match self {
            Self::Root => "Root",
            Self::Minimum => "Minimum",
            Self::Maximum => "Maximum",
            Self::Intercept => "y-intercept",
            Self::Intersection => "Intersection",
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct KeyPoint {
    x: f64,
    y: f64,
    kind: PointKind,
    /// The equation whose color marks the point.
    curve: usize,
}

/// More crossings than this on one curve, as with `sin(100x)`, would only
/// cover it with marks.
const MAX_POINTS_PER_CURVE: usize = 24;

/// Roots, extrema, the y-intercept and intersections of `y = f(x)` curves,
/// found from their samples over `[xmin, xmax]` and refined with a few more
/// evaluations.
fn find_key_points(
    curves: &[(usize, &Curve, Cow<'_, [f64]>)],
    angle: Angle,
    [xmin, xmax]: [f64; 2],
    half_height: f64,
) -> Vec<KeyPoint> {
    let mut points = Vec::new();
    for (index, curve, values) in curves {
        let f = |x| curve.y(angle, x);
        let mut found = Vec::new();
        for (x, kind) in crossings(values, [xmin, xmax], half_height, &f)
            .into_iter()
            .map(|x| (x, PointKind::Root))
            .chain(extrema(values, [xmin, xmax], half_height, &f))
        {
            found.push(KeyPoint {
                x,
                y: if kind == PointKind::Root { 0.0 } else { f(x) },
                kind,
                curve: *index,
            });
        }
        if found.len() > MAX_POINTS_PER_CURVE {
            continue;
        }
        if xmin < 0.0 && xmax > 0.0 {
            let y = f(0.0);
            if y.is_finite() && !found.iter().any(|p| p.x == 0.0 && p.y == y) {
                found.push(KeyPoint {
                    x: 0.0,
                    y,
                    kind: PointKind::Intercept,
                    curve: *index,
                });
            }
        }
        points.extend(found);
    }
    for (a, (first, curve_a, values_a)) in curves.iter().enumerate() {
        for (_, curve_b, values_b) in &curves[a + 1..] {
            let difference: Vec<f64> = values_a
                .iter()
                .zip(values_b.iter())
                .map(|(a, b)| a - b)
                .collect();
            let f = |x| curve_a.y(angle, x) - curve_b.y(angle, x);
            let found = crossings(&difference, [xmin, xmax], half_height, &f);
            if found.len() > MAX_POINTS_PER_CURVE {
                continue;
            }
            points.extend(found.into_iter().filter_map(|x| {
                let y = curve_a.y(angle, x);
                y.is_finite().then_some(KeyPoint {
                    x,
                    y,
                    kind: PointKind::Intersection,
                    curve: *first,
                })
            }));
        }
    }
    points
}

/// Where the sampled function changes sign, refined to the crossing. Sign
/// changes across a pole, as in `1/x`, are left out.
fn crossings(
    values: &[f64],
    [xmin, xmax]: [f64; 2],
    half_height: f64,
    f: &impl Fn(f64) -> f64,
) -> Vec<f64> {
    let step = (xmax - xmin) / (values.len().max(2) - 1) as f64;
    let at = |k: usize| xmin + step * k as f64;
    let tolerance = half_height * 1e-6;
    // The plot breaks the line at a jump this large, as at a pole.
    let jump = half_height * 1.4;
    let mut roots = Vec::new();
    for (k, pair) in values.windows(2).enumerate() {
        let [a, b] = [pair[0], pair[1]];
        if a == 0.0 {
            // A sample that is exactly zero, such as x = 0 for x².
            let before = k.checked_sub(1).map(|j| values[j]);
            if before.is_none_or(|before| before != 0.0) && b != 0.0 {
                roots.push(at(k));
            }
            continue;
        }
        if !(a.is_finite() && b.is_finite())
            || b == 0.0
            || (a < 0.0) == (b < 0.0)
            || (a - b).abs() > jump
        {
            continue;
        }
        // The Illinois variant of regula falsi.
        let (mut x0, mut x1, mut y0, mut y1) = (at(k), at(k + 1), a, b);
        let mut x = x0;
        let mut side = 0;
        for _ in 0..30 {
            x = (x0 * y1 - x1 * y0) / (y1 - y0);
            let y = f(x);
            if !y.is_finite() || y == 0.0 || (x1 - x0).abs() < step * 1e-12 {
                break;
            }
            if (y < 0.0) == (y1 < 0.0) {
                x1 = x;
                y1 = y;
                if side == -1 {
                    y0 /= 2.0;
                }
                side = -1;
            } else {
                x0 = x;
                y0 = y;
                if side == 1 {
                    y1 /= 2.0;
                }
                side = 1;
            }
        }
        if f(x).abs() <= tolerance {
            roots.push(x);
        }
    }
    roots
}

/// Strict local minima and maxima of the samples, placed at the top of the
/// parabola through each three neighbouring samples. Like the plot, it
/// treats a jump of more than 0.7 of the view's height as a break, so poles
/// such as the one in 1/x² are left out.
fn extrema(
    values: &[f64],
    [xmin, xmax]: [f64; 2],
    half_height: f64,
    f: &impl Fn(f64) -> f64,
) -> Vec<(f64, PointKind)> {
    let step = (xmax - xmin) / (values.len().max(2) - 1) as f64;
    let mut found = Vec::new();
    for (k, triple) in values.windows(3).enumerate() {
        let [a, b, c] = [triple[0], triple[1], triple[2]];
        let jump = half_height * 1.4;
        if !(a.is_finite() && b.is_finite() && c.is_finite())
            || (b - a).abs() > jump
            || (c - b).abs() > jump
        {
            continue;
        }
        let kind = if b > a && b > c {
            PointKind::Maximum
        } else if b < a && b < c {
            PointKind::Minimum
        } else {
            continue;
        };
        let bend = a - 2.0 * b + c;
        let x = xmin + step * (k + 1) as f64 + step * (a - c) / (2.0 * bend);
        let y = f(x);
        let rise = (b - a).abs() + (c - b).abs();
        if y.is_finite() && (y - b).abs() <= rise.max(half_height * 1e-9) {
            found.push((x, kind));
        }
    }
    found
}

// Points come from binary arithmetic where its error is far below a pixel,
// and otherwise from the decimal engine, which keeps the literals of the
// source expression intact.
struct Curve {
    expr: Expr,
    program: Option<Program>,
    stack: RefCell<Vec<D>>,
    quick: RefCell<Vec<(f64, f64)>>,
}
impl Curve {
    fn parse(text: &str) -> Option<Self> {
        if text.len() > 1024 {
            return None;
        }
        let expr: Expr = text.parse().ok()?;
        Some(Self {
            program: Program::new(&expr),
            expr,
            stack: RefCell::new(Vec::new()),
            quick: RefCell::new(Vec::new()),
        })
    }
    fn supports(&self, x: bool, y: bool) -> bool {
        self.expr
            .variables()
            .all(|v| matches!(v, "pi" | "e") || (x && v == "x") || (y && v == "y"))
    }
    /// `f(x)` for a `y = f(x)` curve, or NaN where it is undefined.
    fn y(&self, angle: Angle, x: f64) -> f64 {
        self.at(angle, Some(x), None).unwrap_or(f64::NAN)
    }
    fn at(&self, angle: Angle, x: Option<f64>, y: Option<f64>) -> Option<f64> {
        if let Some(value) = self
            .program
            .as_ref()
            .and_then(|program| program.evaluate(angle, x, y, &mut self.quick.borrow_mut()))
        {
            return (!value.is_nan()).then_some(value);
        }
        let decimal = |v: f64| v.to_string().parse::<D>().ok();
        let x = x.and_then(decimal);
        let y = y.and_then(decimal);
        precise::evaluate(
            &self.expr,
            angle,
            x.as_ref(),
            y.as_ref(),
            &mut self.stack.borrow_mut(),
        )
        .ok()?
        .to_f64()
    }
}

fn graph_expression(input: &str) -> Option<(Curve, bool)> {
    let normalized = normalize_graph(input);
    let (expression, vertical) = if let Some((left, right)) = normalized.trim().split_once('=') {
        match left.trim() {
            "y" => (right, false),
            "x" => (right, true),
            _ => return None,
        }
    } else {
        (normalized.trim(), false)
    };
    let expr = Curve::parse(expression.trim())?;
    Some((expr, vertical))
}

#[derive(Clone, Copy)]
enum Relation {
    Equal,
    Less,
    More,
}

/// Names that a graph expression can use between functions.
const GRAPH_NAMES: [&str; 4] = ["x", "y", "pi", "e"];

/// The longest function, variable or constant name at the start of `text`.
fn known_name(text: &str) -> Option<&str> {
    let run = text
        .find(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_')
        .unwrap_or(text.len());
    (1..=run)
        .rev()
        .map(|end| &text[..end])
        .find(|name| GRAPH_NAMES.contains(name) || precise::is_function(name))
}

/// Writes the multiplications that graph input leaves out, such as `2x`,
/// `x sin(x)`, `2abs(x)` or `(x+1)(x-1)`.
fn normalize_graph(input: &str) -> String {
    #[derive(Clone, Copy, PartialEq)]
    enum Last {
        Start,
        Number,
        // A variable, a constant or a closing parenthesis.
        Value,
        Function,
        Other,
    }
    let plain = crate::locale::math_input(input)
        .replace('≤', "<=")
        .replace('≥', ">=");
    let mut result = String::with_capacity(plain.len() + 8);
    let mut last = Last::Start;
    let mut gap = false;
    let mut rest = plain.as_str();
    while let Some(ch) = rest.chars().next() {
        if ch.is_whitespace() {
            gap = true;
            rest = &rest[ch.len_utf8()..];
            continue;
        }
        let follows_value = matches!(last, Last::Number | Last::Value);
        let (token, kind) = if ch.is_ascii_digit() || ch == '.' {
            let mut end = rest
                .find(|c: char| !c.is_ascii_digit() && c != '.')
                .unwrap_or(rest.len());
            // Keep an exponent such as 2e3 or 1.5E-4 in the number.
            let tail = &rest.as_bytes()[end..];
            if matches!(tail.first(), Some(b'e' | b'E')) {
                let sign = usize::from(matches!(tail.get(1), Some(b'+' | b'-')));
                if tail.get(1 + sign).is_some_and(u8::is_ascii_digit) {
                    end += 1 + sign;
                    end += rest[end..]
                        .find(|c: char| !c.is_ascii_digit())
                        .unwrap_or(rest.len() - end);
                }
            }
            if last == Last::Value || (last == Last::Number && !gap) {
                result.push('*');
            } else if last == Last::Number {
                // Keep separate numbers apart, so 2 3 stays an error.
                result.push(' ');
            }
            (&rest[..end], Last::Number)
        } else if ch.is_ascii_alphabetic() || ch == '_' {
            if follows_value {
                result.push('*');
            }
            match known_name(rest) {
                Some(name) if precise::is_function(name) => (name, Last::Function),
                Some(name) => (name, Last::Value),
                None => {
                    let end = rest
                        .find(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                        .unwrap_or(rest.len());
                    (&rest[..end], Last::Other)
                }
            }
        } else if ch == '(' {
            if follows_value {
                result.push('*');
            }
            ("(", Last::Other)
        } else if ch == ')' {
            (")", Last::Value)
        } else {
            (&rest[..ch.len_utf8()], Last::Other)
        };
        result.push_str(token);
        rest = &rest[token.len()..];
        last = kind;
        gap = false;
    }
    result
}

fn graph_relation(input: &str) -> Option<(Curve, Relation)> {
    let text = normalize_graph(input);
    for (operator, relation) in [
        ("<=", Relation::Less),
        (">=", Relation::More),
        ("<", Relation::Less),
        (">", Relation::More),
        ("=", Relation::Equal),
    ] {
        let Some((a, b)) = text.split_once(operator) else {
            continue;
        };
        if matches!(relation, Relation::Equal) {
            let expr = Curve::parse(b)?;
            if (a == "y" && expr.supports(true, false)) || (a == "x" && expr.supports(false, false))
            {
                return None;
            }
        }
        let curve = Curve::parse(&format!("({a})-({b})"))?;
        if !curve.supports(true, true) {
            return None;
        }
        return Some((curve, relation));
    }
    None
}

const RELATION_CELLS: usize = 56;

fn relation_samples(bounds: Rect, eval: impl Fn(Pos2) -> f64) -> Vec<f64> {
    let cells = RELATION_CELLS;
    let step = bounds.size() / cells as f32;
    let point = |x: usize, y: usize| bounds.min + Vec2::new(x as f32 * step.x, y as f32 * step.y);
    let mut values = vec![0.0; (cells + 1) * (cells + 1)];
    for y in 0..=cells {
        for x in 0..=cells {
            values[y * (cells + 1) + x] = eval(point(x, y));
        }
    }
    values
}

fn draw_relation(
    painter: &egui::Painter,
    bounds: Rect,
    color: Color32,
    relation: Relation,
    values: &[f64],
) {
    const CELLS: usize = RELATION_CELLS;
    let step = bounds.size() / CELLS as f32;
    let point = |x: usize, y: usize| bounds.min + Vec2::new(x as f32 * step.x, y as f32 * step.y);
    let at = |x: usize, y: usize| values[y * (CELLS + 1) + x];
    let shaded = color.gamma_multiply(0.19);
    for y in 0..CELLS {
        for x in 0..CELLS {
            let points = [
                point(x, y),
                point(x + 1, y),
                point(x + 1, y + 1),
                point(x, y + 1),
            ];
            let vs = [at(x, y), at(x + 1, y), at(x + 1, y + 1), at(x, y + 1)];
            if !vs.iter().all(|v| v.is_finite()) {
                continue;
            }
            let midpoint = vs.iter().sum::<f64>();
            if matches!(relation, Relation::Less) && midpoint <= 0.0
                || matches!(relation, Relation::More) && midpoint >= 0.0
            {
                painter.rect_filled(Rect::from_min_max(points[0], points[2]), 0.0, shaded);
            }
            let mut crossings = [Pos2::ZERO; 4];
            let mut count = 0;
            for (a, b) in [(0, 1), (1, 2), (2, 3), (3, 0)] {
                if vs[a].is_sign_positive() != vs[b].is_sign_positive() {
                    crossings[count] = points[a].lerp(points[b], (vs[a] / (vs[a] - vs[b])) as f32);
                    count += 1;
                }
            }
            for &segment in crossings[..count].as_chunks::<2>().0 {
                painter.line_segment(segment, Stroke::new(1.6_f32, color));
            }
        }
    }
}

fn color(i: usize) -> Color32 {
    [
        Color32::from_rgb(67, 189, 246),
        Color32::from_rgb(250, 98, 107),
        Color32::from_rgb(114, 206, 140),
        Color32::from_rgb(250, 185, 88),
        Color32::from_rgb(175, 127, 255),
        Color32::from_rgb(245, 137, 194),
        Color32::from_rgb(30, 201, 198),
        Color32::from_rgb(240, 229, 128),
    ][i % 8]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sample_cache_reuses_only_matching_viewport_and_expression() {
        let mut cache = SampleCache::default();
        let viewport = |center, angle, russian| ViewportKey {
            bounds: Rect::from_min_size(Pos2::ZERO, Vec2::new(320., 400.)),
            center,
            half_width: 10.,
            angle,
            russian,
        };
        cache.prepare(viewport([0., 0.], Angle::Radians, false));
        assert_eq!(cache.values(0, "x^2", || vec![1., 2.]).as_ref(), &[1., 2.]);
        cache.prepare(viewport([0., 0.], Angle::Radians, false));
        assert_eq!(
            cache.values(0, "x^2", || panic!("cached")).as_ref(),
            &[1., 2.]
        );
        assert_eq!(cache.values(0, "x^3", || vec![3.]).as_ref(), &[3.]);
        cache.prepare(viewport([1., 0.], Angle::Radians, false));
        assert_eq!(cache.values(0, "x^3", || vec![4.]).as_ref(), &[4.]);
        cache.prepare(viewport([1., 0.], Angle::Degrees, false));
        assert_eq!(cache.values(0, "x^3", || vec![5.]).as_ref(), &[5.]);
        cache.prepare(viewport([1., 0.], Angle::Degrees, true));
        assert_eq!(cache.values(0, "x^3", || vec![6.]).as_ref(), &[6.]);
        assert_eq!(cache.values(4, "x", || vec![7.]).as_ref(), &[7.]);
    }

    #[test]
    fn prepared_graph_matches_regular_decimal_evaluation() {
        for text in [
            "9007199254740993 + x - 9007199254740992",
            "sin(x)+1.23e-8",
            "x^2 + y^2 - 4",
            "1/(x-1)",
        ] {
            let curve = Curve::parse(text).unwrap();
            for x in [-2.125, 0., 1., 123456.789] {
                let d: D = x.to_string().parse().unwrap();
                let y = D::from(2);
                let fresh = text.parse().unwrap();
                let expected =
                    precise::evaluate(&fresh, Angle::Radians, Some(&d), Some(&y), &mut Vec::new())
                        .ok()
                        .and_then(|v| v.to_f64());
                let value = curve.at(Angle::Radians, Some(x), Some(2.));
                assert!(
                    match (value, expected) {
                        (Some(a), Some(b)) => (a - b).abs() <= 1e-9 * b.abs().max(1.0),
                        (a, b) => a == b,
                    },
                    "{text} at {x}: {value:?} against {expected:?}"
                );
            }
        }
    }

    #[test]
    fn graph_keeps_digits_until_projection() {
        let (curve, _) = graph_expression("y=9007199254740993+x-9007199254740992").unwrap();
        assert_eq!(curve.at(Angle::Degrees, Some(2.), None), Some(3.));
    }
    #[test]
    fn graph_binds_variable_and_accepts_vertical_lines() {
        assert_eq!(normalize_graph("2sin(x)+x(x+1)+2π"), "2*sin(x)+x*(x+1)+2π");
        assert_eq!(normalize_graph("xx+yy"), "x*x+y*y");
        for (input, expected) in [
            ("x sin(x)", "x*sin(x)"),
            ("xsin(x)", "x*sin(x)"),
            ("2abs(x)", "2*abs(x)"),
            ("2exp(x)", "2*exp(x)"),
            ("2e", "2*e"),
            ("2ex", "2*e*x"),
            ("2e3x", "2e3*x"),
            ("1.5E-4 x", "1.5E-4*x"),
            ("(x+1)(x-1)", "(x+1)*(x-1)"),
            ("(x)2", "(x)*2"),
            ("x2", "x*2"),
            ("2 3", "2 3"),
            ("y = 2 x", "y=2*x"),
            ("log2(x)+sinh(x)", "log2(x)+sinh(x)"),
            ("logbase(x, 2)", "logbase(x,2)"),
            ("2pi x", "2*pi*x"),
            ("2foo(x)", "2*foo(x)"),
        ] {
            assert_eq!(normalize_graph(input), expected, "{input}");
        }
        assert!(graph_expression("2 3").is_none());
        for (text, x, y) in [
            ("y=x sin(x)", 2., 2. * 2f64.sin()),
            ("y=2abs(x)", -3., 6.),
            ("2exp(x)", 0., 2.),
        ] {
            let (curve, _) = graph_expression(text).unwrap();
            let value = curve.at(Angle::Radians, Some(x), None).unwrap();
            assert!((value - y).abs() < 1e-12, "{text}");
        }
        assert_eq!(
            Parsed::new("y=1/0", Angle::Radians).problem,
            Some("Cannot divide by zero")
        );
        assert_eq!(
            Parsed::new("y=10^1000000", Angle::Radians).problem,
            Some("Overflow")
        );
        assert_eq!(
            Parsed::new("y=sqrt(-1)", Angle::Radians).problem,
            Some("Invalid input")
        );
        assert_eq!(Parsed::new("y=x/0", Angle::Radians).problem, None);
        assert_eq!(Parsed::new("y=2", Angle::Radians).problem, None);
        let (expression, vertical) = graph_expression("y=x²-3").unwrap();
        assert!(!vertical);
        assert_eq!(expression.at(Angle::Radians, Some(2.), None).unwrap(), 1.0);
        let (expression, vertical) = graph_expression("x=3").unwrap();
        assert!(vertical);
        assert_eq!(expression.at(Angle::Radians, None, None).unwrap(), 3.0);
        let (circle, relation) = graph_relation("x²+y²=4").unwrap();
        assert!(matches!(relation, Relation::Equal));
        assert_eq!(circle.at(Angle::Radians, Some(2.0), Some(0.0)), Some(0.0));
        let (plane, relation) = graph_relation("y ≤ 2x").unwrap();
        assert!(matches!(relation, Relation::Less));
        assert_eq!(plane.at(Angle::Radians, Some(3.0), Some(4.0)), Some(-2.0));
        assert!(matches!(
            Parsed::new("y=x+z", Angle::Radians).shape,
            Shape::Invalid
        ));
        assert!(matches!(
            Parsed::new(" ", Angle::Radians).shape,
            Shape::Empty
        ));
    }

    #[test]
    fn draws_flat_stretches_as_one_line() {
        let point = |x: f32, y: f32| Some(Pos2::new(x, y));
        let runs = unbroken_runs(
            [
                point(0., 3.),
                point(1., 3.),
                point(2., 3.),
                None,
                point(4., 3.),
                point(5., 900.),
                point(6., 900.),
            ]
            .into_iter(),
            100.,
        );
        assert_eq!(runs.len(), 2);
        assert_eq!(runs[0].len(), 3);
        assert_eq!(runs[1], [Pos2::new(5., 900.), Pos2::new(6., 900.)]);

        // A constant reaches the screen as one line across the plot.
        let ctx = egui::Context::default();
        crate::fonts::configure_fonts(&ctx);
        let mut graph = Graph::default();
        graph.set_equations(&["y=3".into()]);
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(320., 500.))),
                ..Default::default()
            },
            |ui| graph.show(ui, Palette::new(true), false),
        );
        output.textures_delta.clear();
        assert!(output.shapes.iter().any(|shape| matches!(
            &shape.shape,
            egui::Shape::Path(path) if path.points.len() > 180
        )));
    }

    #[test]
    fn keypad_keys_write_at_the_cursor() {
        let mut text = "x+1".to_owned();
        assert_eq!(replace_chars(&mut text, 1..1, &key_text("x²")), 2);
        assert_eq!(text, "x²+1");
        assert_eq!(replace_chars(&mut text, 3..4, &key_text("sin")), 7);
        assert_eq!(text, "x²+sin(");
        assert_eq!(replace_chars(&mut text, 1..2, ""), 1);
        assert_eq!(text, "x+sin(");

        let ctx = egui::Context::default();
        let mut graph = Graph::default();
        graph.set_equations(&["y=2".into()]);
        for key in ["x", "⌫", "x", "+", "1"] {
            graph.type_key(&ctx, key);
        }
        assert_eq!(graph.equations(), ["y=2x+1"]);
        let mut state = egui::widgets::text_edit::TextEditState::default();
        let start = egui::text::CCursor::new(egui::text::CharIndex(2));
        state
            .cursor
            .set_char_range(Some(egui::text::CCursorRange::one(start)));
        state.store(&ctx, equation_id(0));
        for key in ["sin", "⌫", "3"] {
            graph.type_key(&ctx, key);
        }
        assert_eq!(graph.equations(), ["y=sin32x+1"]);
    }

    #[test]
    fn finds_roots_extrema_and_intersections() {
        let key = |texts: &[&str], range: [f64; 2]| {
            let curves: Vec<Curve> = texts
                .iter()
                .map(|text| graph_expression(text).unwrap().0)
                .collect();
            let samples = 400;
            let lists: Vec<(usize, &Curve, Cow<'_, [f64]>)> = curves
                .iter()
                .enumerate()
                .map(|(i, curve)| {
                    let values = (0..=samples)
                        .map(|k| {
                            let x = range[0] + (range[1] - range[0]) * k as f64 / samples as f64;
                            curve.y(Angle::Radians, x)
                        })
                        .collect();
                    (i, curve, Cow::Owned(values))
                })
                .collect();
            find_key_points(&lists, Angle::Radians, range, 10.0)
        };
        let near = |points: &[KeyPoint], kind, x: f64, y: f64| {
            points
                .iter()
                .any(|p| p.kind == kind && (p.x - x).abs() < 1e-6 && (p.y - y).abs() < 1e-6)
        };
        let points = key(&["y=x^2-2"], [-3.3, 3.1]);
        assert!(
            near(&points, PointKind::Root, -2f64.sqrt(), 0.0),
            "{points:?}"
        );
        assert!(near(&points, PointKind::Root, 2f64.sqrt(), 0.0));
        assert!(near(&points, PointKind::Minimum, 0.0, -2.0));
        assert!(
            near(&points, PointKind::Intercept, 0.0, -2.0)
                || near(&points, PointKind::Minimum, 0.0, -2.0)
        );
        let points = key(&["y=sin(x)"], [-1.0, 4.0]);
        assert!(near(&points, PointKind::Root, 0.0, 0.0));
        assert!(near(&points, PointKind::Root, std::f64::consts::PI, 0.0));
        assert!(points.iter().any(|p| p.kind == PointKind::Maximum
            && (p.x - std::f64::consts::FRAC_PI_2).abs() < 1e-4
            && (p.y - 1.0).abs() < 1e-8));
        // No root or peak at the pole of 1/x or 1/x².
        let points = key(&["y=1/x", "y=1/x^2"], [-2.05, 2.0]);
        assert!(
            points.iter().all(|p| p.kind == PointKind::Intersection),
            "{points:?}"
        );
        assert!(near(&points, PointKind::Intersection, 1.0, 1.0));
        let points = key(&["y=x", "y=2-x"], [-5.0, 5.0]);
        assert!(near(&points, PointKind::Intersection, 1.0, 1.0));
        assert!(key(&["y=sin(100x)"], [-10.0, 10.0]).len() <= 1);
        assert_eq!(coordinates(1.5, -0.0001), "(1.5, 0)");
    }
}
