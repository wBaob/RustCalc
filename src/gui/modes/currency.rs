//! Exchange rates: the Windows Calculator tables on this PC, or Frankfurter.

use bigdecimal::BigDecimal as D;
use eframe::egui;
use rustcalc::currency::{self, Rate};
use serde::Deserialize;
use std::{sync::mpsc, time::Duration};

fn rate_decimal<'de, T: serde::Deserializer<'de>>(des: T) -> Result<D, T::Error> {
    let n = serde_json::Number::deserialize(des)?;
    let d = n
        .to_string()
        .parse::<D>()
        .map_err(serde::de::Error::custom)?;
    if d.fractional_digit_count().unsigned_abs() > 512 || d.digits() > 512 {
        return Err(serde::de::Error::custom("rate out of range"));
    }
    Ok(d)
}

/// A rate as Frankfurter sends it.
#[derive(Deserialize)]
struct Record {
    #[serde(default)]
    label: String,
    #[serde(default)]
    symbol: String,
    quote: String,
    date: String,
    #[serde(deserialize_with = "rate_decimal")]
    rate: D,
}

impl From<Record> for Rate {
    fn from(record: Record) -> Self {
        Self {
            label: record.label,
            symbol: record.symbol,
            quote: record.quote,
            date: record.date,
            rate: record.rate,
        }
    }
}

pub(super) type RateResult = Result<Vec<Rate>, ureq::Error>;

#[derive(Default)]
pub(crate) struct CurrencyData {
    pub(crate) started: bool,
    pub(super) loading: Option<mpsc::Receiver<RateResult>>,
    pub(super) rows: Vec<Rate>,
    pub(super) error: bool,
}

impl CurrencyData {
    pub(super) fn refresh(&mut self, ctx: &egui::Context) {
        if self.loading.is_some() {
            return;
        }
        self.started = true;
        self.error = false;
        let (sender, receiver) = mpsc::channel();
        let context = ctx.clone();
        self.loading = Some(receiver);
        std::thread::spawn(move || {
            crate::Language::System.activate();
            let _ = sender.send(windows_rates().map(Ok).unwrap_or_else(fetch_rates));
            context.request_repaint();
        });
    }

    pub(super) fn poll(&mut self) {
        if let Some(receiver) = &self.loading {
            match receiver.try_recv() {
                Ok(Ok(rows)) => {
                    self.rows = rows;
                    self.loading = None;
                }
                Ok(Err(_)) | Err(mpsc::TryRecvError::Disconnected) => {
                    self.error = true;
                    self.loading = None;
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
    }

    pub(super) fn convert(&self, value: &D, source: usize, dest: usize) -> Option<D> {
        currency::convert(&self.rows, value, source, dest)
    }

    pub(super) fn rate_date(&self, source: usize, dest: usize) -> Option<&str> {
        currency::rate_date(&self.rows, source, dest)
    }
}

// Read only the two public currency tables used by the current user's Calculator.
pub(super) fn windows_rates() -> Option<Vec<Rate>> {
    #[derive(Deserialize)]
    struct Quote {
        #[serde(rename = "An")]
        code: String,
        #[serde(rename = "Rt")]
        #[serde(deserialize_with = "rate_decimal")]
        value: D,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct Currency {
        country_name: String,
        currency_name: String,
        currency_code: String,
        #[serde(default)]
        currency_symbol: String,
    }
    let dir = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
        .join("Packages/Microsoft.WindowsCalculator_8wekyb3d8bbwe/LocalCache");
    let path = dir.join("CURRENCY_CONVERTER_ALL_RATIOS_DATA.txt");
    let modified = std::fs::metadata(&path).ok()?.modified().ok()?;
    let date = crate::locale::date_time(modified.into());
    let quotes: Vec<Quote> = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
    let metadata: Vec<Currency> = serde_json::from_slice(
        &std::fs::read(dir.join("CURRENCY_CONVERTER_STATIC_DATA.txt")).ok()?,
    )
    .ok()?;
    let mut rows = Vec::new();
    for c in metadata {
        if let Some(q) = quotes
            .iter()
            .find(|q| q.code == c.currency_code && q.value > 0)
        {
            rows.push(Rate {
                label: format!("{} - {}", c.country_name, c.currency_name),
                symbol: c.currency_symbol,
                quote: c.currency_code,
                date: date.clone(),
                rate: q.value.clone(),
            });
        }
    }
    rows.sort_by_key(|r| {
        (
            match r.quote.as_str() {
                "USD" => 0,
                "KZT" => 1,
                _ => 2,
            },
            r.label.clone(),
        )
    });
    if rows.len() < 2 || rows[0].quote != "USD" {
        return None;
    }
    Some(rows)
}
pub(super) fn fetch_rates() -> RateResult {
    use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
    let agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(12)))
        .tls_config(
            TlsConfig::builder()
                .provider(TlsProvider::NativeTls)
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .build()
        .new_agent();
    let records: Vec<Record> = agent
        .get("https://api.frankfurter.dev/v2/rates?base=USD")
        .call()?
        .body_mut()
        .read_json()?;
    let mut rows: Vec<Rate> = records.into_iter().map(Rate::from).collect();
    rows.retain(|r| r.rate > 0 && !r.quote.eq_ignore_ascii_case("USD"));
    rows.sort_by(|a, b| a.quote.cmp(&b.quote));
    if let Some(pos) = rows.iter().position(|r| r.quote == "KZT") {
        let local = rows.remove(pos);
        rows.insert(0, local);
    }
    rows.insert(
        0,
        Rate {
            label: String::new(),
            symbol: String::new(),
            quote: "USD".into(),
            rate: D::from(1),
            date: String::new(),
        },
    );
    Ok(rows)
}
