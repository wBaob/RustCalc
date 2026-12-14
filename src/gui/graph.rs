use super::{functions, normalize, Angle};
use crate::locale::tr;
use crate::modes::format_value;
use crate::{font, rect, Palette};
use eframe::egui::{self, Align2, Color32, Pos2, Rect, RichText, Sense, Stroke, Ui, Vec2};
use meval::Expr;

pub(crate) struct Graph {
    equations: Vec<String>,
    center: [f64; 2],
    half_width: f64,
    angle: Angle,
    trace: bool,
    grid: bool,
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
        }
    }
}
impl Graph {
    pub(crate) fn show(&mut self, ui: &mut Ui, palette: Palette) {
        let bounds = ui.max_rect();
        let header = rect(
            bounds.left() + 2.0,
            bounds.top() + 1.0,
            bounds.width() - 4.0,
            28.0,
        );
        ui.scope_builder(egui::UiBuilder::new().max_rect(header), |ui| {
            ui.horizontal(|ui| {
                if ui.small_button(tr("Reset view")).clicked() {
                    self.center = [0.0, 0.0];
                    self.half_width = 10.0;
                }
                if ui.small_button(self.angle.title()).clicked() {
                    self.angle = self.angle.next();
                }
                ui.checkbox(&mut self.trace, tr("Trace"));
                ui.checkbox(&mut self.grid, tr("Grid"));
            });
        });
        let plot = rect(
            bounds.left() + 1.0,
            bounds.top() + 33.0,
            bounds.width() - 2.0,
            (bounds.height() * 0.56).max(135.0),
        );
        self.plot(ui, plot, palette);
        let entry = Rect::from_min_max(
            Pos2::new(bounds.left() + 3.0, plot.bottom() + 6.0),
            bounds.max - Vec2::new(3.0, 4.0),
        );
        ui.scope_builder(egui::UiBuilder::new().max_rect(entry), |ui| {
            let mut remove = None;
            egui::ScrollArea::vertical()
                .max_height(entry.height())
                .show(ui, |ui| {
                    for (i, equation) in self.equations.iter_mut().enumerate() {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("●").color(color(i)));
                            ui.add(
                                egui::TextEdit::singleline(equation)
                                    .hint_text(tr("Enter an expression"))
                                    .desired_width(entry.width() - 62.0)
                                    .char_limit(512),
                            );
                            if ui
                                .small_button("×")
                                .on_hover_text(tr("Remove expression"))
                                .clicked()
                            {
                                remove = Some(i);
                            }
                        });
                        if !equation.trim().is_empty() && !valid(equation, self.angle) {
                            ui.label(
                                RichText::new(tr("Invalid expression"))
                                    .color(palette.secondary)
                                    .size(12.0),
                            );
                        }
                    }
                    if self.equations.len() < 8 && ui.button(tr("+ Add expression")).clicked() {
                        self.equations.push(String::new());
                    }
                });
            if let Some(index) = remove {
                self.equations.remove(index);
                if self.equations.is_empty() {
                    self.equations.push(String::new());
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
        let half_height = self.half_width * f64::from(bounds.height() / bounds.width());
        let scale = f64::from(bounds.width()) / (2.0 * self.half_width);
        if response.dragged() {
            let delta = ui.input(|i| i.pointer.delta());
            self.center[0] -= f64::from(delta.x) / scale;
            self.center[1] += f64::from(delta.y) / scale;
        }
        let painter = ui.painter().with_clip_rect(bounds);
        painter.rect_filled(bounds, 3.0, palette.layered);
        let point = |x: f64, y: f64| {
            Pos2::new(
                bounds.center().x + ((x - self.center[0]) * scale) as f32,
                bounds.center().y - ((y - self.center[1]) * scale) as f32,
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
                if x.abs() > step * 0.01 {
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
                if y.abs() > step * 0.01 {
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
        let samples = bounds.width().clamp(180.0, 900.0) as usize;
        let pointer = ui.input(|i| i.pointer.hover_pos());
        for (i, text) in self.equations.iter().enumerate() {
            if let Some((eval, relation)) = graph_relation(text, self.angle) {
                let to_world = |screen: Pos2| {
                    (
                        self.center[0] + f64::from(screen.x - bounds.center().x) / scale,
                        self.center[1] - f64::from(screen.y - bounds.center().y) / scale,
                    )
                };
                draw_relation(&painter, bounds, color(i), relation, |screen| {
                    let (x, y) = to_world(screen);
                    eval(x, y)
                });
                continue;
            }
            let Some((expression, vertical)) = graph_expression(text) else {
                continue;
            };
            let context = functions(self.angle);
            let stroke = Stroke::new(2.0_f32, color(i));
            if vertical {
                if let Ok(x) = expression.eval_with_context(context) {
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
            let Ok(eval) = expression.bind_with_context(context, "x") else {
                continue;
            };
            let mut previous: Option<Pos2> = None;
            for count in 0..=samples {
                let x = xmin + (xmax - xmin) * count as f64 / samples as f64;
                let y = eval(x);
                if y.is_finite() && (y - self.center[1]).abs() < half_height * 5.0 {
                    let p = point(x, y);
                    if let Some(before) = previous {
                        if (before.y - p.y).abs() < bounds.height() * 0.7 {
                            painter.line_segment([before, p], stroke);
                        }
                    }
                    previous = Some(p);
                } else {
                    previous = None;
                }
            }
            if self.trace {
                if let Some(pointer) = pointer.filter(|p| bounds.contains(*p)) {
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
}

fn valid(input: &str, angle: Angle) -> bool {
    if graph_relation(input, angle).is_some() {
        return true;
    }
    let Some((expression, vertical)) = graph_expression(input) else {
        return false;
    };
    if vertical {
        expression.eval_with_context(functions(angle)).is_ok()
    } else {
        expression.bind_with_context(functions(angle), "x").is_ok()
    }
}

fn graph_expression(input: &str) -> Option<(Expr, bool)> {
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
    let expr = expression.trim().parse().ok()?;
    Some((expr, vertical))
}

#[derive(Clone, Copy)]
enum Relation {
    Equal,
    Less,
    More,
}

fn normalize_graph(input: &str) -> String {
    let plain = normalize(&crate::locale::math_input(input))
        .replace('≤', "<=")
        .replace('≥', ">=");
    let mut result = String::with_capacity(plain.len());
    let mut previous = ' ';
    for ch in plain.chars() {
        if ch.is_whitespace() {
            continue;
        }
        if ((previous.is_ascii_digit() || previous == ')') && matches!(ch, 'x' | 'y' | '('))
            || matches!((previous, ch), ('x', 'y') | ('y', 'x'))
        {
            result.push('*');
        }
        result.push(ch);
        previous = ch;
    }
    result
}

fn graph_relation(input: &str, angle: Angle) -> Option<(impl Fn(f64, f64) -> f64, Relation)> {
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
            if let Ok(expr) = b.parse::<Expr>() {
                if (a == "y"
                    && expr
                        .clone()
                        .bind_with_context(functions(angle), "x")
                        .is_ok())
                    || (a == "x" && expr.eval_with_context(functions(angle)).is_ok())
                {
                    return None;
                }
            }
        }
        let expression = format!("({a})-({b})").parse::<Expr>().ok()?;
        return expression
            .bind2_with_context(functions(angle), "x", "y")
            .ok()
            .map(|eval| (eval, relation));
    }
    None
}

fn draw_relation(
    painter: &egui::Painter,
    bounds: Rect,
    color: Color32,
    relation: Relation,
    eval: impl Fn(Pos2) -> f64,
) {
    const CELLS: usize = 56;
    let step = bounds.size() / CELLS as f32;
    let point = |x: usize, y: usize| bounds.min + Vec2::new(x as f32 * step.x, y as f32 * step.y);
    let mut values = vec![0.0; (CELLS + 1) * (CELLS + 1)];
    for y in 0..=CELLS {
        for x in 0..=CELLS {
            values[y * (CELLS + 1) + x] = eval(point(x, y));
        }
    }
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
    fn graph_binds_variable_and_accepts_vertical_lines() {
        let (expression, vertical) = graph_expression("y=x²-3").unwrap();
        assert!(!vertical);
        assert_eq!(expression.bind("x").unwrap()(2.0), 1.0);
        let (expression, vertical) = graph_expression("x=3").unwrap();
        assert!(vertical);
        assert_eq!(expression.eval().unwrap(), 3.0);
        let (circle, relation) = graph_relation("x²+y²=4", Angle::Radians).unwrap();
        assert!(matches!(relation, Relation::Equal));
        assert_eq!(circle(2.0, 0.0), 0.0);
        let (plane, relation) = graph_relation("y ≤ 2x", Angle::Radians).unwrap();
        assert!(matches!(relation, Relation::Less));
        assert_eq!(plane(3.0, 4.0), -2.0);
    }
}
