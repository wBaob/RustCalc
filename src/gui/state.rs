//! What the calculator keeps between runs: the theme, the window size, the
//! open page and its settings, the Standard and Scientific history and memory,
//! and the graph's equations.
//! It lives in `%LOCALAPPDATA%\RustCalc\state.json`.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Default, Serialize, Deserialize, PartialEq, Debug)]
#[serde(default)]
pub(crate) struct Saved {
    /// `light`, `dark` or `system`.
    pub(crate) theme: String,
    pub(crate) window: Option<[f32; 2]>,
    /// The page that was open, as [`crate::Page::key`] names it.
    pub(crate) page: String,
    /// The angle units of Scientific and Graphing: `DEG`, `RAD` or `GRAD`.
    pub(crate) scientific_angle: String,
    pub(crate) graph_angle: String,
    pub(crate) graph_grid: Option<bool>,
    pub(crate) graph_key_points: bool,
    /// Programmer's base and word size.
    pub(crate) radix: u32,
    pub(crate) word_size: u32,
    /// Pairs of an expression and its exact result.
    pub(crate) standard_history: Vec<(String, String)>,
    pub(crate) standard_memory: Vec<String>,
    pub(crate) scientific_history: Vec<(String, String)>,
    pub(crate) scientific_memory: Vec<String>,
    pub(crate) equations: Vec<String>,
}

fn folder(name: &str) -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join(name))
}

/// Reads the saved state. Before this file existed, the app kept only its
/// theme, in `RustExpressionCalculator\theme.txt`.
pub(crate) fn load() -> Saved {
    let read = |path: Option<PathBuf>| path.and_then(|path| std::fs::read_to_string(path).ok());
    if let Some(text) = read(folder("RustCalc").map(|dir| dir.join("state.json"))) {
        return serde_json::from_str(&text).unwrap_or_default();
    }
    Saved {
        theme: read(folder("RustExpressionCalculator").map(|dir| dir.join("theme.txt")))
            .unwrap_or_default(),
        ..Default::default()
    }
}

/// Writes the state through a temporary file, so a crash never leaves half
/// a file behind.
pub(crate) fn store(saved: &Saved) -> std::io::Result<()> {
    let dir = folder("RustCalc").ok_or(std::io::ErrorKind::NotFound)?;
    std::fs::create_dir_all(&dir)?;
    let temporary = dir.join("state.json.tmp");
    std::fs::write(&temporary, serde_json::to_vec_pretty(saved)?)?;
    std::fs::rename(temporary, dir.join("state.json"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_round_trips_and_tolerates_missing_fields() {
        let saved = Saved {
            theme: "dark".into(),
            window: Some([400.0, 600.0]),
            standard_history: vec![("1 + 2 =".into(), "3".into())],
            standard_memory: vec!["0.1".into()],
            scientific_history: vec![("sin(1)".into(), "0.84".into())],
            scientific_memory: vec![],
            equations: vec!["y=x^2".into()],
            page: "programmer".into(),
            scientific_angle: "RAD".into(),
            graph_angle: "DEG".into(),
            graph_grid: Some(false),
            graph_key_points: true,
            radix: 16,
            word_size: 8,
        };
        let text = serde_json::to_string(&saved).unwrap();
        assert_eq!(serde_json::from_str::<Saved>(&text).unwrap(), saved);
        let partial: Saved = serde_json::from_str(r#"{"theme":"light"}"#).unwrap();
        assert_eq!(partial.theme, "light");
        assert!(partial.standard_history.is_empty());
    }
}
