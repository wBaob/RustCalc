//! Unit conversion for the converter pages and the command line.
//!
//! Unit names, order and ratios are adapted from Microsoft Calculator (MIT).
//! See LICENSE-MICROSOFT-CALCULATOR. Where a unit has an exact definition, its
//! ratio follows that definition instead of a rounded binary value. A ratio
//! written as a/b is divided with the decimal engine's 100-digit precision.

use crate::format;
use bigdecimal::{BigDecimal as D, Zero};

/// A unit with its ratio to the category's base unit and an offset, which
/// only temperatures use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unit {
    /// The English name, which also names the unit in translations.
    pub name: &'static str,
    factor: &'static str,
    offset: &'static str,
}

impl Unit {
    const fn new(name: &'static str, factor: &'static str, offset: &'static str) -> Self {
        Self {
            name,
            factor,
            offset,
        }
    }

    /// Converts `quantity` of this unit to `to`.
    pub fn convert(self, quantity: &D, to: Self) -> D {
        if self.name == to.name {
            return quantity.clone();
        }
        let from = if self.name == "Fahrenheit" {
            (quantity - 32) * 5 / 9
        } else {
            quantity * ratio(self.factor) + ratio(self.offset)
        };
        if to.name == "Fahrenheit" {
            from * 9 / 5 + 32
        } else {
            (from - ratio(to.offset)) / ratio(to.factor)
        }
    }

    /// The short English and Russian forms, such as ("km", "км").
    pub fn abbreviations(self) -> (&'static str, &'static str) {
        abbreviations(self.name)
    }
}

/// Reads a unit ratio, written as a decimal or as a quotient a/b.
fn ratio(n: &str) -> D {
    let parse = |text: &str| text.parse::<D>().expect("decimal constant");
    match n.split_once('/') {
        Some((numerator, denominator)) => parse(numerator) / parse(denominator),
        None => parse(n),
    }
}

/// A group of units that convert into each other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Category {
    Volume,
    Length,
    Weight,
    Temperature,
    Energy,
    Area,
    Speed,
    Time,
    Power,
    Data,
    Pressure,
    Angle,
}

impl Category {
    pub const ALL: [Self; 12] = [
        Self::Volume,
        Self::Length,
        Self::Weight,
        Self::Temperature,
        Self::Energy,
        Self::Area,
        Self::Speed,
        Self::Time,
        Self::Power,
        Self::Data,
        Self::Pressure,
        Self::Angle,
    ];

    pub fn units(self) -> &'static [Unit] {
        match self {
            Self::Volume => VOLUME,
            Self::Length => LENGTH,
            Self::Weight => WEIGHT,
            Self::Temperature => TEMPERATURE,
            Self::Energy => ENERGY,
            Self::Area => AREA,
            Self::Speed => SPEED,
            Self::Time => TIME,
            Self::Power => POWER,
            Self::Data => DATA,
            Self::Pressure => PRESSURE,
            Self::Angle => ANGLE,
        }
    }

    /// Whether amounts can be negative, as temperatures can.
    pub fn signed(self) -> bool {
        matches!(self, Self::Temperature | Self::Angle | Self::Power)
    }

    /// The pair a converter page opens with, as indexes into [`Self::units`].
    pub fn default_units(self) -> (usize, usize) {
        let pair = match self {
            Self::Volume => ("Teaspoons (US)", "Milliliters"),
            Self::Length => ("Inches", "Centimeters"),
            Self::Weight => ("Pounds", "Kilograms"),
            Self::Temperature => ("Fahrenheit", "Celsius"),
            Self::Energy => ("Joules", "Food calories"),
            Self::Area => ("Square feet", "Square meters"),
            Self::Speed => ("Miles per hour", "Kilometers per hour"),
            Self::Time => ("Hours", "Minutes"),
            Self::Power => ("Kilowatts", "Horsepower"),
            Self::Data => ("Gigabytes", "Megabytes"),
            Self::Pressure => ("Atmospheres", "Bars"),
            Self::Angle => ("Degrees", "Radians"),
        };
        let units = self.units();
        let first = units
            .iter()
            .position(|u| u.name.contains(pair.0))
            .unwrap_or(0);
        let second = units
            .iter()
            .position(|u| u.name.contains(pair.1))
            .unwrap_or(1);
        (first, second)
    }

    /// Up to all the other units, closest to one first, with `amount` of
    /// `source` rounded for the line under a converter.
    pub fn suggestions(
        self,
        source: usize,
        target: usize,
        amount: &D,
    ) -> Vec<(String, &'static Unit)> {
        let list = self.units();
        let mut choices: Vec<_> = list
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != source && *i != target)
            .map(|(_, unit)| (list[source].convert(amount, *unit), unit))
            .collect();
        choices.sort_by_cached_key(|(v, _)| {
            let a = v.abs();
            let rank = if a.is_zero() {
                D::new(1.into(), -2000)
            } else if a < 1 {
                D::from(1) / &a
            } else {
                a.clone()
            };
            (rank, std::cmp::Reverse(a))
        });
        if amount.is_zero() && self == Self::Power {
            choices.reverse();
        }
        choices
            .into_iter()
            .filter_map(|(v, unit)| {
                let places = if v.abs() < 100 {
                    2
                } else if v.abs() < 1000 {
                    1
                } else {
                    0
                };
                let text = format::fixed(&v, places);
                (self.signed() || text != "0").then_some((text, unit))
            })
            .collect()
    }
}

/// Other ways to write a unit, without regard to case. US measures stand for
/// the short names that both the US and the UK use.
const ALIASES: &[(&str, &str)] = &[
    ("gal", "Gallons (US)"),
    ("tsp", "Teaspoons (US)"),
    ("tbsp", "Tablespoons (US)"),
    ("cup", "Cups (US)"),
    ("pt", "Pints (US)"),
    ("qt", "Quarts (US)"),
    ("floz", "Fluid ounces (US)"),
    ("fl oz", "Fluid ounces (US)"),
    ("ton", "Short tons (US)"),
    ("tonne", "Metric tonnes"),
    ("lbs", "Pounds"),
    ("foot", "Feet"),
    ("inch", "Inches"),
    ("um", "Microns"),
    ("kph", "Kilometers per hour"),
    ("kmh", "Kilometers per hour"),
    ("sec", "Seconds"),
    ("h", "Hours"),
    ("hrs", "Hours"),
    ("hp", "Horsepower (US)"),
    ("л. с.", "Horsepower (US)"),
    ("л.с.", "Horsepower (US)"),
    ("фунт", "Pounds"),
    ("мили", "Miles"),
    ("миль", "Miles"),
    ("дюймы", "Inches"),
    ("дюймов", "Inches"),
    ("футы", "Feet"),
    ("футов", "Feet"),
    // Short forms of earlier versions.
    ("ba", "Bars"),
    ("Ki", "Kibibits"),
    ("Mi", "Mebibits"),
    ("Gi", "Gibibits"),
    ("Ti", "Tebibits"),
    ("Pi", "Pebibits"),
    ("Ei", "Exbibits"),
    ("Zi", "Zebibits"),
    ("Yi", "Yobibits"),
];

/// Finds units by English name, singular or plural, or by English or Russian
/// short form, such as "Kilometers", "km" or "км". Short forms match their
/// case first, so "Mb" is megabits and "MB" megabytes; other case, a missing
/// ° and 2 or 3 for ² and ³ match after.
pub fn find(text: &str) -> Vec<(Category, Unit)> {
    let plain = |name: &str| {
        name.trim()
            .trim_start_matches('°')
            .replace('²', "2")
            .replace('³', "3")
    };
    let wanted = plain(text);
    let alias = ALIASES
        .iter()
        .find(|(alias, _)| alias.to_lowercase() == wanted.to_lowercase())
        .map(|&(_, name)| name);
    let matching = |exact: bool| {
        let mut found = Vec::new();
        for category in Category::ALL {
            for &unit in category.units() {
                let (english, russian) = unit.abbreviations();
                let short = [english, russian].map(plain);
                let hit = if exact {
                    let name = plain(unit.name);
                    short.contains(&wanted)
                        || name.eq_ignore_ascii_case(&wanted)
                        || name
                            .strip_suffix('s')
                            .is_some_and(|one| one.eq_ignore_ascii_case(&wanted))
                } else {
                    alias == Some(unit.name)
                        || short
                            .iter()
                            .any(|name| name.to_lowercase() == wanted.to_lowercase())
                };
                if hit {
                    found.push((category, unit));
                }
            }
        }
        found
    };
    let exact = matching(true);
    if exact.is_empty() {
        matching(false)
    } else {
        exact
    }
}

const VOLUME: &[Unit] = &[
    Unit::new("Milliliters", "1.0", "0.0"),
    Unit::new("Cubic centimeters", "1.0", "0.0"),
    Unit::new("Liters", "1000.0", "0.0"),
    Unit::new("Cubic meters", "1000000.0", "0.0"),
    Unit::new("Teaspoons (US)", "4.92892159375", "0.0"),
    Unit::new("Tablespoons (US)", "14.78676478125", "0.0"),
    Unit::new("Fluid ounces (US)", "29.5735295625", "0.0"),
    Unit::new("Cups (US)", "236.588237", "0.0"),
    Unit::new("Pints (US)", "473.176473", "0.0"),
    Unit::new("Quarts (US)", "946.352946", "0.0"),
    Unit::new("Gallons (US)", "3785.411784", "0.0"),
    Unit::new("Cubic inches", "16.387064", "0.0"),
    Unit::new("Cubic feet", "28316.846592", "0.0"),
    Unit::new("Cubic yards", "764554.857984", "0.0"),
    Unit::new("Teaspoons (UK)", "28.4130625/4.8", "0.0"),
    Unit::new("Tablespoons (UK)", "17.7581640625", "0.0"),
    Unit::new("Fluid ounces (UK)", "28.4130625", "0.0"),
    Unit::new("Pints (UK)", "568.26125", "0.0"),
    Unit::new("Quarts (UK)", "1136.5225", "0.0"),
    Unit::new("Gallons (UK)", "4546.09", "0.0"),
];

const LENGTH: &[Unit] = &[
    Unit::new("Angstroms", "1e-10", "0.0"),
    Unit::new("Nanometers", "1e-09", "0.0"),
    Unit::new("Microns", "1e-06", "0.0"),
    Unit::new("Millimeters", "0.001", "0.0"),
    Unit::new("Centimeters", "0.01", "0.0"),
    Unit::new("Meters", "1.0", "0.0"),
    Unit::new("Kilometers", "1000.0", "0.0"),
    Unit::new("Inches", "0.0254", "0.0"),
    Unit::new("Feet", "0.3048", "0.0"),
    Unit::new("Yards", "0.9144", "0.0"),
    Unit::new("Miles", "1609.344", "0.0"),
    Unit::new("Nautical miles", "1852.0", "0.0"),
];

const WEIGHT: &[Unit] = &[
    Unit::new("Carats", "0.0002", "0.0"),
    Unit::new("Milligrams", "1e-06", "0.0"),
    Unit::new("Centigrams", "1e-05", "0.0"),
    Unit::new("Decigrams", "0.0001", "0.0"),
    Unit::new("Grams", "0.001", "0.0"),
    Unit::new("Dekagrams", "0.01", "0.0"),
    Unit::new("Hectograms", "0.1", "0.0"),
    Unit::new("Kilograms", "1.0", "0.0"),
    Unit::new("Metric tonnes", "1000.0", "0.0"),
    Unit::new("Ounces", "0.028349523125", "0.0"),
    Unit::new("Pounds", "0.45359237", "0.0"),
    Unit::new("Stone", "6.35029318", "0.0"),
    Unit::new("Short tons (US)", "907.18474", "0.0"),
    Unit::new("Long tons (UK)", "1016.0469088", "0.0"),
];

const TEMPERATURE: &[Unit] = &[
    Unit::new("Celsius", "1.0", "0.0"),
    Unit::new("Fahrenheit", "0.5555555555555556", "-17.77777777777778"),
    Unit::new("Kelvin", "1.0", "-273.15"),
];

const ENERGY: &[Unit] = &[
    Unit::new("Electron volts", "1.602176634e-19", "0.0"),
    Unit::new("Joules", "1.0", "0.0"),
    Unit::new("Kilojoules", "1000.0", "0.0"),
    Unit::new("Thermal calories", "4.184", "0.0"),
    Unit::new("Food calories", "4184.0", "0.0"),
    Unit::new("Foot-pounds", "1.3558179483314004", "0.0"),
    Unit::new("British thermal units", "1055.05585262", "0.0"),
    Unit::new("Kilowatt-hours", "3600000.0", "0.0"),
];

const AREA: &[Unit] = &[
    Unit::new("Square millimeters", "1e-06", "0.0"),
    Unit::new("Square centimeters", "0.0001", "0.0"),
    Unit::new("Square meters", "1.0", "0.0"),
    Unit::new("Hectares", "10000.0", "0.0"),
    Unit::new("Square kilometers", "1000000.0", "0.0"),
    Unit::new("Square inches", "0.00064516", "0.0"),
    Unit::new("Square feet", "0.09290304", "0.0"),
    Unit::new("Square yards", "0.83612736", "0.0"),
    Unit::new("Acres", "4046.8564224", "0.0"),
    Unit::new("Square miles", "2589988.110336", "0.0"),
    Unit::new("Pyeong", "400/121", "0.0"),
];

const SPEED: &[Unit] = &[
    Unit::new("Centimeters per second", "1.0", "0.0"),
    Unit::new("Meters per second", "100.0", "0.0"),
    Unit::new("Kilometers per hour", "250/9", "0.0"),
    Unit::new("Feet per second", "30.48", "0.0"),
    Unit::new("Miles per hour", "44.704", "0.0"),
    Unit::new("Knots", "463/9", "0.0"),
    Unit::new("Mach", "34030.0", "0.0"),
];

pub const TIME: &[Unit] = &[
    Unit::new("Microseconds", "1e-06", "0.0"),
    Unit::new("Milliseconds", "0.001", "0.0"),
    Unit::new("Seconds", "1.0", "0.0"),
    Unit::new("Minutes", "60.0", "0.0"),
    Unit::new("Hours", "3600.0", "0.0"),
    Unit::new("Days", "86400.0", "0.0"),
    Unit::new("Weeks", "604800.0", "0.0"),
    Unit::new("Years", "31557600.0", "0.0"),
];

const POWER: &[Unit] = &[
    Unit::new("Watts", "1.0", "0.0"),
    Unit::new("Kilowatts", "1000.0", "0.0"),
    Unit::new("Horsepower (US)", "745.69987158227022", "0.0"),
    Unit::new("Foot-pounds/minute", "1.3558179483314004/60", "0.0"),
    Unit::new("BTUs/minute", "1055.05585262/60", "0.0"),
];

const DATA: &[Unit] = &[
    Unit::new("Bits", "1.25e-07", "0.0"),
    Unit::new("Nibble", "5e-07", "0.0"),
    Unit::new("Bytes", "1e-06", "0.0"),
    Unit::new("Kilobits", "0.000125", "0.0"),
    Unit::new("Kibibits", "0.000128", "0.0"),
    Unit::new("Kilobytes", "0.001", "0.0"),
    Unit::new("Kibibytes", "0.001024", "0.0"),
    Unit::new("Megabits", "0.125", "0.0"),
    Unit::new("Mebibits", "0.131072", "0.0"),
    Unit::new("Megabytes", "1.0", "0.0"),
    Unit::new("Mebibytes", "1.048576", "0.0"),
    Unit::new("Gigabits", "125.0", "0.0"),
    Unit::new("Gibibits", "134.217728", "0.0"),
    Unit::new("Gigabytes", "1000.0", "0.0"),
    Unit::new("Gibibytes", "1073.741824", "0.0"),
    Unit::new("Terabits", "125000.0", "0.0"),
    Unit::new("Tebibits", "137438.953472", "0.0"),
    Unit::new("Terabytes", "1000000.0", "0.0"),
    Unit::new("Tebibytes", "1099511.627776", "0.0"),
    Unit::new("Petabits", "125000000.0", "0.0"),
    Unit::new("Pebibits", "140737488.355328", "0.0"),
    Unit::new("Petabytes", "1000000000.0", "0.0"),
    Unit::new("Pebibytes", "1125899906.842624", "0.0"),
    Unit::new("Exabits", "125000000000.0", "0.0"),
    Unit::new("Exbibits", "144115188075.855872", "0.0"),
    Unit::new("Exabytes", "1000000000000.0", "0.0"),
    Unit::new("Exbibytes", "1152921504606.846976", "0.0"),
    Unit::new("Zetabits", "125000000000000.0", "0.0"),
    Unit::new("Zebibits", "147573952589676.412928", "0.0"),
    Unit::new("Zetabytes", "1000000000000000.0", "0.0"),
    Unit::new("Zebibytes", "1180591620717411.303424", "0.0"),
    Unit::new("Yottabits", "1.25e+17", "0.0"),
    Unit::new("Yobibits", "151115727451828646.838272", "0.0"),
    Unit::new("Yottabytes", "1e+18", "0.0"),
    Unit::new("Yobibytes", "1208925819614629174.706176", "0.0"),
];

const PRESSURE: &[Unit] = &[
    Unit::new("Atmospheres", "1.0", "0.0"),
    Unit::new("Bars", "100000/101325", "0.0"),
    Unit::new("Kilopascals", "1000/101325", "0.0"),
    Unit::new("Millimeters of mercury", "133.322387415/101325", "0.0"),
    Unit::new("Pascals", "1/101325", "0.0"),
    Unit::new("Pounds per square inch", "4.4482216152605/65.370837", "0.0"),
];

const ANGLE: &[Unit] = &[
    Unit::new("Degrees", "1.0", "0.0"),
    Unit::new(
        "Radians",
        "57.295779513082320876798154814105170332405472466564",
        "0.0",
    ),
    Unit::new("Gradians", "0.9", "0.0"),
];

// Short forms from Microsoft Calculator Resources.resw (en-US, ru-RU).
fn abbreviations(name: &'static str) -> (&'static str, &'static str) {
    let (en, ru) = match name {
        "Milliliters" => ("mL", "мл"),
        "Cubic centimeters" => ("cm³", "см³"),
        "Liters" => ("L", "л"),
        "Cubic meters" => ("m³", "м³"),
        "Teaspoons (US)" => ("tsp. (US)", "ч. л. (США)"),
        "Tablespoons (US)" => ("tbsp. (US)", "столовая ложка (США)"),
        "Fluid ounces (US)" => ("fl oz (US)", "жидкая унция (США)"),
        "Cups (US)" => ("cup (US)", "чашка (США)"),
        "Pints (US)" => ("pt (US)", "пинта (США)"),
        "Quarts (US)" => ("qt (US)", "кварта (США)"),
        "Gallons (US)" => ("gal (US)", "галлон (США)"),
        "Cubic inches" => ("in³", "дюйм³"),
        "Cubic feet" => ("ft³", "фут³"),
        "Cubic yards" => ("yd³", "ярд³"),
        "Teaspoons (UK)" => ("tsp. (UK)", "чайные ложки (Соединенное Королевство)"),
        "Tablespoons (UK)" => ("tbsp. (UK)", "столовая ложка (Соединенное Королевство)"),
        "Fluid ounces (UK)" => ("fl oz (UK)", "жидкая унция (Соединенное Королевство)"),
        "Pints (UK)" => ("pt (UK)", "пинта (Соединенное Королевство)"),
        "Quarts (UK)" => ("qt (UK)", "кварта (Соединенное Королевство)"),
        "Gallons (UK)" => ("gal (UK)", "галлон (Соединенное Королевство)"),
        "Angstroms" => ("Å", "Å"),
        "Nanometers" => ("nm", "нм"),
        "Microns" => ("µm", "мкм"),
        "Millimeters" => ("mm", "мм"),
        "Centimeters" => ("cm", "см"),
        "Meters" => ("m", "м"),
        "Kilometers" => ("km", "км"),
        "Inches" => ("in", "дюйм"),
        "Feet" => ("ft", "фут"),
        "Yards" => ("yd", "ярд"),
        "Miles" => ("mi", "миля"),
        "Nautical miles" => ("nmi", "морская миля"),
        "Carats" => ("ct", "кар"),
        "Milligrams" => ("mg", "мг"),
        "Centigrams" => ("cg", "сг"),
        "Decigrams" => ("dg", "дг"),
        "Grams" => ("g", "г"),
        "Dekagrams" => ("dag", "даг"),
        "Hectograms" => ("hg", "гектограмм"),
        "Kilograms" => ("kg", "кг"),
        "Metric tonnes" => ("t", "т"),
        "Ounces" => ("oz", "унция"),
        "Pounds" => ("lb", "фунты"),
        "Stone" => ("st", "стоун"),
        "Short tons (US)" => ("ton (US)", "тонна (США)"),
        "Long tons (UK)" => ("ton (UK)", "тонна (Соединенное Королевство)"),
        "Celsius" => ("°C", "°C"),
        "Fahrenheit" => ("°F", "°F"),
        "Kelvin" => ("K", "K"),
        "Electron volts" => ("eV", "эВ"),
        "Joules" => ("J", "Дж"),
        "Kilojoules" => ("kJ", "кДж"),
        "Thermal calories" => ("cal", "калории"),
        "Food calories" => ("kcal", "ккал"),
        "Foot-pounds" => ("ft•lb", "фут-фунт"),
        "British thermal units" => ("BTU", "БТЕ"),
        "Kilowatt-hours" => ("kWh", "кВтч"),
        "Square millimeters" => ("mm²", "мм²"),
        "Square centimeters" => ("cm²", "см²"),
        "Square meters" => ("m²", "м²"),
        "Hectares" => ("ha", "га"),
        "Square kilometers" => ("km²", "км²"),
        "Square inches" => ("in²", "дюйм²"),
        "Square feet" => ("ft²", "фт²"),
        "Square yards" => ("yd²", "ярд²"),
        "Acres" => ("ac", "акр"),
        "Square miles" => ("mi²", "миль²"),
        "Pyeong" => ("Pyeong", "Пхен"),
        "Centimeters per second" => ("cm/s", "см/с"),
        "Meters per second" => ("m/s", "м/с"),
        "Kilometers per hour" => ("km/h", "км/ч"),
        "Feet per second" => ("ft/s", "фут/с"),
        "Miles per hour" => ("mph", "миль/ч"),
        "Knots" => ("kn", "узел"),
        "Mach" => ("M", "M"),
        "Microseconds" => ("µs", "мкс"),
        "Milliseconds" => ("ms", "мс"),
        "Seconds" => ("s", "с"),
        "Minutes" => ("min", "мин"),
        "Hours" => ("hr", "ч"),
        "Days" => ("d", "дн."),
        "Weeks" => ("wk", "нед."),
        "Years" => ("yr", "лет"),
        "Watts" => ("W", "Вт"),
        "Kilowatts" => ("kW", "кВт"),
        "Horsepower (US)" => ("hp (US)", "л. с. (США)"),
        "Foot-pounds/minute" => ("ft•lb/min", "фут-фунтов/мин"),
        "BTUs/minute" => ("BTU/min", "БТЕ/мин"),
        "Bits" => ("b", "бит"),
        "Nibble" => ("nybl", "nybl"),
        "Bytes" => ("B", "Б"),
        "Kilobits" => ("Kb", "Кбит"),
        "Kibibits" => ("Kibit", "Кибит"),
        "Kilobytes" => ("KB", "КБ"),
        "Kibibytes" => ("KiB", "КиБ"),
        "Megabits" => ("Mb", "Мбит"),
        "Mebibits" => ("Mibit", "Мибит"),
        "Megabytes" => ("MB", "МБ"),
        "Mebibytes" => ("MiB", "МиБ"),
        "Gigabits" => ("Gb", "Гбит"),
        "Gibibits" => ("Gibit", "Гибит"),
        "Gigabytes" => ("GB", "ГБ"),
        "Gibibytes" => ("GiB", "ГиБ"),
        "Terabits" => ("Tb", "Тбит"),
        "Tebibits" => ("Tibit", "Тибит"),
        "Terabytes" => ("TB", "ТБ"),
        "Tebibytes" => ("TiB", "ТиБ"),
        "Petabits" => ("Pb", "Пбит"),
        "Pebibits" => ("Pibit", "Пибит"),
        "Petabytes" => ("PB", "ПБ"),
        "Pebibytes" => ("PiB", "ПиБ"),
        "Exabits" => ("Eb", "Эбит"),
        "Exbibits" => ("Eibit", "Эибит"),
        "Exabytes" => ("EB", "ЭБ"),
        "Exbibytes" => ("EiB", "ЭиБ"),
        "Zetabits" => ("Zb", "Збит"),
        "Zebibits" => ("Zibit", "Зибит"),
        "Zetabytes" => ("ZB", "ЗБ"),
        "Zebibytes" => ("ZiB", "ЗиБ"),
        "Yottabits" => ("Yb", "Йбит"),
        "Yobibits" => ("Yibit", "Йибит"),
        "Yottabytes" => ("YB", "ЙБ"),
        "Yobibytes" => ("YiB", "ЙиБ"),
        "Atmospheres" => ("atm", "атм"),
        "Bars" => ("bar", "бар"),
        "Kilopascals" => ("kPa", "кПа"),
        "Millimeters of mercury" => ("mmHg", "мм рт. ст."),
        "Pascals" => ("Pa", "Па"),
        "Pounds per square inch" => ("psi", "фунт-сила на кв. дюйм"),
        "Degrees" => ("deg", "град."),
        "Radians" => ("rad", "рад"),
        "Gradians" => ("grad", "град"),
        _ => return (name, name),
    };
    (en, ru)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uses_upstream_factors_and_affine_temperature_conversion() {
        let foot = Category::Length
            .units()
            .iter()
            .find(|u| u.name == "Feet")
            .unwrap();
        let meter = Category::Length
            .units()
            .iter()
            .find(|u| u.name == "Meters")
            .unwrap();
        assert_eq!(foot.convert(&D::from(1), *meter), ratio("0.3048"));
        let c = Category::Temperature.units()[0];
        let f = Category::Temperature.units()[1];
        assert_eq!(c.convert(&D::from(100), f), 212);
        assert_eq!(f.convert(&D::from(-40), c), -40);
    }

    #[test]
    fn converts_reference_values_exactly() {
        let unit = |kind: Category, name: &str| {
            *kind
                .units()
                .iter()
                .find(|u| u.name == name)
                .unwrap_or_else(|| panic!("{name}"))
        };
        for (kind, from, amount, to, expected) in [
            (Category::Length, "Miles", "1", "Kilometers", "1.609344"),
            (Category::Length, "Nautical miles", "1", "Meters", "1852"),
            (Category::Length, "Feet", "3", "Yards", "1"),
            (Category::Weight, "Pounds", "1", "Kilograms", "0.45359237"),
            (Category::Weight, "Pounds", "16", "Ounces", "256"),
            (
                Category::Volume,
                "Gallons (US)",
                "1",
                "Liters",
                "3.785411784",
            ),
            (Category::Volume, "Gallons (UK)", "1", "Liters", "4.54609"),
            (
                Category::Area,
                "Acres",
                "1",
                "Square meters",
                "4046.8564224",
            ),
            (Category::Area, "Hectares", "1", "Square meters", "10000"),
            (Category::Energy, "Kilowatt-hours", "1", "Joules", "3600000"),
            (
                Category::Energy,
                "Food calories",
                "1",
                "Thermal calories",
                "1000",
            ),
            (Category::Time, "Weeks", "1", "Hours", "168"),
            (Category::Data, "Gibibytes", "1", "Megabytes", "1073.741824"),
            (Category::Data, "Bytes", "1", "Bits", "8"),
            (Category::Temperature, "Celsius", "0", "Kelvin", "273.15"),
            (
                Category::Temperature,
                "Fahrenheit",
                "212",
                "Kelvin",
                "373.15",
            ),
            (Category::Temperature, "Fahrenheit", "32", "Celsius", "0"),
            (
                Category::Speed,
                "Miles per hour",
                "1",
                "Centimeters per second",
                "44.704",
            ),
            (
                Category::Energy,
                "Electron volts",
                "1",
                "Joules",
                "1.602176634e-19",
            ),
            (
                Category::Data,
                "Yobibytes",
                "1",
                "Bytes",
                "1208925819614629174706176",
            ),
            (Category::Data, "Exbibits", "8", "Exbibytes", "1"),
        ] {
            let value = unit(kind, from).convert(&ratio(amount), unit(kind, to));
            assert_eq!(value, ratio(expected), "{amount} {from} in {to}");
        }
    }

    #[test]
    fn follows_unit_definitions_that_are_not_finite_decimals() {
        let unit = |kind: Category, name: &str| {
            *kind
                .units()
                .iter()
                .find(|u| u.name == name)
                .unwrap_or_else(|| panic!("{name}"))
        };
        for (kind, from, amount, to, expected) in [
            (
                Category::Speed,
                "Kilometers per hour",
                "3.6",
                "Meters per second",
                "1",
            ),
            (
                Category::Speed,
                "Knots",
                "1",
                "Kilometers per hour",
                "1.852",
            ),
            (
                Category::Speed,
                "Miles per hour",
                "100",
                "Kilometers per hour",
                "160.9344",
            ),
            (Category::Pressure, "Atmospheres", "1", "Pascals", "101325"),
            (Category::Pressure, "Bars", "1", "Kilopascals", "100"),
            (
                Category::Pressure,
                "Millimeters of mercury",
                "1",
                "Pascals",
                "133.322387415",
            ),
            (
                Category::Pressure,
                "Pounds per square inch",
                "1",
                "Pascals",
                "6894.757293168361336722673445346890693781",
            ),
            (Category::Area, "Pyeong", "121", "Square meters", "400"),
            (
                Category::Volume,
                "Teaspoons (UK)",
                "48",
                "Fluid ounces (UK)",
                "10",
            ),
            (
                Category::Power,
                "Horsepower (US)",
                "1",
                "Foot-pounds/minute",
                "33000",
            ),
        ] {
            let value = unit(kind, from).convert(&ratio(amount), unit(kind, to));
            assert!(
                (&value - ratio(expected)).abs() < ratio("1e-30"),
                "{amount} {from} in {to}: {value}"
            );
        }
    }

    #[test]
    fn all_unit_pairs_round_trip() {
        let mut pairs = 0;
        for kind in &Category::ALL {
            let units = kind.units();
            let (i, j) = kind.default_units();
            assert!(i != j && i < units.len() && j < units.len());
            println!(
                "{kind:?}: {} units, {} pairs",
                units.len(),
                units.len().pow(2)
            );
            for from in units {
                for to in units {
                    pairs += 1;
                    for x in [0., 0.000001, 1., 7., 12345.678, 1e10] {
                        let x = ratio(&x.to_string());
                        let converted = from.convert(&x, *to);
                        let back = to.convert(&converted, *from);
                        assert!(
                            (&x - back).abs() < ratio("1e-60"),
                            "{} {} {x}",
                            from.name,
                            to.name
                        );
                        assert!(!format::converted(&converted, &x.to_string()).is_empty());
                    }
                }
            }
        }
        println!("unit pairs={pairs}");
    }

    #[test]
    fn suggests_nearby_units_and_converts_time() {
        let suggestions = Category::Time.suggestions(4, 3, &D::from(1));
        let short: Vec<_> = suggestions[..3]
            .iter()
            .map(|(text, unit)| (text.as_str(), unit.abbreviations().0))
            .collect();
        assert_eq!(short, [("0.04", "d"), ("0.01", "wk"), ("3600", "s")]);
        for (i, seconds) in [1e-6, 1e-3, 1., 60., 3600., 86400., 604800., 31557600.]
            .into_iter()
            .enumerate()
        {
            assert_eq!(
                TIME[i].convert(&D::from(1), TIME[2]),
                ratio(&seconds.to_string())
            );
        }
    }

    #[test]
    fn finds_units_by_name_or_short_form() {
        let names = |text| {
            find(text)
                .into_iter()
                .map(|(category, unit)| (category, unit.name))
                .collect::<Vec<_>>()
        };
        assert_eq!(names("km"), [(Category::Length, "Kilometers")]);
        assert_eq!(names("MB"), [(Category::Data, "Megabytes")]);
        assert_eq!(names("Mb"), [(Category::Data, "Megabits")]);
        assert_eq!(names("F"), [(Category::Temperature, "Fahrenheit")]);
        assert_eq!(names("KILOMETERS"), [(Category::Length, "Kilometers")]);
        assert_eq!(names("мл"), [(Category::Volume, "Milliliters")]);
        assert_eq!(
            names("mmHg"),
            [(Category::Pressure, "Millimeters of mercury")]
        );
        assert!(names("parsec").is_empty());
        assert_eq!(names("ct"), [(Category::Weight, "Carats")]);
        assert_eq!(names("ТБ"), [(Category::Data, "Terabytes")]);
        assert_eq!(names("mile"), [(Category::Length, "Miles")]);
        assert_eq!(names("gal"), [(Category::Volume, "Gallons (US)")]);
        assert_eq!(names("m2"), [(Category::Area, "Square meters")]);
        assert_eq!(names("lbs"), [(Category::Weight, "Pounds")]);
        assert_eq!(names("h"), [(Category::Time, "Hours")]);
    }

    #[test]
    fn short_forms_name_one_unit_each() {
        for category in Category::ALL {
            for &unit in category.units() {
                let (english, russian) = unit.abbreviations();
                for short in [english, russian] {
                    let found = find(short);
                    assert_eq!(found, [(category, unit)], "{short}");
                }
            }
        }
    }
}
