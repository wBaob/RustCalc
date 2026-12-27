use super::{Angle, normalize, precise};
use crate::locale::tr;
use crate::modes::format_value;
use crate::{Palette, font, rect};
use bigdecimal::{BigDecimal as D, ToPrimitive};
use eframe::egui::{self, Align2, Color32, Pos2, Rect, RichText, Sense, Stroke, Ui, Vec2};
use rustcalc::expr::Expr;
use std::{borrow::Cow, cell::RefCell};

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
    copy_pending: bool,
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
}

impl SampleCache {
    fn prepare(&mut self, viewport: ViewportKey) {
        if self.viewport.as_ref() != Some(&viewport) {
            self.entries = Default::default();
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
    pub(crate) fn release_samples(&mut self) {
        self.samples = SampleCache::default();
    }

    pub(crate) fn show(&mut self, ui: &mut Ui, palette: Palette) {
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
        if !self.editing {
            let mut paper = Palette::new(false);
            paper.layered = Color32::WHITE;
            paper.border = Color32::from_gray(227);
            paper.muted = Color32::BLACK;
            self.plot(ui, bounds, paper);
            if self.copy_pending {
                if let Some(img) = ui.input(|i| {
                    i.events.iter().find_map(|e| {
                        if let egui::Event::Screenshot { image, .. } = e {
                            Some(image.clone())
                        } else {
                            None
                        }
                    })
                }) {
                    ui.ctx()
                        .copy_image(img.region(&bounds, Some(ui.ctx().pixels_per_point())));
                    self.copy_pending = false;
                } else {
                    ui.ctx()
                        .send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
                    return;
                }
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
                        0 => self.half_width = (self.half_width / 1.5).max(0.001),
                        1 => self.half_width = (self.half_width * 1.5).min(1e7),
                        2 => {
                            self.center = [0., 0.];
                            self.half_width = 10.;
                        }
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
                    .open(&mut self.settings)
                    .show(ui.ctx(), |ui| {
                        if ui.button(self.angle.title()).clicked() {
                            self.angle = self.angle.next();
                        }
                        ui.checkbox(&mut self.grid, tr("Grid"));
                        ui.checkbox(&mut self.trace, tr("Trace"));
                    });
            }
            return;
        }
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
                                    ui.close_menu();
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
                crate::modes::grid_cell(keypad, i, 5, 7, 2.),
                face,
                tone,
                palette,
            ) {
                next = Some(key);
            }
        }
        if let Some(key) = next {
            let eq = &mut self.equations[self.active];
            match key {
                "2nd" => self.second = !self.second,
                "C" => eq.clear(),
                "⌫" => {
                    eq.pop();
                }
                "Enter" => self.editing = false,
                _ if key.len() > 1
                    && key.is_ascii()
                    && !matches!(key, "1/x" | "log" | "ln" | "|x|")
                    && eq.len() < 512 =>
                {
                    eq.push_str(key);
                    eq.push('(');
                }
                _ if eq.len() < 512 => eq.push_str(match key {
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
                    _ => key,
                }),
                _ => {}
            }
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
                                    .vertical_align(egui::Align::Center)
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
                        let problem = if equation.trim().is_empty() {
                            None
                        } else if !valid(equation, self.angle) {
                            Some("Invalid expression")
                        } else {
                            constant_error(equation, self.angle)
                        };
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

    fn plot(&mut self, ui: &Ui, bounds: Rect, palette: Palette) {
        let response = ui.interact(bounds, ui.id().with("plot"), Sense::click_and_drag());
        if response.hovered() {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            self.half_width =
                (self.half_width * (-f64::from(scroll) * 0.006).exp()).clamp(0.001, 1.0e7);
        }
        let half_height = self.half_width;
        let scale_y = f64::from(bounds.height()) / (2. * half_height);
        let scale = f64::from(bounds.width()) / (2.0 * self.half_width);
        if response.dragged() {
            let delta = ui.input(|i| i.pointer.delta());
            self.center[0] -= f64::from(delta.x) / scale;
            self.center[1] += f64::from(delta.y) / scale_y;
        }
        let painter = ui.painter().with_clip_rect(bounds);
        painter.rect_filled(bounds, 3.0, palette.layered);
        let point = |x: f64, y: f64| {
            Pos2::new(
                bounds.center().x + ((x - self.center[0]) * scale) as f32,
                bounds.center().y - ((y - self.center[1]) * scale_y) as f32,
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
        if self.grid {
            for i in 0..40 {
                let x = (xmin / step).ceil() * step + f64::from(i) * step;
                if x > xmax {
                    break;
                }
                let p = point(x, 0.0);
                painter.line_segment(
                    [
                        Pos2::new(p.x, bounds.top()),
                        Pos2::new(p.x, bounds.bottom()),
                    ],
                    Stroke::new(1.0_f32, palette.border),
                );
                if self.trace && x.abs() > step * 0.01 {
                    painter.text(
                        Pos2::new(
                            p.x + 2.0,
                            p.y.clamp(bounds.top() + 2.0, bounds.bottom() - 13.0) + 2.0,
                        ),
                        Align2::LEFT_TOP,
                        format_value(x),
                        font(9.0),
                        palette.secondary,
                    );
                }
            }
            for i in 0..40 {
                let y = (ymin / step).ceil() * step + f64::from(i) * step;
                if y > ymax {
                    break;
                }
                let p = point(0.0, y);
                painter.line_segment(
                    [
                        Pos2::new(bounds.left(), p.y),
                        Pos2::new(bounds.right(), p.y),
                    ],
                    Stroke::new(1.0_f32, palette.border),
                );
                if self.trace && y.abs() > step * 0.01 {
                    painter.text(
                        Pos2::new(
                            p.x.clamp(bounds.left(), bounds.right() - 30.0) + 2.0,
                            p.y + 2.0,
                        ),
                        Align2::LEFT_TOP,
                        format_value(y),
                        font(9.0),
                        palette.secondary,
                    );
                }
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
            painter.text(p, Align2::CENTER_CENTER, t, font(12.), Color32::BLACK);
        }
        for d in [-1., 1.] {
            let p = Pos2::new(bounds.right() - 2., origin.y);
            painter.line_segment(
                [p, p + Vec2::new(-6., 6. * d)],
                Stroke::new(1_f32, Color32::BLACK),
            );
            let p = Pos2::new(origin.x, bounds.top() + 2.);
            painter.line_segment(
                [p, p + Vec2::new(6. * d, 6.)],
                Stroke::new(1_f32, Color32::BLACK),
            );
        }
        let samples = bounds.width().clamp(180.0, 900.0) as usize;
        let pointer = ui.input(|i| i.pointer.hover_pos());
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
        for (i, text) in self.equations.iter().enumerate() {
            if let Some((eval, relation)) = graph_relation(text, self.angle) {
                let to_world = |screen: Pos2| {
                    (
                        self.center[0] + f64::from(screen.x - bounds.center().x) / scale,
                        self.center[1] - f64::from(screen.y - bounds.center().y) / scale_y,
                    )
                };
                let values = self.samples.values(i, text, || {
                    relation_samples(bounds, |screen| {
                        let (x, y) = to_world(screen);
                        eval(x, y)
                    })
                });
                draw_relation(&painter, bounds, color(i), relation, &values);
                continue;
            }
            let Some((expression, vertical)) = graph_expression(text) else {
                continue;
            };
            let angle = self.angle;
            let stroke = Stroke::new(2.0_f32, color(i));
            if vertical {
                if let Some(x) = expression.at(angle, None, None) {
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
            let eval = |x| expression.at(angle, Some(x), None).unwrap_or(f64::NAN);
            let sample_x = |count| xmin + (xmax - xmin) * count as f64 / samples as f64;
            let values = self.samples.values(i, text, || {
                (0..=samples).map(|count| eval(sample_x(count))).collect()
            });
            let mut previous: Option<Pos2> = None;
            for (count, &y) in values.iter().enumerate() {
                let x = sample_x(count);
                if y.is_finite() && (y - self.center[1]).abs() < half_height * 5.0 {
                    let p = point(x, y);
                    if let Some(before) = previous
                        && (before.y - p.y).abs() < bounds.height() * 0.7
                    {
                        painter.line_segment([before, p], stroke);
                    }
                    previous = Some(p);
                } else {
                    previous = None;
                }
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
                        format!("({x:.3}, {y:.3})"),
                        font(11.0),
                        palette.ink,
                    );
                }
            }
        }
    }
}

fn valid(input: &str, angle: Angle) -> bool {
    if graph_relation(input, angle).is_some() {
        return true;
    }
    let Some((expression, vertical)) = graph_expression(input) else {
        return false;
    };
    expression.supports(!vertical, false)
}

/// Why an expression without `x` or `y`, such as `y=1/0`, draws nothing.
fn constant_error(input: &str, angle: Angle) -> Option<&'static str> {
    let (curve, _) = graph_expression(input)?;
    if !curve.supports(false, false) {
        return None;
    }
    precise::evaluate(&curve.expr, angle, None, None, &mut Vec::new())
        .err()
        .map(super::error_message)
}

// Only raster coordinates cross the floating-point boundary. Keep literals
// from the source expression intact when sampling each point.
struct Curve {
    expr: Expr,
    stack: RefCell<Vec<D>>,
}
impl Curve {
    fn parse(text: &str) -> Option<Self> {
        if text.len() > 1024 {
            return None;
        }
        Some(Self {
            expr: text.parse().ok()?,
            stack: RefCell::new(Vec::new()),
        })
    }
    fn supports(&self, x: bool, y: bool) -> bool {
        self.expr
            .variables()
            .all(|v| matches!(v, "pi" | "e") || (x && v == "x") || (y && v == "y"))
    }
    fn at(&self, angle: Angle, x: Option<f64>, y: Option<f64>) -> Option<f64> {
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
    let plain = normalize(&crate::locale::math_input(input))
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

fn graph_relation(
    input: &str,
    angle: Angle,
) -> Option<(impl Fn(f64, f64) -> f64 + use<>, Relation)> {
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
        return Some((
            move |x, y| curve.at(angle, Some(x), Some(y)).unwrap_or(f64::NAN),
            relation,
        ));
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
                assert_eq!(
                    curve.at(Angle::Radians, Some(x), Some(2.)),
                    expected,
                    "{text} at {x}"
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
        assert_eq!(
            normalize_graph("2sin(x)+x(x+1)+2π"),
            "2*sin(x)+x*(x+1)+2*pi"
        );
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
            constant_error("y=1/0", Angle::Radians),
            Some("Cannot divide by zero")
        );
        assert_eq!(
            constant_error("y=10^1000000", Angle::Radians),
            Some("Overflow")
        );
        assert_eq!(
            constant_error("y=sqrt(-1)", Angle::Radians),
            Some("Invalid input")
        );
        assert_eq!(constant_error("y=x/0", Angle::Radians), None);
        assert_eq!(constant_error("y=2", Angle::Radians), None);
        let (expression, vertical) = graph_expression("y=x²-3").unwrap();
        assert!(!vertical);
        assert_eq!(expression.at(Angle::Radians, Some(2.), None).unwrap(), 1.0);
        let (expression, vertical) = graph_expression("x=3").unwrap();
        assert!(vertical);
        assert_eq!(expression.at(Angle::Radians, None, None).unwrap(), 3.0);
        let (circle, relation) = graph_relation("x²+y²=4", Angle::Radians).unwrap();
        assert!(matches!(relation, Relation::Equal));
        assert_eq!(circle(2.0, 0.0), 0.0);
        let (plane, relation) = graph_relation("y ≤ 2x", Angle::Radians).unwrap();
        assert!(matches!(relation, Relation::Less));
        assert_eq!(plane(3.0, 4.0), -2.0);
    }
}
