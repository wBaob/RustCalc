//! The window: title bar, navigation, Standard, the history and memory
//! panels, and Settings. Other pages draw themselves in `modes`.

use crate::fonts::load_converter_font;
use crate::locale::{Language, decimal, russian, tr};
use crate::modes::{Converter, Modes};
use crate::platform::app_icon;
use crate::widgets::*;
use eframe::egui::{
    self, Align2, Color32, Context, Event, Id, Key, Modifiers, Pos2, Rect, RichText, Sense, Ui,
    Vec2, ViewportCommand,
};
use rustcalc::standard::{Action, Calculator, Operator};

pub(crate) const ICON_MENU: &str = "\u{e700}";
pub(crate) const ICON_HISTORY: &str = "\u{e81c}";
pub(crate) const ICON_COMPACT: &str = "\u{ee49}";
pub(crate) const INIT_SIZE: Vec2 = Vec2::new(320.0, 500.0);
/// The widest glyph atlas egui may make. See `raw_input_hook`.
const FONT_ATLAS_SIDE: usize = 2048;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Page {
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
    /// The name under which the saved state remembers the page.
    fn key(self) -> &'static str {
        match self {
            Self::Convert(kind) => kind.title(),
            Self::Settings => Self::Standard.title(),
            page => page.title(),
        }
    }

    fn from_key(key: &str) -> Self {
        [
            Self::Scientific,
            Self::Graphing,
            Self::Programmer,
            Self::Date,
        ]
        .into_iter()
        .chain(Converter::ALL.iter().map(|&kind| Self::Convert(kind)))
        .find(|page| page.key() == key)
        .unwrap_or_default()
    }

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
pub(crate) enum Theme {
    Light,
    Dark,
    #[default]
    System,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Panel {
    History,
    Memory,
}

#[derive(Default)]
pub(crate) struct App {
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
    /// The window's size when it was last neither pinned nor maximized.
    window: Option<Vec2>,
    /// Where the window was when it was last neither pinned nor maximized.
    position: Option<Pos2>,
    /// Where the scroll bar of the navigation menu moved its list to.
    menu_scroll: Option<f32>,
    /// Whether the window had the keyboard in the last frame.
    focused: bool,
}

impl App {
    /// The app as `state` saved it.
    fn restored(saved: &crate::state::Saved) -> Self {
        let mut app = Self {
            theme: match saved.theme.trim() {
                "dark" => Theme::Dark,
                "light" => Theme::Light,
                _ => Theme::System,
            },
            ..Default::default()
        };
        let number = |text: &String| text.parse::<bigdecimal::BigDecimal>().ok();
        app.standard.history = saved
            .standard_history
            .iter()
            .filter_map(|(expression, result)| {
                Some(rustcalc::standard::HistoryItem {
                    expression: expression.clone(),
                    result: number(result)?,
                })
            })
            .collect();
        let excess = app
            .standard
            .history
            .len()
            .saturating_sub(rustcalc::standard::HISTORY_LIMIT);
        app.standard.history.drain(..excess);
        app.standard
            .restore_memory(saved.standard_memory.iter().filter_map(number));
        app.modes.restore(saved);
        app.window = saved.window.map(|[width, height]| Vec2::new(width, height));
        app.position = saved.position.map(|[x, y]| Pos2::new(x, y));
        app.page = Page::from_key(&saved.page);
        app
    }

    fn saved(&self) -> crate::state::Saved {
        let mut saved = crate::state::Saved {
            theme: match self.theme {
                Theme::Light => "light",
                Theme::Dark => "dark",
                Theme::System => "system",
            }
            .into(),
            window: self.window.map(|size| [size.x, size.y]),
            position: self.position.map(|corner| [corner.x, corner.y]),
            page: if self.page == Page::Settings {
                self.previous_page.key().into()
            } else {
                self.page.key().into()
            },
            standard_history: self
                .standard
                .history
                .iter()
                .map(|item| (item.expression.clone(), item.result.to_string()))
                .collect(),
            standard_memory: self
                .standard
                .memory_items()
                .map(|v| v.to_string())
                .collect(),
            ..Default::default()
        };
        self.modes.save(&mut saved);
        saved
    }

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
                    // Enter on a button that has focus presses that button.
                    let focused = ctx.memory(|m| m.focused().is_some());
                    let action = match (key, modifiers) {
                        (Key::Enter, Modifiers::NONE) if !focused => Some(Action::Equals),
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
                        ctx.copy_text(decimal(&value));
                    }
                    None
                }
                Event::Paste(text) => {
                    self.standard.paste_number(&text, russian());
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
            // A long title, such as the Russian one of Graphing, shrinks to
            // leave room for the page's buttons on its right.
            let buttons = if self.page == Page::Graphing {
                82.0
            } else {
                0.0
            };
            let room = right - left - 54.0 - buttons;
            let title = tr(self.page.title()).to_owned();
            let width = ui
                .painter()
                .layout_no_wrap(title, semibold(19.5), palette.ink)
                .size()
                .x;
            let size = if buttons > 0.0 && width > room {
                19.5 * room / width
            } else {
                19.5
            };
            label(
                ui,
                rect(left + 47.0, top + 2.0, room.max(200.0), 40.0),
                self.page.title(),
                semibold(size),
                palette.ink,
                Align2::LEFT_CENTER,
            );
        }

        if self.page == Page::Scientific
            && !docked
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
            // Pinned, the right side shows the numbers.
            let pin_x = if self.pinned {
                left + 4.0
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
        // Room for the button that leaves the pinned view.
        let exit = if self.pinned { 40.0 } else { 0.0 };
        let equation = localized(self.standard.equation());
        label(
            ui,
            rect(
                lhs + exit,
                display_top - 15.0,
                bounds.width() - 18.0 - exit,
                22.0,
            ),
            &equation,
            font(14.0),
            palette.secondary,
            Align2::RIGHT_CENTER,
        );
        let display = match self.standard.error() {
            Some(error) => tr(error.english()).to_owned(),
            None => group_number(&self.standard.display()),
        };
        let display_width = bounds.width() - 20.0 - exit;
        let display_height = (keypad_top - memory_height - display_top - 1.0).max(25.0);
        let display_size = (display_width / (display.chars().count().max(1) as f32 * 0.56))
            .clamp(17.0, if self.pinned { 31.0 } else { 46.0 });
        let display_box = rect(
            lhs + 3.0 + exit,
            display_top - 5.0,
            display_width,
            display_height,
        );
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
            let has_memory = self.standard.memory().is_some();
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
                            _ if self.page == Page::Scientific => {
                                self.modes.scientific_list(ui, panel == Panel::Memory);
                            }
                            Panel::History if self.standard.history.is_empty() => {
                                ui.label(tr("There's no history yet."));
                            }
                            Panel::Memory if self.standard.memory().is_none() => {
                                ui.label(tr("There's nothing saved in memory."));
                            }
                            Panel::History => {
                                for (index, item) in self.standard.history.iter().enumerate().rev()
                                {
                                    let title = format!(
                                        "{}\n{}",
                                        localized(&item.expression),
                                        group_number(&rustcalc::format::standard(&item.result))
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
                                                RichText::new(group_number(
                                                    &rustcalc::format::standard(&item),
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
            if self.page == Page::Scientific {
                self.modes.clear_scientific(panel == Panel::Memory);
            } else if panel == Panel::History {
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
        egui::Area::new(Id::unique("navigation"))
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
                    let mut scroll = egui::ScrollArea::vertical();
                    if let Some(offset) = self.menu_scroll.take() {
                        scroll = scroll.vertical_scroll_offset(offset);
                    }
                    let out = scroll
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
                        let y = track.top() + travel * out.state.clamped_offset().y / limit;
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
                        if r.clicked()
                            && let Some(pos) = r.interact_pointer_pos()
                        {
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
                        if delta != 0. {
                            self.menu_scroll =
                                Some((out.state.clamped_offset().y + delta).clamp(0., limit));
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
            tr("Select which app theme to display"),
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
            self.theme_error = crate::state::store(&self.saved()).is_err();
        }
        if self.theme_error {
            ui.label(tr("Could not save the theme"));
        }
        ui.add_space(33.);
        heading(ui, "About");
        card(
            ui,
            "RustCalc",
            tr("UI assets © Microsoft Corporation."),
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
            ui.collapsing(tr("Third-party licenses"), third_party_licenses);
        }
        ui.add_space(17.);
        let link = if ui.visuals().dark_mode {
            Color32::from_rgb(153, 235, 255)
        } else {
            Color32::from_rgb(0, 94, 168)
        };
        ui.hyperlink_to(
            RichText::new(tr("Send feedback"))
                .font(font(14.))
                .color(link),
            "https://github.com/wBaob/RustCalc/issues/new",
        );
        ui.add_space(20.);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            let contribution =
                tr("To learn how you can contribute to RustCalc, check out the project on ");
            ui.label(RichText::new(contribution).font(font(14.)));
            ui.hyperlink_to(
                RichText::new("GitHub").font(font(14.)).color(link),
                "https://github.com/wBaob/RustCalc",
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
            "RustCalc",
            font(12.),
            p.ink,
            Align2::LEFT_CENTER,
        );
        let drag = ui.interact(
            rect(offset * 1.4, 0., w - 138. - offset * 1.4, 32.),
            Id::unique("caption"),
            Sense::click_and_drag(),
        );
        drag.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, "RustCalc"));
        if drag.double_clicked() {
            ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
        } else if drag.drag_started() {
            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
        }
        for (i, (symbol, name, cmd)) in [
            ("\u{e921}", "Minimize", ViewportCommand::Minimized(true)),
            if maximized {
                ("\u{e923}", "Restore", ViewportCommand::Maximized(false))
            } else {
                ("\u{e922}", "Maximize", ViewportCommand::Maximized(true))
            },
            ("\u{e8bb}", "Close", ViewportCommand::Close),
        ]
        .into_iter()
        .enumerate()
        {
            let b = rect(w - 137. + 46. * i as f32, 1., 46., 32.);
            let r = ui.interact(b, Id::unique(("window", i)), Sense::click());
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tr(name)));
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
                    .interact(b, Id::unique(("resize", dir as u8)), Sense::drag())
                    .on_hover_cursor(match dir {
                        North | South => egui::CursorIcon::ResizeVertical,
                        West | East => egui::CursorIcon::ResizeHorizontal,
                        NorthWest | SouthEast => egui::CursorIcon::ResizeNwSe,
                        _ => egui::CursorIcon::ResizeNeSw,
                    });
                r.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::Unknown, true, tr("Resize window"))
                });
                if r.drag_started() {
                    ctx.send_viewport_cmd(ViewportCommand::BeginResize(dir));
                }
            }
        }
    }

    fn render(&mut self, ui: &mut Ui) {
        let ctx = &ui.ctx().clone();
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
        if !self.pinned {
            let viewport = ctx.input(|i| i.viewport().clone());
            // A minimized window reports a place far off the screen.
            let normal = viewport.maximized != Some(true) && viewport.minimized != Some(true);
            if let Some(inner) = viewport.inner_rect.filter(|_| normal) {
                self.window = Some(inner.size());
            }
            if let Some(outer) = viewport
                .outer_rect
                .filter(|r| normal && r.min.x > -30_000.0)
            {
                self.position = Some(outer.min);
            }
        }
        self.keyboard(ctx);
        // Save when the window loses the keyboard too, so that history and
        // memory survive a shutdown that doesn't close the window.
        let focused = ctx.input(|i| i.viewport().focused == Some(true));
        if self.focused && !focused {
            let _ = crate::state::store(&self.saved());
        }
        self.focused = focused;
        if matches!(self.page, Page::Convert(_)) && !self.converter_font_loaded {
            self.converter_font_loaded = true;
            load_converter_font(ctx);
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(palette.bg))
            .show(ui, |ui| {
                let mut bounds = ui.max_rect();
                {
                    self.title_bar(ui, bounds, palette);
                    bounds.min.y += 32.0;
                }
                // A wide window keeps history and memory beside the keys.
                let docked = matches!(self.page, Page::Standard | Page::Scientific)
                    && bounds.width() >= 620.0
                    && !self.pinned;
                let split = if docked {
                    bounds.right() - (bounds.width() * 0.35).max(250.0)
                } else {
                    bounds.right()
                };
                let side = Rect::from_min_max(Pos2::new(split, bounds.top() + 5.0), bounds.max);
                ui.spacing_mut().item_spacing = Vec2::new(4.0, 3.0);
                if self.page == Page::Standard {
                    let calc = Rect::from_min_max(bounds.min, Pos2::new(split, bounds.bottom()));
                    self.standard(ui, calc, palette, self.panel.is_some() && !docked);
                    if docked {
                        self.panel(ui, side, palette, true);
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
                    let calc = Rect::from_min_max(bounds.min, Pos2::new(split, bounds.bottom()));
                    let content = calc.shrink2(Vec2::new(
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
                            // Keys typed over the open menu or a list, such as
                            // Escape that closes it, stay out of the page.
                            let typing = !self.menu && !egui::Popup::is_any_open(ui.ctx());
                            self.modes.show(self.page, ui, palette, typing);
                        }
                    });
                    if docked {
                        // M⌄ and Ctrl+H choose the tab instead.
                        if let Some(memory) = self.modes.take_scientific_panel() {
                            self.panel = Some(if memory {
                                Panel::Memory
                            } else {
                                Panel::History
                            });
                        }
                        ui.visuals_mut().override_text_color = Some(palette.ink);
                        self.panel(ui, side, palette, true);
                    }
                    self.header(ui, calc, palette, docked);
                }
                self.menu(ctx, bounds, palette);
            });
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        self.render(ui);
    }

    // egui makes the glyph atlas as wide as the largest texture the graphics
    // driver accepts, often 16384 pixels, and doubles its height as it fills.
    // A 2048-pixel atlas holds the same glyphs in a quarter of the memory or
    // less, both in the app and in the driver's copy of the texture, and still
    // fills less than a quarter of its height at 300% scale.
    fn raw_input_hook(&mut self, _: &Context, raw_input: &mut egui::RawInput) {
        raw_input.max_texture_side = Some(
            raw_input
                .max_texture_side
                .map_or(FONT_ATLAS_SIDE, |side| side.min(FONT_ATLAS_SIDE)),
        );
    }

    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        // Nothing to tell anyone at exit if the folder can't be written.
        let _ = crate::state::store(&self.saved());
    }
}

pub(crate) fn text_key(text: &str) -> Option<Action> {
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
        "r" | "R" => Inverse,
        "q" | "Q" => Square,
        _ => return None,
    })
}

pub(crate) fn keypad() -> [(Face<'static>, Action, Tone); 24] {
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

/// The libraries built into the app and, folded away one by one, their
/// license texts.
fn third_party_licenses(ui: &mut Ui) {
    let mut sections = rustcalc::THIRD_PARTY_LICENSES.split(rustcalc::LICENSE_RULE);
    ui.label(sections.next().unwrap_or_default());
    for (index, section) in sections.enumerate() {
        // A section opens with the names of the libraries that share a text.
        let (names, text) = section.split_once('\n').unwrap_or((section, ""));
        let mut title: Vec<&str> = names.split(", ").take(3).collect();
        if names.split(", ").count() > title.len() {
            title.push("…");
        }
        egui::CollapsingHeader::new(title.join(", "))
            .id_salt(("license", index))
            .show(ui, |ui| {
                ui.label(names);
                ui.label(text);
            });
    }
}

/// Opens the calculator window and runs it until it closes.
pub(crate) fn run() -> eframe::Result {
    Language::System.activate();
    let saved = crate::state::load();
    let size = saved
        .window
        .map(|[width, height]| Vec2::new(width, height))
        .filter(|size| size.x.is_finite() && size.y.is_finite())
        .map_or(INIT_SIZE, |size| size.clamp(INIT_SIZE, Vec2::splat(8000.0)));
    let position = saved
        .position
        .map(|[x, y]| Pos2::new(x, y))
        .filter(|corner| corner.x.is_finite() && corner.y.is_finite());
    let mut options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_decorations(false)
            .with_title("RustCalc")
            .with_app_id("RustCalc")
            .with_inner_size(size)
            .with_min_inner_size(INIT_SIZE)
            .with_icon(egui::IconData {
                rgba: crate::platform::app_icon(32).into_rgba8().into_raw(),
                width: 32,
                height: 32,
            }),
        ..Default::default()
    };
    if let Some(position) = position {
        options.viewport = options.viewport.with_position(position);
    }
    eframe::run_native(
        "RustCalc",
        options,
        Box::new(move |creation| {
            crate::platform::round_corners(creation);
            crate::platform::keep_on_screen(creation);
            crate::fonts::configure_fonts(&creation.egui_ctx);
            Ok(Box::new(App::restored(&saved)))
        }),
    )
}

#[cfg(test)]
pub(crate) mod desktop_tests {
    use super::*;
    use crate::fonts::configure_fonts;
    use eframe::egui::{FontFamily, FontId};

    fn frame(ctx: &Context, app: &mut App, events: Vec<Event>) -> egui::FullOutput {
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, INIT_SIZE)),
                events,
                ..Default::default()
            },
            |ui| app.render(ui),
        );
        // No renderer uploads textures in these tests.
        output.textures_delta.clear();
        output
    }

    #[test]
    fn converter_font_loads_only_when_needed() {
        let ctx = Context::default();
        configure_fonts(&ctx);
        let mut app = App::default();
        frame(&ctx, &mut app, vec![]);
        assert!(!app.converter_font_loaded);
        let glyph_widths = || {
            ctx.fonts_mut(|fonts| {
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
    fn saved_state_restores_history_memory_and_equations() {
        let saved = crate::state::Saved {
            theme: "dark".into(),
            standard_history: vec![
                ("0.1 + 0.2 =".into(), "0.3".into()),
                ("bad".into(), "not a number".into()),
            ],
            standard_memory: vec!["5".into(), "7.25".into()],
            scientific_history: vec![("2^0.5".into(), "1.4142".into())],
            scientific_memory: vec!["3".into()],
            equations: vec!["y=x^2".into(), String::new(), "y=sin(x)".into()],
            ..Default::default()
        };
        let app = App::restored(&saved);
        assert!(app.theme == Theme::Dark);
        assert_eq!(app.standard.history.len(), 1);
        let again = app.saved();
        assert_eq!(
            again.standard_history,
            vec![("0.1 + 0.2 =".into(), "0.3".into())]
        );
        assert_eq!(again.standard_memory, vec!["5", "7.25"]);
        assert_eq!(again.scientific_history, saved.scientific_history);
        assert_eq!(again.scientific_memory, saved.scientific_memory);
        assert_eq!(again.equations, vec!["y=x^2", "y=sin(x)"]);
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
        pub(crate) static CONTROLS: std::cell::RefCell<Vec<(String, Pos2, bool)>> =
            const { std::cell::RefCell::new(Vec::new()) };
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
