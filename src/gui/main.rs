#![cfg_attr(all(target_os = "windows", not(test)), windows_subsystem = "windows")]

mod locale;
use locale::{decimal, russian, tr, Language};
mod modes;

use eframe::egui::{
    self, Align2, Color32, Context, Event, FontData, FontDefinitions, FontFamily, FontId, Id, Key,
    Modifiers, Pos2, Rect, RichText, Sense, Ui, Vec2, ViewportCommand, WidgetInfo, WidgetType,
};
use modes::{Converter, Modes};
use rustcalc::standard::{self as calculator, Action, Calculator, Operator};
use std::sync::Arc;

const ICON_MENU: &str = "\u{e700}";
const ICON_HISTORY: &str = "\u{e81c}";
const ICON_COMPACT: &str = "\u{ee49}";
const INIT_SIZE: Vec2 = Vec2::new(320.0, 500.0);

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Page {
    #[default]
    Standard,
    Scientific,
    Graphing,
    Programmer,
    Date,
    Convert(Converter),
    Settings,
}

impl Page {
    fn title(self) -> &'static str {
        match self {
            Self::Standard => "Standard",
            Self::Scientific => "Scientific",
            Self::Graphing => "Graphing",
            Self::Programmer => "Programmer",
            Self::Date => "Date calculation",
            Self::Convert(kind) => kind.title(),
            Self::Settings => "Settings",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Theme {
    Light,
    Dark,
    #[default]
    System,
}

#[derive(Clone, Copy)]
struct Palette {
    bg: Color32,
    layered: Color32,
    button: Color32,
    number: Color32,
    motion: Color32,
    accent: Color32,
    accent_hover: Color32,
    ink: Color32,
    secondary: Color32,
    muted: Color32,
    border: Color32,
    on_accent: Color32,
}

impl Palette {
    fn new(dark: bool) -> Self {
        if dark {
            Self {
                bg: Color32::from_gray(32),
                layered: Color32::from_gray(43),
                button: Color32::from_gray(50),
                number: Color32::from_gray(59),
                motion: Color32::from_gray(69),
                accent: Color32::from_rgb(76, 194, 255),
                accent_hover: Color32::from_rgb(60, 168, 212),
                ink: Color32::WHITE,
                secondary: Color32::from_gray(195),
                muted: Color32::from_gray(125),
                border: Color32::from_gray(48),
                on_accent: Color32::from_gray(16),
            }
        } else {
            Self {
                bg: Color32::from_rgb(243, 243, 243),
                layered: Color32::from_gray(249),
                button: Color32::from_gray(249),
                number: Color32::WHITE,
                motion: Color32::from_gray(234),
                accent: Color32::from_rgb(0, 103, 192),
                accent_hover: Color32::from_rgb(0, 91, 169),
                ink: Color32::from_gray(24),
                secondary: Color32::from_gray(78),
                muted: Color32::from_gray(152),
                border: Color32::from_gray(230),
                on_accent: Color32::WHITE,
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Panel {
    History,
    Memory,
}

#[derive(Default)]
struct App {
    title_icon: Option<egui::TextureHandle>,
    converter_font_loaded: bool,
    theme_open: bool,
    about_open: bool,
    theme_error: bool,
    standard: Calculator,
    modes: Modes,
    page: Page,
    previous_page: Page,
    menu: bool,
    panel: Option<Panel>,
    pinned: bool,
    normal_size: Option<Vec2>,
    theme: Theme,
    applied_theme: Option<bool>,
}

impl App {
    fn theme_is_dark(&self, ctx: &Context) -> bool {
        match self.theme {
            Theme::Dark => true,
            Theme::Light => false,
            Theme::System => ctx.input(|state| state.raw.system_theme) != Some(egui::Theme::Light),
        }
    }

    fn toggle_pin(&mut self, ctx: &Context) {
        self.pinned = !self.pinned;
        if self.pinned {
            self.normal_size = ctx.input(|i| i.viewport().inner_rect.map(|r| r.size()));
            self.panel = None;
            self.menu = false;
            ctx.send_viewport_cmd(ViewportCommand::WindowLevel(egui::WindowLevel::AlwaysOnTop));
            ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(Vec2::new(250.0, 275.0)));
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(263.0, 302.0)));
        } else {
            ctx.send_viewport_cmd(ViewportCommand::WindowLevel(egui::WindowLevel::Normal));
            ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(INIT_SIZE));
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(
                self.normal_size.unwrap_or(INIT_SIZE),
            ));
        }
    }

    fn keyboard(&mut self, ctx: &Context) {
        if !self.pinned {
            for (key, page) in [
                (Key::Num1, Page::Standard),
                (Key::Num2, Page::Scientific),
                (Key::Num3, Page::Graphing),
                (Key::Num4, Page::Programmer),
                (Key::Num5, Page::Date),
            ] {
                if ctx.input_mut(|i| i.consume_key(Modifiers::ALT, key)) {
                    self.change_page(page);
                    ctx.input_mut(|i| i.events.retain(|e| !matches!(e, Event::Text(_))));
                    return;
                }
            }
        }

        if (self.menu || self.panel.is_some() || self.page == Page::Standard)
            && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
        {
            if self.menu {
                self.menu = false;
                return;
            }
            if self.panel.take().is_some() {
                return;
            }
            if self.page == Page::Standard {
                self.standard.press(Action::Clear);
                return;
            }
        }
        if self.page != Page::Standard || self.menu {
            return;
        }

        for event in ctx.input(|input| input.events.clone()) {
            let action = match event {
                Event::Text(text) => text_key(&text),
                Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } => {
                    if modifiers.alt && matches!(key, Key::ArrowUp | Key::ArrowDown) {
                        self.toggle_pin(ctx);
                        return;
                    }
                    let action = match (key, modifiers) {
                        (Key::Enter, Modifiers::NONE) => Some(Action::Equals),
                        (Key::Backspace, Modifiers::NONE) => Some(Action::Backspace),
                        (Key::Delete, Modifiers::NONE) => Some(Action::ClearEntry),
                        (Key::F9, Modifiers::NONE) => Some(Action::Negate),
                        (Key::R, _) if modifiers.ctrl => Some(Action::MemoryRecall),
                        (Key::L, _) if modifiers.ctrl => Some(Action::MemoryClear),
                        (Key::M, _) if modifiers.ctrl => Some(Action::MemoryStore),
                        (Key::P, _) if modifiers.ctrl => Some(Action::MemoryAdd),
                        (Key::Q, _) if modifiers.ctrl => Some(Action::MemorySubtract),
                        (Key::H, _) if modifiers.ctrl => {
                            self.toggle_panel(Panel::History);
                            None
                        }
                        _ => None,
                    };
                    if action.is_some() {
                        ctx.input_mut(|i| i.consume_key(modifiers, key));
                    }
                    action
                }
                Event::Copy => {
                    if let Some(value) = self.standard.number_for_clipboard() {
                        ctx.copy_text(localized(&value));
                    }
                    None
                }
                Event::Paste(text) => {
                    self.standard.paste_number(&text);
                    None
                }
                _ => None,
            };
            if let Some(action) = action {
                self.standard.press(action);
            }
        }
    }

    fn toggle_panel(&mut self, panel: Panel) {
        self.panel = if self.panel == Some(panel) {
            None
        } else {
            Some(panel)
        };
    }

    fn change_page(&mut self, page: Page) {
        if self.page == Page::Graphing && page != Page::Graphing {
            self.modes.release_graph_samples();
        }
        if page == Page::Settings && self.page != Page::Settings {
            self.previous_page = self.page;
        }
        self.page = page;
        self.menu = false;
        self.panel = None;
    }

    fn header(&mut self, ui: &mut Ui, bounds: Rect, palette: Palette, docked: bool) {
        let top = bounds.top();
        let left = bounds.left();
        let right = bounds.right();
        if self.page == Page::Settings {
            label(
                ui,
                rect(left + 24., top + 2., right - left - 30., 40.),
                tr("Settings"),
                semibold(19.5),
                palette.ink,
                Align2::LEFT_CENTER,
            );
            return;
        }
        if !self.pinned
            && control(
                ui,
                rect(left + 4.0, top + 5.0, 40.0, 40.0),
                glyph(ICON_MENU, "Open navigation", 14.0),
                Tone::Clear,
                palette,
            )
        {
            self.menu = !self.menu;
        }

        if !self.pinned {
            label(
                ui,
                rect(
                    left + 47.0,
                    top + 2.0,
                    (right - left - 54.0).max(200.0),
                    40.0,
                ),
                self.page.title(),
                semibold(19.5),
                palette.ink,
                Align2::LEFT_CENTER,
            );
        }

        if self.page == Page::Scientific
            && control(
                ui,
                rect(right - 43., top + 5., 38., 40.),
                glyph(ICON_HISTORY, "History", 16.),
                Tone::Clear,
                palette,
            )
        {
            self.modes.toggle_history();
        }
        if self.page == Page::Standard {
            let pin_x = if self.pinned {
                right - 43.0
            } else {
                left + if russian() { 149.0 } else { 137.0 }
            };
            if control(
                ui,
                rect(pin_x, top + 6.0, 38.0, 40.0),
                glyph(
                    ICON_COMPACT,
                    if self.pinned {
                        "Exit always on top"
                    } else {
                        "Keep on top"
                    },
                    16.0,
                ),
                Tone::Clear,
                palette,
            ) {
                self.toggle_pin(ui.ctx());
            }
            if !self.pinned
                && !docked
                && control(
                    ui,
                    rect(right - 43.0, top + 6.0, 38.0, 40.0),
                    glyph(ICON_HISTORY, "History", 16.0),
                    Tone::Clear,
                    palette,
                )
            {
                self.toggle_panel(Panel::History);
            }
        }
    }

    fn standard(&mut self, ui: &mut Ui, bounds: Rect, palette: Palette, panel_open: bool) {
        let gap = 2.0;
        let display_top = bounds.top()
            + if self.pinned {
                24.0
            } else {
                (bounds.height() * 0.14 + 1.0).max(69.0)
            };
        let keypad_top = if self.pinned {
            bounds.top() + 80.0
        } else {
            bounds.top() + (bounds.height() * 0.363).max(170.0)
        };
        let memory_height = if self.pinned { 0.0 } else { 32.0 };
        let lhs = bounds.left() + 4.0;
        let equation = localized(self.standard.equation());
        label(
            ui,
            rect(lhs, display_top - 15.0, bounds.width() - 18.0, 22.0),
            &equation,
            font(14.0),
            palette.secondary,
            Align2::RIGHT_CENTER,
        );
        let display = group_number(&self.standard.display().replace(',', "."));
        let display_width = bounds.width() - 20.0;
        let display_height = (keypad_top - memory_height - display_top - 1.0).max(25.0);
        let display_size = (display_width / (display.chars().count().max(1) as f32 * 0.56))
            .clamp(17.0, if self.pinned { 31.0 } else { 46.0 });
        let display_box = rect(lhs + 3.0, display_top - 5.0, display_width, display_height);
        label(
            ui,
            display_box,
            &display,
            semibold(display_size),
            palette.ink,
            Align2::RIGHT_CENTER,
        );

        if !self.pinned {
            let width = (bounds.width() - 8.0) / 6.0;
            let memory = [
                ("\u{f754}", Action::MemoryClear, "Clear memory"),
                ("\u{f755}", Action::MemoryRecall, "Recall memory"),
                ("\u{f757}", Action::MemoryAdd, "Add to memory"),
                ("\u{f758}", Action::MemorySubtract, "Subtract from memory"),
                ("\u{f756}", Action::MemoryStore, "Store in memory"),
            ];
            let has_memory = self.standard.memory.is_some();
            for (i, (text, action, hint)) in memory.into_iter().enumerate() {
                let enabled = i >= 2 || has_memory;
                if control(
                    ui,
                    rect(lhs + i as f32 * width, keypad_top - 32.0, width, 31.0),
                    glyph(text, hint, 16.0),
                    if enabled { Tone::Clear } else { Tone::Disabled },
                    palette,
                ) {
                    self.standard.press(action);
                }
            }
            if control(
                ui,
                rect(lhs + 5.0 * width, keypad_top - 32.0, width, 31.0),
                glyph("\u{e61d}", "Memory", 16.0),
                if has_memory {
                    Tone::Clear
                } else {
                    Tone::Disabled
                },
                palette,
            ) {
                self.toggle_panel(Panel::Memory);
            }
        }

        if panel_open {
            return;
        }
        let width = (bounds.width() - 8.0 - gap * 3.0) / 4.0;
        let height = (bounds.bottom() - 4.0 - keypad_top - gap * 5.0) / 6.0;
        for (i, (face, action, tone)) in keypad().into_iter().enumerate() {
            let x = lhs + (i % 4) as f32 * (width + gap);
            let y = keypad_top + (i / 4) as f32 * (height + gap);
            if control(ui, rect(x, y, width, height), face, tone, palette) {
                self.standard.press(action);
            }
        }
    }

    fn panel(&mut self, ui: &mut Ui, area: Rect, palette: Palette, docked: bool) {
        let Some(panel) = self.panel.or(docked.then_some(Panel::History)) else {
            return;
        };
        ui.painter()
            .rect_filled(area, 0.0, if docked { palette.bg } else { palette.layered });
        if docked {
            for (index, (name, view)) in [("History", Panel::History), ("Memory", Panel::Memory)]
                .into_iter()
                .enumerate()
            {
                let tab = rect(
                    area.left() + 4.0 + 85.0 * index as f32,
                    area.top() + 1.0,
                    80.0,
                    36.0,
                );
                if control(ui, tab, caption(name, name, 14.0), Tone::Clear, palette) {
                    self.panel = Some(view);
                }
                if panel == view {
                    ui.painter().line_segment(
                        [
                            Pos2::new(tab.left() + 23.0, tab.bottom() - 4.0),
                            Pos2::new(tab.right() - 23.0, tab.bottom() - 4.0),
                        ],
                        egui::Stroke::new(3.0_f32, palette.accent),
                    );
                }
            }
        }
        let list_top = area.top() + if docked { 46.0 } else { 10.0 };
        let list_rect = Rect::from_min_max(
            Pos2::new(area.left() + 6.0, list_top),
            Pos2::new(area.right() - 6.0, (area.bottom() - 49.0).max(list_top)),
        );
        let mut selected = None;
        ui.scope_builder(
            egui::UiBuilder::new()
                .id_salt(("items", panel == Panel::History))
                .max_rect(list_rect),
            |ui| {
                ui.set_clip_rect(list_rect);
                egui::ScrollArea::vertical()
                    .max_height(list_rect.height())
                    .show(ui, |ui| {
                        ui.set_width(list_rect.width() - 12.0);
                        match panel {
                            Panel::History if self.standard.history.is_empty() => {
                                ui.label(tr("There's no history yet."));
                            }
                            Panel::Memory if self.standard.memory.is_none() => {
                                ui.label(tr("There's nothing saved in memory."));
                            }
                            Panel::History => {
                                for (index, item) in self.standard.history.iter().enumerate().rev()
                                {
                                    let title = format!(
                                        "{}\n{}",
                                        localized(&item.expression),
                                        localized(&calculator::format_number(&item.result))
                                    );
                                    if ui
                                        .add_sized(
                                            [ui.available_width(), 52.0],
                                            egui::Button::new(RichText::new(title).size(18.0))
                                                .frame(false),
                                        )
                                        .clicked()
                                    {
                                        selected = Some(index);
                                    }
                                }
                            }
                            Panel::Memory => {
                                for (index, item) in self.standard.memory_items().enumerate() {
                                    if ui
                                        .add_sized(
                                            [ui.available_width(), 43.0],
                                            egui::Button::new(
                                                RichText::new(localized(
                                                    &calculator::format_number(&item),
                                                ))
                                                .size(23.0),
                                            )
                                            .frame(false),
                                        )
                                        .clicked()
                                    {
                                        selected = Some(index);
                                    }
                                }
                            }
                        }
                    });
            },
        );
        if let Some(index) = selected {
            match panel {
                Panel::History => self.standard.recall_history(index),
                Panel::Memory => self.standard.recall_memory(index),
            }
            if !docked {
                self.panel = None;
            }
        }
        let clear_text = if panel == Panel::History {
            "Clear history"
        } else {
            "Clear memory"
        };
        if control(
            ui,
            rect(area.right() - 44.0, area.bottom() - 43.0, 39.0, 37.0),
            glyph("\u{e74d}", clear_text, 16.0),
            Tone::Clear,
            palette,
        ) {
            if panel == Panel::History {
                self.standard.history.clear();
            } else {
                self.standard.press(Action::MemoryClear);
            }
        }
    }

    fn menu(&mut self, ctx: &Context, bounds: Rect, palette: Palette) {
        if !self.menu {
            return;
        }
        let width = bounds.width().min(256.0);
        let max_height = bounds.height();
        egui::Area::new(Id::new("navigation"))
            .fade_in(false)
            .fixed_pos(bounds.min)
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                let area = Rect::from_min_size(ui.min_rect().min, Vec2::new(width, max_height));
                ui.allocate_rect(area, Sense::hover());
                ui.painter().rect_filled(area, 7.0, palette.layered);
                if control(
                    ui,
                    rect(area.left() + 3.0, area.top() + 5.0, 40.0, 40.0),
                    glyph(ICON_MENU, "Close navigation", 16.0),
                    Tone::Clear,
                    palette,
                ) {
                    self.menu = false;
                }
                let items_rect = Rect::from_min_max(
                    Pos2::new(area.left() + 4.0, area.top() + 48.0),
                    Pos2::new(area.right() - 1.0, area.bottom() - 54.0),
                );
                ui.scope_builder(egui::UiBuilder::new().max_rect(items_rect), |ui| {
                    ui.set_clip_rect(items_rect);
                    let mut out = egui::ScrollArea::vertical()
                        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                        .auto_shrink([false, false])
                        .max_height(items_rect.height())
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(tr("  Calculator"))
                                    .color(palette.secondary)
                                    .font(semibold(14.0)),
                            );
                            ui.add_space(5.0);
                            for (page, code) in [
                                (Page::Standard, "\u{e8ef}"),
                                (Page::Scientific, "\u{f196}"),
                                (Page::Graphing, "\u{f770}"),
                                (Page::Programmer, "\u{ecce}"),
                                (Page::Date, "\u{e787}"),
                            ] {
                                self.nav_entry(ui, page, code, palette);
                            }
                            ui.add_space(11.0);
                            ui.label(
                                RichText::new(tr("  Converter"))
                                    .color(palette.secondary)
                                    .font(semibold(14.0)),
                            );
                            ui.add_space(5.0);
                            for &kind in Converter::ALL {
                                self.nav_entry(ui, Page::Convert(kind), kind.icon(), palette);
                            }
                        });
                    let limit = (out.content_size.y - items_rect.height()).max(0.);
                    if limit > 0. {
                        let rail = rect(
                            area.right() - 12.,
                            items_rect.top(),
                            11.,
                            items_rect.height(),
                        );
                        let r = ui.interact(rail, out.id.with("scroll"), Sense::click_and_drag());
                        let wide = r.hovered() || r.is_pointer_button_down_on();
                        let track = rail.shrink2(Vec2::new(0., 24.));
                        let length =
                            (track.height() * items_rect.height() / out.content_size.y).max(20.);
                        let travel = track.height() - length;
                        let y = track.top() + travel * out.state.offset.y / limit;
                        let x = if wide {
                            area.right() - 7.
                        } else {
                            area.right() - 4.
                        };
                        let gray = if palette.bg.r() < 128 { 158 } else { 106 };
                        let ink = Color32::from_gray(gray);
                        let width = if wide { 6. } else { 2. };
                        ui.painter().rect_filled(
                            rect(x - width / 2., y, width, length),
                            width / 2.,
                            ink,
                        );
                        if wide {
                            for (cy, dir) in [(rail.top() + 16., -1.), (rail.bottom() - 16., 1.)] {
                                let tri = vec![
                                    Pos2::new(x - 4., cy - 2.5 * dir),
                                    Pos2::new(x + 4., cy - 2.5 * dir),
                                    Pos2::new(x, cy + 2.5 * dir),
                                ];
                                ui.painter().add(egui::Shape::convex_polygon(
                                    tri,
                                    ink,
                                    egui::Stroke::NONE,
                                ));
                            }
                        }
                        let mut delta = 0.;
                        if r.dragged() {
                            delta = r.drag_delta().y * limit / travel;
                        }
                        if r.clicked() {
                            if let Some(pos) = r.interact_pointer_pos() {
                                delta = if pos.y < track.top() {
                                    -40.
                                } else if pos.y > track.bottom() {
                                    40.
                                } else if pos.y < y {
                                    -items_rect.height()
                                } else if pos.y > y + length {
                                    items_rect.height()
                                } else {
                                    0.
                                };
                            }
                        }
                        if delta != 0. {
                            out.state.offset.y = (out.state.offset.y + delta).clamp(0., limit);
                            out.state.store(ctx, out.id);
                            ctx.request_repaint();
                        }
                    }
                });
                ui.painter().hline(
                    area.x_range(),
                    area.bottom() - 54.,
                    egui::Stroke::new(
                        1_f32,
                        Color32::from_gray(if palette.bg.r() < 128 { 62 } else { 212 }),
                    ),
                );
                let settings = rect(area.left() + 4.0, area.bottom() - 43.0, width - 8.0, 39.0);
                if control(
                    ui,
                    settings,
                    nav_face("Settings", "\u{e713}"),
                    Tone::Clear,
                    palette,
                ) {
                    self.change_page(Page::Settings);
                }
            });
        if ctx.input(|i| {
            i.pointer.any_pressed()
                && i.pointer
                    .interact_pos()
                    .is_some_and(|pos| pos.x > bounds.left() + width)
        }) {
            self.menu = false;
        }
    }

    fn nav_entry(&mut self, ui: &mut Ui, page: Page, code: &str, palette: Palette) {
        let size = Vec2::new(ui.available_width() - 8., 37.0);
        let (bounds, _) = ui.allocate_exact_size(size, Sense::hover());
        let selected = self.page == page;
        if control(
            ui,
            bounds,
            nav_face(page.title(), code),
            if selected { Tone::Number } else { Tone::Clear },
            palette,
        ) {
            self.change_page(page);
        }
        if selected {
            ui.painter().rect_filled(
                rect(bounds.left() + 2.0, bounds.center().y - 8.0, 3.0, 16.0),
                2.0,
                palette.accent,
            );
        }
    }

    fn settings(&mut self, ui: &mut Ui) {
        let p = Palette::new(self.theme_is_dark(ui.ctx()));
        ui.visuals_mut().override_text_color = Some(p.ink);
        ui.add_space(10.);
        let heading = |ui: &mut Ui, name: &str| {
            ui.label(RichText::new(tr(name)).font(semibold(14.)));
            ui.add_space(5.);
        };
        let card =
            |ui: &mut Ui, title: &str, detail: &str, version: Option<&str>, open: &mut bool| {
                let (r, resp) = ui.allocate_exact_size(
                    Vec2::new(
                        ui.available_width(),
                        if version.is_some() { 94. } else { 68. },
                    ),
                    Sense::click(),
                );
                ui.painter()
                    .rect_filled(r, 4., if resp.hovered() { p.button } else { p.layered });
                label(
                    ui,
                    rect(r.left() + 16., r.top() + 17., r.width() - 52., 21.),
                    title,
                    font(14.),
                    p.ink,
                    Align2::LEFT_CENTER,
                );
                label(
                    ui,
                    rect(r.left() + 16., r.top() + 35., r.width() - 36., 19.),
                    detail,
                    font(12.),
                    p.secondary,
                    Align2::LEFT_CENTER,
                );
                if let Some(version) = version {
                    label(
                        ui,
                        rect(r.left() + 16., r.top() + 57., r.width() - 32., 22.),
                        version,
                        font(14.),
                        p.secondary,
                        Align2::LEFT_CENTER,
                    );
                }
                ui.painter().text(
                    r.right_center() - Vec2::new(23., 0.),
                    Align2::CENTER_CENTER,
                    if *open { "\u{e70e}" } else { "\u{e70d}" },
                    icon_font(12.),
                    p.ink,
                );
                if resp.clicked() {
                    *open = !*open;
                }
            };
        heading(ui, "Appearance");
        card(
            ui,
            tr("App theme"),
            if russian() {
                "Выберите тему приложения"
            } else {
                "Select which app theme to display"
            },
            None,
            &mut self.theme_open,
        );
        let old_theme = self.theme;
        if self.theme_open {
            ui.radio_value(&mut self.theme, Theme::Light, tr("Light"));
            ui.radio_value(&mut self.theme, Theme::Dark, tr("Dark"));
            ui.radio_value(&mut self.theme, Theme::System, tr("Use system setting"));
        }
        if old_theme != self.theme {
            self.theme_error = locale::theme_path().is_none_or(|path| {
                std::fs::create_dir_all(path.parent().unwrap())
                    .and_then(|_| {
                        std::fs::write(
                            path,
                            match self.theme {
                                Theme::Light => "light",
                                Theme::Dark => "dark",
                                Theme::System => "system",
                            },
                        )
                    })
                    .is_err()
            });
        }
        if self.theme_error {
            ui.label(if russian() {
                "Не удалось сохранить тему"
            } else {
                "Could not save the theme"
            });
        }
        ui.add_space(33.);
        heading(ui, "About");
        card(
            ui,
            tr("Calculator"),
            if russian() {
                "Ресурсы интерфейса © Microsoft."
            } else {
                "UI assets © Microsoft Corporation."
            },
            Some(concat!(env!("CARGO_PKG_VERSION"), " · Rust")),
            &mut self.about_open,
        );
        if self.about_open {
            ui.hyperlink_to(
                tr("Open-source reference"),
                "https://github.com/microsoft/calculator",
            );
            ui.collapsing(tr("Microsoft Calculator license"), |ui| {
                ui.label(include_str!("../../licenses/LICENSE-MICROSOFT-CALCULATOR"));
                ui.label(include_str!(
                    "../../licenses/NOTICE-MICROSOFT-CALCULATOR.txt"
                ));
            });
        }
        ui.add_space(17.);
        let link = if ui.visuals().dark_mode {
            Color32::from_rgb(153, 235, 255)
        } else {
            Color32::from_rgb(0, 94, 168)
        };
        ui.hyperlink_to(
            RichText::new(if russian() {
                "Отправить отзыв"
            } else {
                "Send feedback"
            })
            .font(font(14.))
            .color(link),
            "https://github.com/wBaob/rust-expression-calculator/issues/new",
        );
        ui.add_space(20.);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            let contribution = if russian() {
                "Узнайте, как принять участие в разработке калькулятора на Rust, на "
            } else {
                "To learn how you can contribute to Windows Calculator, check out the project on "
            };
            ui.label(RichText::new(contribution).font(font(14.)));
            ui.hyperlink_to(
                RichText::new("GitHub").font(font(14.)).color(link),
                "https://github.com/wBaob/rust-expression-calculator",
            );
            ui.label(".");
        });
    }
}

impl App {
    fn title_bar(&mut self, ui: &mut Ui, area: Rect, p: Palette) {
        let ctx = ui.ctx().clone();
        let w = area.width();
        let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        let offset = if self.page == Page::Settings {
            if control(
                ui,
                rect(3., 1., 40., 31.),
                glyph("\u{e72b}", "Back", 14.),
                Tone::Clear,
                p,
            ) {
                self.change_page(self.previous_page);
            }
            32.
        } else {
            0.
        };
        let icon = self.title_icon.get_or_insert_with(|| {
            let img = app_icon(16).into_rgba8();
            ctx.load_texture(
                "app icon",
                egui::ColorImage::from_rgba_unmultiplied([16, 16], &img),
                Default::default(),
            )
        });
        ui.painter().image(
            icon.id(),
            rect(19. + offset, 9., 16., 16.),
            rect(0., 0., 1., 1.),
            Color32::WHITE,
        );
        label(
            ui,
            rect(49. + offset, 1., w - 186. - offset, 32.),
            if offset > 0. && w < 350. {
                if russian() {
                    "Калькул…"
                } else {
                    "Calculat..."
                }
            } else {
                "Calculator"
            },
            font(12.),
            p.ink,
            Align2::LEFT_CENTER,
        );
        let drag = ui.interact(
            rect(offset * 1.4, 0., w - 138. - offset * 1.4, 32.),
            Id::new("caption"),
            Sense::click_and_drag(),
        );
        if drag.double_clicked() {
            ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
        } else if drag.drag_started() {
            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
        }
        for (i, (symbol, cmd)) in [
            ("\u{e921}", ViewportCommand::Minimized(true)),
            (
                if maximized { "\u{e923}" } else { "\u{e922}" },
                ViewportCommand::Maximized(!maximized),
            ),
            ("\u{e8bb}", ViewportCommand::Close),
        ]
        .into_iter()
        .enumerate()
        {
            let b = rect(w - 137. + 46. * i as f32, 1., 46., 32.);
            let r = ui.interact(b, Id::new(("window", i)), Sense::click());
            let close = i == 2 && r.hovered();
            if r.hovered() {
                ui.painter().rect_filled(
                    b,
                    0.,
                    if close {
                        Color32::from_rgb(196, 43, 28)
                    } else {
                        p.motion
                    },
                );
            }
            ui.painter().text(
                b.center(),
                Align2::CENTER_CENTER,
                symbol,
                icon_font(10.),
                if close { Color32::WHITE } else { p.ink },
            );
            if r.clicked() {
                ctx.send_viewport_cmd(cmd);
            }
        }
        if !maximized {
            use egui::ResizeDirection::*;
            let h = area.height();
            for (dir, b) in [
                (North, rect(5., 0., w - 10., 4.)),
                (South, rect(5., h - 4., w - 10., 4.)),
                (West, rect(0., 5., 4., h - 10.)),
                (East, rect(w - 4., 5., 4., h - 10.)),
                (NorthWest, rect(0., 0., 5., 5.)),
                (NorthEast, rect(w - 5., 0., 5., 5.)),
                (SouthWest, rect(0., h - 5., 5., 5.)),
                (SouthEast, rect(w - 5., h - 5., 5., 5.)),
            ] {
                let r = ui
                    .interact(b, Id::new(("resize", dir as u8)), Sense::drag())
                    .on_hover_cursor(match dir {
                        North | South => egui::CursorIcon::ResizeVertical,
                        West | East => egui::CursorIcon::ResizeHorizontal,
                        NorthWest | SouthEast => egui::CursorIcon::ResizeNwSe,
                        _ => egui::CursorIcon::ResizeNeSw,
                    });
                if r.drag_started() {
                    ctx.send_viewport_cmd(ViewportCommand::BeginResize(dir));
                }
            }
        }
    }

    fn render(&mut self, ctx: &Context) {
        Language::System.activate();
        let dark = self.theme_is_dark(ctx);
        if self.applied_theme != Some(dark) {
            self.applied_theme = Some(dark);
            ctx.set_visuals(if dark {
                egui::Visuals::dark()
            } else {
                egui::Visuals::light()
            });
            ctx.send_viewport_cmd(ViewportCommand::SetTheme(if dark {
                egui::SystemTheme::Dark
            } else {
                egui::SystemTheme::Light
            }));
        }
        let palette = Palette::new(dark);
        self.keyboard(ctx);
        if matches!(self.page, Page::Convert(_)) && !self.converter_font_loaded {
            self.converter_font_loaded = true;
            load_converter_font(ctx);
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(palette.bg))
            .show(ctx, |ui| {
                let mut bounds = ui.max_rect();
                {
                    self.title_bar(ui, bounds, palette);
                    bounds.min.y += 32.0;
                }
                let docked = self.page == Page::Standard && bounds.width() >= 620.0 && !self.pinned;
                ui.spacing_mut().item_spacing = Vec2::new(4.0, 3.0);
                if self.page == Page::Standard {
                    let split = if docked {
                        bounds.right() - (bounds.width() * 0.35).max(250.0)
                    } else {
                        bounds.right()
                    };
                    let calc = Rect::from_min_max(bounds.min, Pos2::new(split, bounds.bottom()));
                    self.standard(ui, calc, palette, self.panel.is_some() && !docked);
                    if docked {
                        self.panel(
                            ui,
                            Rect::from_min_max(Pos2::new(split, bounds.top() + 5.0), bounds.max),
                            palette,
                            true,
                        );
                    } else if self.panel.is_some() {
                        self.panel(
                            ui,
                            Rect::from_min_max(
                                Pos2::new(bounds.left(), bounds.top() + bounds.height() * 0.363),
                                bounds.max,
                            ),
                            palette,
                            false,
                        );
                    }
                    self.header(ui, calc, palette, docked);
                } else {
                    let content = bounds.shrink2(Vec2::new(
                        if self.page == Page::Graphing { 0. } else { 4. },
                        0.0,
                    ));
                    let content = Rect::from_min_max(
                        Pos2::new(content.left(), bounds.top() + 52.0),
                        content.max,
                    );
                    ui.scope_builder(egui::UiBuilder::new().max_rect(content), |ui| {
                        if self.page == Page::Settings {
                            let inner = content.shrink2(Vec2::new(20., 0.));
                            ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
                                egui::ScrollArea::vertical().show(ui, |ui| self.settings(ui));
                            });
                        } else {
                            ui.style_mut().override_font_id = Some(font(14.));
                            ui.visuals_mut().override_text_color = Some(palette.ink);
                            ui.visuals_mut().button_frame = false;
                            self.modes.show(self.page, ui, palette);
                        }
                    });
                    self.header(ui, bounds, palette, false);
                }
                self.menu(ctx, bounds, palette);
            });
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.render(ctx);
    }
}

fn text_key(text: &str) -> Option<Action> {
    use Action::*;
    Some(match text {
        "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" => {
            Digit(text.as_bytes()[0] as char)
        }
        "." | "," => Decimal,
        "+" => Binary(Operator::Add),
        "-" | "−" => Binary(Operator::Subtract),
        "*" | "×" => Binary(Operator::Multiply),
        "/" | "÷" => Binary(Operator::Divide),
        "%" => Percent,
        "=" => Equals,
        "@" => Root,
        _ => return None,
    })
}

fn keypad() -> [(Face<'static>, Action, Tone); 24] {
    use Action::*;
    use Tone::{Accent, Fill, Number};
    [
        (glyph("\u{e94c}", "Percent", 14.0), Percent, Fill),
        (caption("CE", "Clear entry", 14.0), ClearEntry, Fill),
        (caption("C", "Clear", 14.0), Clear, Fill),
        (glyph("\u{e94f}", "Backspace", 14.0), Backspace, Fill),
        (glyph("\u{f7c9}", "Reciprocal", 14.0), Inverse, Fill),
        (glyph("\u{f7c8}", "Square", 14.0), Square, Fill),
        (glyph("\u{f899}", "Square root", 14.0), Root, Fill),
        (
            glyph("\u{e94a}", "Divide", 16.0),
            Binary(Operator::Divide),
            Fill,
        ),
        (caption("7", "7", 18.0), Digit('7'), Number),
        (caption("8", "8", 18.0), Digit('8'), Number),
        (caption("9", "9", 18.0), Digit('9'), Number),
        (
            glyph("\u{e947}", "Multiply", 16.0),
            Binary(Operator::Multiply),
            Fill,
        ),
        (caption("4", "4", 18.0), Digit('4'), Number),
        (caption("5", "5", 18.0), Digit('5'), Number),
        (caption("6", "6", 18.0), Digit('6'), Number),
        (
            glyph("\u{e949}", "Subtract", 16.0),
            Binary(Operator::Subtract),
            Fill,
        ),
        (caption("1", "1", 18.0), Digit('1'), Number),
        (caption("2", "2", 18.0), Digit('2'), Number),
        (caption("3", "3", 18.0), Digit('3'), Number),
        (glyph("\u{e948}", "Add", 16.0), Binary(Operator::Add), Fill),
        (glyph("\u{f898}", "Change sign", 14.0), Negate, Number),
        (caption("0", "0", 18.0), Digit('0'), Number),
        (caption(".", "Decimal separator", 18.0), Decimal, Number),
        (glyph("\u{e94e}", "Equals", 14.0), Equals, Accent),
    ]
}

#[derive(Clone, Copy)]
enum Tone {
    Clear,
    Fill,
    Number,
    Accent,
    Disabled,
}

struct Face<'a> {
    text: &'a str,
    name: &'a str,
    size: f32,
    icon: bool,
    leading_icon: Option<&'a str>,
}

fn caption<'a>(text: &'a str, name: &'a str, size: f32) -> Face<'a> {
    Face {
        text,
        name,
        size,
        icon: false,
        leading_icon: None,
    }
}

fn glyph<'a>(text: &'a str, name: &'a str, size: f32) -> Face<'a> {
    Face {
        icon: true,
        ..caption(text, name, size)
    }
}

fn nav_face<'a>(text: &'a str, symbol: &'a str) -> Face<'a> {
    Face {
        leading_icon: Some(symbol),
        ..caption(text, text, 14.0)
    }
}

fn control(ui: &mut Ui, bounds: Rect, face: Face<'_>, tone: Tone, palette: Palette) -> bool {
    let face = Face {
        text: tr(face.text),
        name: tr(face.name),
        ..face
    };
    let enabled = !matches!(tone, Tone::Disabled);
    let id = ui.make_persistent_id((face.name, bounds.min.x.to_bits(), bounds.min.y.to_bits()));
    let response = ui.interact(
        bounds,
        id,
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, enabled, face.name));
    if ui.is_rect_visible(bounds) {
        let fill = match (tone, response.hovered() || response.has_focus()) {
            (Tone::Accent, true) => palette.accent_hover,
            (Tone::Accent, false) => palette.accent,
            (Tone::Disabled, _) | (Tone::Clear, false) => Color32::TRANSPARENT,
            (_, true) => palette.motion,
            (Tone::Number, false) => palette.number,
            (Tone::Fill, false) => palette.button,
        };
        let border = if matches!(tone, Tone::Number | Tone::Fill) {
            egui::Stroke::new(1.0_f32, palette.border)
        } else {
            egui::Stroke::NONE
        };
        ui.painter()
            .rect(bounds, 4.0, fill, border, egui::StrokeKind::Inside);
        let color = match tone {
            Tone::Accent => palette.on_accent,
            Tone::Disabled => palette.muted,
            _ => palette.ink,
        };
        if let Some(icon) = face.leading_icon {
            ui.painter().text(
                bounds.left_center() + Vec2::new(20.0, 0.0),
                Align2::CENTER_CENTER,
                icon,
                icon_font(16.0),
                color,
            );
            ui.painter().text(
                bounds.left_center() + Vec2::new(45.0, 0.0),
                Align2::LEFT_CENTER,
                face.text,
                font(face.size),
                color,
            );
        } else {
            ui.painter().text(
                bounds.center()
                    + Vec2::new(
                        0.0,
                        if face.size == 18.0 || matches!(tone, Tone::Fill) && face.icon {
                            1.0
                        } else {
                            0.0
                        },
                    ),
                Align2::CENTER_CENTER,
                face.text,
                if face.icon {
                    icon_font(face.size)
                } else {
                    font(if face.text.chars().count() > 5 {
                        face.size
                            .min(bounds.width() / (face.text.chars().count() as f32 * 0.6))
                    } else {
                        face.size
                    })
                },
                color,
            );
        }
        if response.has_focus() && !response.hovered() {
            ui.painter().rect_stroke(
                bounds.shrink(2.0),
                4.0,
                egui::Stroke::new(1.0_f32, palette.secondary),
                egui::StrokeKind::Inside,
            );
        }
    }
    let activated = response.clicked();
    if face.name != face.text && enabled {
        response.on_hover_text(face.name);
    }
    #[cfg(test)]
    if enabled && ui.is_rect_visible(bounds) {
        desktop_tests::CONTROLS
            .with_borrow_mut(|v| v.push((face.name.to_owned(), bounds.center(), activated)));
    }
    enabled && activated
}

fn label(ui: &mut Ui, bounds: Rect, text: &str, font: FontId, color: Color32, align: Align2) {
    let text = tr(text);
    let response = ui.interact(
        bounds,
        ui.id()
            .with((bounds.min.x.to_bits(), bounds.min.y.to_bits(), "label")),
        Sense::hover(),
    );
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, text));
    ui.painter()
        .with_clip_rect(bounds)
        .text(align.pos_in_rect(&bounds), align, text, font, color);
}

fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
    Rect::from_min_size(Pos2::new(x, y), Vec2::new(width.max(0.0), height.max(0.0)))
}

fn localized(value: &str) -> String {
    decimal(&value.replace(',', "."))
}

fn group_number(value: &str) -> String {
    let (sign, unsigned) = value
        .strip_prefix('−')
        .map_or(("", value), |value| ("−", value));
    let integer_end = unsigned.find('.').unwrap_or(unsigned.len());
    let (integer, decimal) = unsigned.split_at(integer_end);
    if integer.len() <= 3 || !integer.bytes().all(|byte| byte.is_ascii_digit()) {
        return locale::decimal(tr(value));
    }
    let mut display = sign.to_owned();
    for (index, digit) in integer.chars().enumerate() {
        if index != 0 && (integer.len() - index) % 3 == 0 {
            display.push(if russian() { '\u{a0}' } else { ',' });
        }
        display.push(digit);
    }
    display.push_str(&locale::decimal(decimal));
    display
}

fn font(points: f32) -> FontId {
    FontId::proportional(points)
}
fn semibold(points: f32) -> FontId {
    FontId::new(points, FontFamily::Name("Segoe Semibold".into()))
}
fn icon_font(points: f32) -> FontId {
    FontId::new(points, FontFamily::Name("Calculator Icons".into()))
}

fn configure_fonts(ctx: &Context) {
    // Rasterize glyphs as the active view requests them.
    ctx.options_mut(|options| options.preload_font_glyphs = false);
    let mut fonts = FontDefinitions::default();
    let fallback = fonts.families[&FontFamily::Proportional].clone();
    fonts.font_data.insert(
        "calculator-icons".into(),
        Arc::new(FontData::from_static(include_bytes!(
            "assets/calculator-icons.ttf"
        ))),
    );
    let system_root = std::env::var_os("WINDIR").map(std::path::PathBuf::from);
    if let Some(root) = system_root {
        for (filename, label) in [
            ("segoeui.ttf", "segoe-ui"),
            ("seguisb.ttf", "segoe-semibold"),
            ("SegoeIcons.ttf", "segoe-icons"),
        ] {
            if let Ok(data) = std::fs::read(root.join("Fonts").join(filename)) {
                fonts
                    .font_data
                    .insert(label.into(), Arc::new(FontData::from_owned(data)));
            }
        }
    }
    let family = |first: &str| {
        let mut faces = fallback.clone();
        if fonts.font_data.contains_key(first) {
            faces.insert(0, first.to_owned());
        }
        faces
    };
    let mut proportional = family("segoe-ui");
    let light = fallback.clone();
    fonts
        .families
        .insert(FontFamily::Name("Light".into()), light);
    let bold = family("segoe-semibold");
    let mut icons = vec!["calculator-icons".to_owned()];
    if fonts.font_data.contains_key("segoe-icons") {
        icons.push("segoe-icons".to_owned());
    }
    proportional.extend(icons.iter().cloned());
    fonts
        .families
        .insert(FontFamily::Proportional, proportional);
    fonts
        .families
        .insert(FontFamily::Name("Segoe Semibold".into()), bold);
    fonts
        .families
        .insert(FontFamily::Name("Calculator Icons".into()), icons);
    ctx.set_fonts(fonts);
}

// The light face is used exclusively by converter amounts.
fn load_converter_font(ctx: &Context) {
    use egui::epaint::text::{FontInsert, FontPriority, InsertFontFamily};
    let path = std::env::var_os("WINDIR")
        .map(std::path::PathBuf::from)
        .map(|root| root.join("Fonts").join("segoeuil.ttf"));
    if let Some(data) = path.and_then(|path| std::fs::read(path).ok()) {
        ctx.add_font(FontInsert::new(
            "segoe-light",
            FontData::from_owned(data),
            vec![InsertFontFamily {
                family: FontFamily::Name("Light".into()),
                priority: FontPriority::Highest,
            }],
        ));
        // The added font is active at the start of the next egui pass.
        ctx.request_discard("load converter font");
    }
}

#[cfg(windows)]
fn installed_icon(size: u32) -> Option<image::DynamicImage> {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetPackagesByPackageFamily(
            family: *const u16,
            count: *mut u32,
            names: *mut *mut u16,
            len: *mut u32,
            buf: *mut u16,
        ) -> u32;
        fn GetPackagePathByFullName(name: *const u16, len: *mut u32, path: *mut u16) -> u32;
    }
    let family: Vec<_> = "Microsoft.WindowsCalculator_8wekyb3d8bbwe\0"
        .encode_utf16()
        .collect();
    let mut names = [std::ptr::null_mut(); 16];
    let mut buf = [0u16; 4096];
    let mut count = names.len() as u32;
    let mut len = buf.len() as u32;
    // The returned names point into buf, which stays alive through the path lookup.
    if unsafe {
        GetPackagesByPackageFamily(
            family.as_ptr(),
            &mut count,
            names.as_mut_ptr(),
            &mut len,
            buf.as_mut_ptr(),
        )
    } != 0
    {
        return None;
    }
    for name in names.into_iter().take(count as usize) {
        let mut path = [0u16; 1024];
        let mut len = path.len() as u32;
        if unsafe { GetPackagePathByFullName(name, &mut len, path.as_mut_ptr()) } == 0 {
            let root = String::from_utf16_lossy(&path[..len as usize - 1]);
            let file =
                format!("{root}/Assets/CalculatorAppList.targetsize-{size}_altform-unplated.png");
            if let Ok(img) = image::open(file) {
                if img.width() == size && img.height() == size {
                    return Some(img);
                }
            }
        }
    }
    None
}

fn app_icon(size: u32) -> image::DynamicImage {
    #[cfg(windows)]
    if let Some(icon) = installed_icon(size) {
        return icon;
    }
    let fallback: &[u8] = if size == 16 {
        include_bytes!("assets/icon16.png")
    } else {
        include_bytes!("assets/icon32.png")
    };
    image::load_from_memory(fallback).unwrap()
}

fn main() -> eframe::Result {
    Language::System.activate();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_decorations(false)
            .with_title(tr("Calculator"))
            .with_inner_size(INIT_SIZE)
            .with_min_inner_size(INIT_SIZE)
            .with_icon(egui::IconData {
                rgba: app_icon(32).into_rgba8().into_raw(),
                width: 32,
                height: 32,
            }),
        ..Default::default()
    };
    eframe::run_native(
        "Calculator",
        options,
        Box::new(move |creation| {
            #[cfg(windows)]
            {
                use raw_window_handle::{HasWindowHandle, RawWindowHandle};
                #[link(name = "dwmapi.dll", kind = "raw-dylib")]
                extern "system" {
                    fn DwmSetWindowAttribute(
                        hwnd: isize,
                        attribute: u32,
                        data: *const u32,
                        size: u32,
                    ) -> i32;
                }
                if let Ok(handle) = creation.window_handle() {
                    if let RawWindowHandle::Win32(win) = handle.as_raw() {
                        // DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND.
                        unsafe {
                            DwmSetWindowAttribute(win.hwnd.get(), 33, &2, 4);
                        }
                    }
                }
            }
            configure_fonts(&creation.egui_ctx);
            Ok(Box::new(App {
                page: Page::Standard,
                theme: match locale::theme_path()
                    .and_then(|p| std::fs::read_to_string(p).ok())
                    .as_deref()
                {
                    Some("dark") => Theme::Dark,
                    Some("light") => Theme::Light,
                    _ => Theme::System,
                },
                ..Default::default()
            }))
        }),
    )
}

#[cfg(test)]
mod desktop_tests {
    use super::*;

    fn frame(ctx: &Context, app: &mut App, events: Vec<Event>) -> egui::FullOutput {
        ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, INIT_SIZE)),
                events,
                ..Default::default()
            },
            |ctx| app.render(ctx),
        )
    }

    #[test]
    fn converter_font_loads_only_when_needed() {
        let ctx = Context::default();
        configure_fonts(&ctx);
        let mut app = App::default();
        frame(&ctx, &mut app, vec![]);
        assert!(!app.converter_font_loaded);
        let glyph_widths = || {
            ctx.fonts(|fonts| {
                let font = FontId::new(32., FontFamily::Name("Light".into()));
                ['0', 'M', 'W'].map(|ch| fonts.glyph_width(&font, ch))
            })
        };
        let fallback_widths = glyph_widths();
        let has_font = std::env::var_os("WINDIR")
            .map(std::path::PathBuf::from)
            .is_some_and(|root| root.join("Fonts").join("segoeuil.ttf").is_file());
        app.change_page(Page::Convert(Converter::Length));
        frame(&ctx, &mut app, vec![]);
        frame(&ctx, &mut app, vec![]);
        assert!(app.converter_font_loaded);
        if has_font {
            assert_ne!(fallback_widths, glyph_widths());
        }
    }

    #[test]
    fn standard_window_responds_to_its_keypad_at_the_reference_size() {
        let ctx = Context::default();
        configure_fonts(&ctx);
        let mut app = App::default();
        frame(&ctx, &mut app, vec![]);
        for (x, y) in [
            (121.0, 424.0),
            (277.0, 424.0),
            (199.0, 424.0),
            (277.0, 472.0),
        ] {
            let pos = Pos2::new(x, y);
            for pressed in [true, false] {
                frame(
                    &ctx,
                    &mut app,
                    vec![
                        Event::PointerMoved(pos),
                        Event::PointerButton {
                            pos,
                            button: egui::PointerButton::Primary,
                            pressed,
                            modifiers: Modifiers::NONE,
                        },
                    ],
                );
            }
        }
        assert_eq!(app.standard.display(), "5");
        assert_eq!(app.standard.equation(), "2 + 3 =");
    }

    #[test]
    fn renders_calculator_modes_and_unit_categories() {
        let ctx = Context::default();
        configure_fonts(&ctx);
        let mut app = App::default();
        let pages = [
            Page::Standard,
            Page::Scientific,
            Page::Graphing,
            Page::Programmer,
            Page::Date,
            Page::Settings,
        ];
        for page in pages
            .into_iter()
            .chain(Converter::ALL[1..].iter().copied().map(Page::Convert))
        {
            app.change_page(page);
            assert!(
                !frame(&ctx, &mut app, vec![]).shapes.is_empty(),
                "{}",
                page.title()
            );
        }
    }

    thread_local! {
        pub(super) static CONTROLS:std::cell::RefCell<Vec<(String,Pos2,bool)>>=const{std::cell::RefCell::new(Vec::new())};
    }
    fn click(ctx: &Context, app: &mut App, pos: Pos2) {
        for pressed in [true, false] {
            CONTROLS.with_borrow_mut(Vec::clear);
            frame(
                ctx,
                app,
                vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    },
                ],
            );
        }
    }
    #[test]
    fn click_every_enabled_key_at_minimum_size() {
        let ctx = Context::default();
        configure_fonts(&ctx);
        let mut total = 0;
        for (page, setup) in [
            (Page::Standard, None),
            (Page::Scientific, None),
            (Page::Scientific, Some((34., 276.))),
            (Page::Programmer, None),
            (Page::Programmer, Some((25., 151.))),
            (Page::Programmer, Some((82., 245.))),
            (Page::Graphing, None),
            (Page::Graphing, Some((292., 55.))),
            (Page::Graphing, Some((34., 275.))),
        ]
        .into_iter()
        .chain(
            Converter::ALL
                .iter()
                .copied()
                .map(|c| (Page::Convert(c), None)),
        ) {
            let prepare = || {
                let mut app = App::default();
                app.change_page(page);
                app.modes.prepare_audit();
                app.standard.press(Action::MemoryStore);
                frame(&ctx, &mut app, vec![]);
                if let Some((x, y)) = setup {
                    if page == Page::Graphing && y > 100. {
                        click(&ctx, &mut app, Pos2::new(292., 55.));
                        frame(&ctx, &mut app, vec![]);
                    }
                    click(&ctx, &mut app, Pos2::new(x, y));
                }
                CONTROLS.with_borrow_mut(Vec::clear);
                frame(&ctx, &mut app, vec![]);
                app
            };
            let _ = prepare();
            let targets = CONTROLS.with_borrow(Clone::clone);
            assert!(targets.len() > 5);
            println!(
                "hit targets {} {:?}: {}",
                page.title(),
                setup,
                targets.len()
            );
            for (name, pos, _) in targets {
                let mut app = prepare();
                click(&ctx, &mut app, pos);
                CONTROLS.with_borrow(|v| {
                    assert!(
                        v.iter().any(|(n, p, a)| *a && n == &name && *p == pos),
                        "{} {name} {pos:?}",
                        page.title()
                    )
                });
                frame(&ctx, &mut app, vec![]);
                total += 1;
            }
        }
        println!("clicks={total}");
    }
}
