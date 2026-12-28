//! Exchange rates: Frankfurter's daily rates, the last ones saved from it,
//! or the Windows Calculator tables on this PC, in that order.

use bigdecimal::BigDecimal as D;
use eframe::egui;
use rustcalc::currency::{self, Rate};
use serde::{Deserialize, Serialize};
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

/// The rates to show, and whether they were saved earlier because
/// downloading new ones failed.
type Loaded = Result<(Vec<Rate>, bool), ureq::Error>;

#[derive(Default)]
pub(crate) struct CurrencyData {
    pub(crate) started: bool,
    pub(super) loading: Option<mpsc::Receiver<Loaded>>,
    pub(super) rows: Vec<Rate>,
    pub(super) error: bool,
    /// The rates shown are saved ones, since downloading failed.
    pub(super) offline: bool,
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
            let result = match fetch_rates() {
                Ok(rows) => {
                    // A later offline start can still convert with these.
                    let _ = save_rates(&rows);
                    Ok((rows, false))
                }
                Err(error) => saved_rates()
                    .or_else(windows_rates)
                    .map(|rows| (rows, true))
                    .ok_or(error),
            };
            let _ = sender.send(result.map(|(mut rows, offline)| {
                order_rates(&mut rows, local_currency().as_deref());
                (rows, offline)
            }));
            context.request_repaint();
        });
    }

    pub(super) fn poll(&mut self) {
        if let Some(receiver) = &self.loading {
            match receiver.try_recv() {
                Ok(Ok((rows, offline))) => {
                    self.offline = offline;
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
    let modified = jiff::Timestamp::try_from(modified).ok()?;
    let date = crate::locale::date_time(&modified.to_zoned_datetime(jiff::tz::TimeZone::system()));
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
    rows.sort_by(|a, b| a.label.cmp(&b.label));
    (rows.len() >= 2 && rows.iter().any(|r| r.quote == "USD")).then_some(rows)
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

/// Puts the US dollar first and the currency of the user's region second, so
/// the converter opens on that pair. With dollars as the local currency,
/// euros come second. The rest follow by name.
pub(super) fn order_rates(rows: &mut [Rate], local: Option<&str>) {
    let second = local
        .filter(|code| *code != "USD" && rows.iter().any(|rate| rate.quote == *code))
        .unwrap_or("EUR");
    let russian = crate::russian();
    rows.sort_by_cached_key(|rate| {
        let rank = match rate.quote.as_str() {
            "USD" => 0,
            code if code == second => 1,
            _ => 2,
        };
        let name = if rate.label.is_empty() {
            super::currency_names::name(&rate.quote, russian).unwrap_or(&rate.quote)
        } else {
            &rate.label
        };
        (rank, name.to_owned())
    });
}

/// The ISO 4217 code of the currency of the user's region, such as `KZT`.
#[cfg(windows)]
pub(super) fn local_currency() -> Option<String> {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetLocaleInfoEx(locale: *const u16, kind: u32, data: *mut u16, size: i32) -> i32;
    }
    const LOCALE_SINTLSYMBOL: u32 = 0x15;
    let mut buffer = [0u16; 16];
    // SAFETY: A null locale name means the user's default locale, and the
    // buffer's length is passed with it.
    let written = unsafe {
        GetLocaleInfoEx(
            std::ptr::null(),
            LOCALE_SINTLSYMBOL,
            buffer.as_mut_ptr(),
            buffer.len() as i32,
        )
    };
    let length = usize::try_from(written).ok()?.checked_sub(1)?;
    let code = String::from_utf16(&buffer[..length]).ok()?;
    (code.len() == 3 && code.bytes().all(|b| b.is_ascii_uppercase())).then_some(code)
}

#[cfg(not(windows))]
pub(super) fn local_currency() -> Option<String> {
    None
}

/// Rates as the last successful download saved them.
#[derive(Serialize, Deserialize)]
struct SavedRate {
    label: String,
    symbol: String,
    quote: String,
    date: String,
    rate: String,
}

fn rates_path() -> Option<std::path::PathBuf> {
    Some(
        std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
            .join("RustCalc")
            .join("rates.json"),
    )
}

fn save_rates(rows: &[Rate]) -> std::io::Result<()> {
    let path = rates_path().ok_or(std::io::ErrorKind::NotFound)?;
    std::fs::create_dir_all(path.parent().unwrap())?;
    let saved: Vec<SavedRate> = rows
        .iter()
        .map(|r| SavedRate {
            label: r.label.clone(),
            symbol: r.symbol.clone(),
            quote: r.quote.clone(),
            date: r.date.clone(),
            rate: r.rate.to_string(),
        })
        .collect();
    let temporary = path.with_extension("tmp");
    std::fs::write(&temporary, serde_json::to_vec(&saved)?)?;
    std::fs::rename(temporary, path)
}

fn saved_rates() -> Option<Vec<Rate>> {
    let saved: Vec<SavedRate> = serde_json::from_slice(&std::fs::read(rates_path()?).ok()?).ok()?;
    let rows: Vec<Rate> = saved
        .into_iter()
        .filter_map(|r| {
            let rate = r.rate.parse::<D>().ok().filter(|rate| *rate > 0)?;
            Some(Rate {
                label: r.label,
                symbol: r.symbol,
                quote: r.quote,
                date: r.date,
                rate,
            })
        })
        .collect();
    (rows.len() >= 2 && rows.iter().any(|r| r.quote == "USD")).then_some(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_currency_follows_the_dollar() {
        let rate = |quote: &str| Rate {
            label: String::new(),
            symbol: String::new(),
            quote: quote.into(),
            date: String::new(),
            rate: D::from(1),
        };
        let quotes = |rows: &[Rate]| rows.iter().map(|r| r.quote.clone()).collect::<Vec<_>>();
        let mut rows = ["AUD", "EUR", "KZT", "USD"].map(rate);
        order_rates(&mut rows, Some("KZT"));
        assert_eq!(quotes(&rows), ["USD", "KZT", "AUD", "EUR"]);
        order_rates(&mut rows, Some("USD"));
        assert_eq!(quotes(&rows), ["USD", "EUR", "AUD", "KZT"]);
        // A region without its currency in the rates gets euros second.
        order_rates(&mut rows, Some("XXX"));
        assert_eq!(quotes(&rows)[..2], ["USD", "EUR"]);
    }
}
