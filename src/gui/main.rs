#![cfg_attr(all(target_os = "windows", not(test)), windows_subsystem = "windows")]

mod app;
mod fonts;
mod locale;
mod modes;
mod platform;
mod state;
mod widgets;

use app::Page;
use locale::{Language, decimal, russian};
use widgets::*;

fn main() -> eframe::Result {
    app::run()
}
