use bigdecimal::BigDecimal as D;
use rustcalc::Angle;
use rustcalc::expr::{Expr, ParseError, Syntax};
use rustcalc::precise::{self, EvalError};
use rustcalc::units;
use std::collections::HashMap;
use std::ffi::OsString;
use std::io::{self, BufRead, IsTerminal, Write};
use std::process::ExitCode;

const HELP_RU: &str = "\
Калькулятор поддерживает +, -, *, /, %, ^ и скобки. % — остаток от деления.
Числа считаются в десятичной записи без ошибок округления, до 32 значащих цифр.
Доступны функции вроде sqrt, sin, ln, fact, gcd, nCr, round, rand() и константы pi и e.
Аргументы функций разделяются точкой с запятой: root(8; 3), logbase(8; 2).
Знак умножения можно опустить: 2pi, 3(1 + 2). Понимаются π, √, ², ³.
Запятая отделяет дробную часть: 1,5 — это полтора.
Факториал: 5! или fact(5). min, max, gcd и lcm принимают любое число аргументов.
Целые числа можно писать как 0x1F, 0o17 и 0b101, а hex(255), oct(…) и bin(…)
вокруг всей строки выводят целый результат в другой системе счисления.
Переменные: a = 5, затем a * 2. ans — последний результат.
Перевод единиц: convert 5 km mi, convert 100 °F to °C или convert 1 ГБ МБ.
Список единиц: units. Эта справка: help.
Введите выражение (например, (2 + 3) * 4) или «выход».

Запуск: rustcalc-cli [параметры] [выражение]
  --deg, --rad, --grad  единица углов (по умолчанию градусы)
  --digits N            показывать N значащих цифр, от 1 до 32
  --lang ru|en          язык сообщений
  --licenses            лицензии
  -h, --help            эта справка
  -V, --version         версия";

const HELP_EN: &str = "\
The calculator supports +, -, *, /, %, ^ and parentheses. % is the remainder.
Numbers are exact decimals, shown with up to 32 significant digits.
Functions include sqrt, sin, ln, fact, gcd, nCr, round and rand(), and the
constants pi and e. Separate function arguments with a semicolon: root(8; 3).
The multiplication sign can be left out: 2pi, 3(1 + 2). π, √, ² and ³ work too.
A comma is a decimal separator: 1,5 is one and a half.
Factorial: 5! or fact(5). min, max, gcd and lcm take any number of arguments.
Integers can be written as 0x1F, 0o17 and 0b101, and hex(255), oct(…) and
bin(…) around the whole line write a whole result in another base.
Variables: a = 5, then a * 2. ans is the last result.
Unit conversion: convert 5 km mi, convert 100 °F to °C or convert 1 GB MB.
units lists the units and help shows this text.
Enter an expression such as (2 + 3) * 4, or exit.

Usage: rustcalc-cli [options] [expression]
  --deg, --rad, --grad  angle unit (degrees by default)
  --digits N            show N significant digits, from 1 to 32
  --lang en|ru          language of messages
  --licenses            the licenses
  -h, --help            this help
  -V, --version         version";

/// Commas are decimal separators here, as in Russian: 1,5 is 1.5.
const SYNTAX: Syntax = Syntax {
    decimal_comma: true,
    radix_prefixes: true,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Lang {
    English,
    Russian,
}

impl Lang {
    /// Russian when the system's language is Russian, otherwise English.
    fn system() -> Self {
        #[cfg(windows)]
        {
            #[link(name = "kernel32")]
            unsafe extern "system" {
                fn GetUserDefaultUILanguage() -> u16;
            }
            // SAFETY: This Win32 query takes no arguments and returns a value by copy.
            // The low ten bits of LANGID identify the primary display language.
            if unsafe { GetUserDefaultUILanguage() } & 0x03ff == 0x19 {
                return Self::Russian;
            }
            Self::English
        }
        #[cfg(not(windows))]
        {
            let russian = ["LC_ALL", "LC_MESSAGES", "LANG"]
                .into_iter()
                .filter_map(std::env::var_os)
                .find(|value| !value.is_empty())
                .is_some_and(|value| value.to_string_lossy().starts_with("ru"));
            if russian {
                Self::Russian
            } else {
                Self::English
            }
        }
    }

    fn pick(self, english: &'static str, russian: &'static str) -> &'static str {
        match self {
            Self::English => english,
            Self::Russian => russian,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Options {
    lang: Lang,
    angle: Angle,
    digits: u64,
}

/// Why a line has no result.
#[derive(Debug, PartialEq)]
enum Failure {
    Parse(ParseError),
    Eval(EvalError),
    /// An assignment to a constant, a function or `ans`.
    ReservedName(String),
    /// `convert` without an amount and two units.
    ConvertUsage,
    UnknownUnit(String),
    /// `hex`, `oct` or `bin` of a number that is not whole.
    NotWhole(&'static str),
    /// `hex`, `oct` or `bin` used inside an expression.
    RadixInside(String),
    /// Two units that measure different things, such as km and kg.
    IncompatibleUnits(String, String),
}

impl Failure {
    fn message(&self, lang: Lang) -> String {
        match lang {
            Lang::Russian => self.russian(),
            Lang::English => self.english(),
        }
    }

    fn english(&self) -> String {
        let text = match self {
            Self::Parse(error) => error.to_string(),
            Self::Eval(EvalError::WrongArgumentCount { name, expected, .. }) if *expected > 1 => {
                format!(
                    "'{name}' takes {expected} arguments separated by semicolons, as in {name}(8; 3)"
                )
            }
            Self::Eval(EvalError::UnknownVariable(name)) if precise::is_function(name) => {
                format!("'{name}' is a function: put its argument in brackets, as in {name}(2)")
            }
            Self::Eval(error) => error.to_string(),
            Self::ReservedName(name) => format!("'{name}' is reserved and cannot be assigned"),
            Self::ConvertUsage => {
                "write convert, an amount and two units, as in convert 5 km mi".into()
            }
            Self::UnknownUnit(unit) => format!("unknown unit '{unit}'"),
            Self::NotWhole(name) => format!("'{name}' writes only whole numbers"),
            Self::RadixInside(name) => format!(
                "'{name}' goes around the whole line, as in {name}(200 + 55), not inside an expression"
            ),
            Self::IncompatibleUnits(from, to) => {
                format!("'{from}' and '{to}' measure different things")
            }
        };
        let mut chars = text.chars();
        chars.next().map_or_else(String::new, |first| {
            format!("{}{}.", first.to_uppercase(), chars.as_str())
        })
    }

    fn russian(&self) -> String {
        match self {
            Self::Parse(error) => match error {
                ParseError::UnexpectedEnd => {
                    "Ожидалось число или «(», но выражение закончилось.".into()
                }
                ParseError::Unexpected(ch) => format!("Неожиданный символ «{ch}»."),
                ParseError::MissingCloseParen => "Ожидалась закрывающая скобка «)».".into(),
                ParseError::InvalidNumber(literal) => {
                    format!("Неверная запись числа «{literal}».")
                }
                ParseError::NumberTooLong => "Слишком длинное число.".into(),
                ParseError::TooDeep => "Слишком много вложенных операций.".into(),
            },
            Self::Eval(error) => match error {
                EvalError::DivisionByZero => "Деление на ноль.".into(),
                EvalError::UnknownVariable(name) if precise::is_function(name) => {
                    format!(
                        "«{name}» — это функция: возьмите аргумент в скобки, например {name}(2)."
                    )
                }
                EvalError::UnknownVariable(name) => format!("Неизвестное имя «{name}»."),
                EvalError::UnknownFunction(name, _) => format!("Неизвестная функция «{name}»."),
                EvalError::WrongArgumentCount { name, expected, .. } => match expected {
                    0 => format!("Функция «{name}» вызывается без аргументов: {name}()."),
                    1 => format!("Функция «{name}» принимает один аргумент."),
                    _ => format!(
                        "Функция «{name}» принимает {expected} аргумента через точку с запятой, например {name}(8; 3)."
                    ),
                },
                EvalError::InvalidExpression => "Неверная запись выражения.".into(),
                EvalError::OutOfRange => "Результат вышел за пределы диапазона чисел.".into(),
                EvalError::Undefined => "Результат не определён в действительных числах.".into(),
            },
            Self::ReservedName(name) => {
                format!("Имя «{name}» занято, ему нельзя присвоить значение.")
            }
            Self::ConvertUsage => {
                "Напишите convert, количество и две единицы, например convert 5 km mi.".into()
            }
            Self::UnknownUnit(unit) => format!("Неизвестная единица «{unit}»."),
            Self::NotWhole(name) => format!("«{name}» записывает только целые числа."),
            Self::RadixInside(name) => format!(
                "«{name}» пишется вокруг всей строки, например {name}(200 + 55), а не внутри выражения."
            ),
            Self::IncompatibleUnits(from, to) => {
                format!("«{from}» и «{to}» измеряют разные величины.")
            }
        }
    }
}

type Found = Vec<(units::Category, units::Unit)>;

/// The parts of a `convert` line.
struct ConvertRequest {
    amount: String,
    from: String,
    to: String,
    sources: Found,
    targets: Found,
}

/// The longest run of words at the end that names a unit, and how many words
/// come before it. At least `keep` words are left before it.
fn last_unit(words: &[&str], keep: usize) -> Option<(usize, String, Found)> {
    (keep..words.len()).find_map(|start| {
        let name = words[start..].join(" ");
        let found = units::find(&name);
        (!found.is_empty()).then_some((start, name, found))
    })
}

/// Reads `amount from to`, such as `5 km mi`, `100 °F to °C` or `2 fl oz mL`.
/// The amount may be an expression, and may touch its unit, as in `5km`.
fn read_conversion(request: &str) -> Result<ConvertRequest, Failure> {
    let mut words: Vec<&str> = request.split_whitespace().collect();
    // A number written against its unit, such as 5km, becomes two words.
    for index in (0..words.len()).rev() {
        let word = words[index];
        if !units::find(word).is_empty() {
            continue;
        }
        if let Some(split) = word
            .find(|ch: char| ch.is_alphabetic() || ch == '°')
            .filter(|&split| split > 0)
        {
            let (number, unit) = word.split_at(split);
            if number.ends_with(|ch: char| ch.is_ascii_digit() || matches!(ch, '.' | ',' | ')'))
                && !units::find(unit).is_empty()
            {
                words.splice(index..=index, [number, unit]);
            }
        }
    }
    if words.len() < 3 {
        return Err(Failure::ConvertUsage);
    }
    // The amount and the source unit take at least two words.
    let (start, to, targets) =
        last_unit(&words, 2).ok_or_else(|| Failure::UnknownUnit(words[words.len() - 1].into()))?;
    words.truncate(start);
    // "to" between the units, in either language. "in" is also inches, so it
    // is a separator only after a unit.
    let separator = match words.last() {
        Some(&("to" | "в" | "->" | "=")) => true,
        Some(&"in") => last_unit(&words[..words.len() - 1], 1).is_some(),
        _ => false,
    };
    if separator && words.len() > 2 {
        words.pop();
    }
    let (start, from, sources) = last_unit(&words, 1).ok_or_else(|| {
        words
            .last()
            .filter(|_| words.len() > 1)
            .map_or(Failure::ConvertUsage, |&word| {
                Failure::UnknownUnit(word.into())
            })
    })?;
    Ok(ConvertRequest {
        amount: words[..start].join(" "),
        from,
        to,
        sources,
        targets,
    })
}

/// The units of every converter page by short form, for the `units` command.
fn unit_list(lang: Lang) -> String {
    use units::Category;
    let lines: Vec<String> = Category::ALL
        .into_iter()
        .map(|category| {
            let title = match category {
                Category::Volume => lang.pick("Volume", "Объём"),
                Category::Length => lang.pick("Length", "Длина"),
                Category::Weight => lang.pick("Weight", "Вес и масса"),
                Category::Temperature => lang.pick("Temperature", "Температура"),
                Category::Energy => lang.pick("Energy", "Энергия"),
                Category::Area => lang.pick("Area", "Площадь"),
                Category::Speed => lang.pick("Speed", "Скорость"),
                Category::Time => lang.pick("Time", "Время"),
                Category::Power => lang.pick("Power", "Мощность"),
                Category::Data => lang.pick("Data", "Данные"),
                Category::Pressure => lang.pick("Pressure", "Давление"),
                Category::Angle => lang.pick("Angle", "Угол"),
            };
            let short: Vec<&str> = category
                .units()
                .iter()
                .map(|unit| {
                    let (english, russian) = unit.abbreviations();
                    match lang {
                        Lang::English => english,
                        Lang::Russian => russian,
                    }
                })
                .collect();
            format!("{title}: {}", short.join(", "))
        })
        .collect();
    lines.join("\n")
}

/// Variables and the last result, kept between lines.
#[derive(Default)]
struct Session {
    variables: HashMap<String, D>,
    answer: Option<D>,
    stack: Vec<D>,
}

/// The names that write a result in another base, with that base and its
/// prefix.
const RADIXES: [(&str, u32, &str); 3] = [("hex", 16, "0x"), ("oct", 8, "0o"), ("bin", 2, "0b")];

/// Splits `hex(expression)`, `oct(…)` or `bin(…)`, in any case, which write a
/// whole result in another base.
fn radix_output(line: &str) -> Option<(&'static str, u32, &'static str, &str)> {
    let line = line.trim();
    RADIXES.into_iter().find_map(|(name, radix, prefix)| {
        let (head, rest) = line.split_at_checked(name.len())?;
        if !head.eq_ignore_ascii_case(name) {
            return None;
        }
        let inner = rest.trim_start().strip_prefix('(')?.strip_suffix(')')?;
        // The last bracket has to close the first one, unlike in
        // hex(1) + (2).
        let mut depth = 0usize;
        for ch in inner.chars() {
            match ch {
                '(' => depth += 1,
                ')' => depth = depth.checked_sub(1)?,
                _ => {}
            }
        }
        Some((name, radix, prefix, inner))
    })
}

/// The first number such as 1,000 that may have been meant as a thousand:
/// a comma before exactly three digits.
fn ambiguous_comma(line: &str) -> Option<&str> {
    line.split(|ch: char| !(ch.is_ascii_alphanumeric() || matches!(ch, '.' | ',' | '_')))
        .find(|word| {
            word.split_once(',').is_some_and(|(whole, fraction)| {
                let digits = |part: &str| part.bytes().all(|b| b.is_ascii_digit());
                (1..=3).contains(&whole.len())
                    && digits(whole)
                    && !whole.starts_with('0')
                    && fraction.len() == 3
                    && digits(fraction)
            })
        })
}

/// Splits `name = expression` when the left side is a plain name.
fn assignment(line: &str) -> Option<(&str, &str)> {
    let (name, expression) = line.split_once('=')?;
    let name = name.trim();
    let mut chars = name.chars();
    let first = chars.next()?;
    let plain = (first.is_ascii_alphabetic() || first == '_')
        && chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_');
    plain.then_some((name, expression))
}

impl Session {
    fn evaluate(&mut self, expression: &str, angle: Angle) -> Result<D, Failure> {
        let expr = Expr::parse(expression, SYNTAX).map_err(Failure::Parse)?;
        let (variables, answer) = (&self.variables, &self.answer);
        precise::evaluate_with(
            &expr,
            angle,
            |name| match name {
                "ans" => answer.clone(),
                _ => variables.get(name).cloned(),
            },
            &mut self.stack,
        )
        .map_err(|error| match error {
            EvalError::UnknownFunction(name, _)
                if RADIXES
                    .iter()
                    .any(|(radix, ..)| name.eq_ignore_ascii_case(radix)) =>
            {
                Failure::RadixInside(name.to_ascii_lowercase())
            }
            error => Failure::Eval(error),
        })
    }

    /// Converts `amount from to`, where the amount may be an expression.
    fn convert(&mut self, request: &str, angle: Angle) -> Result<D, Failure> {
        let ConvertRequest {
            amount,
            from,
            to,
            sources,
            targets,
        } = read_conversion(request)?;
        let (source, target) = sources
            .iter()
            .find_map(|&(category, source)| {
                targets
                    .iter()
                    .find(|(other, _)| *other == category)
                    .map(|&(_, target)| (source, target))
            })
            .ok_or(Failure::IncompatibleUnits(from, to))?;
        let value = self.evaluate(&amount, angle)?;
        Ok(source.convert(&value, target))
    }

    /// Evaluates `hex(…)`, `oct(…)` or `bin(…)` to the value and its text.
    fn in_radix(&mut self, line: &str, angle: Angle) -> Result<(D, String), Failure> {
        let (name, radix, prefix, expression) =
            radix_output(line).ok_or(Failure::Eval(EvalError::InvalidExpression))?;
        let value = self.evaluate(expression, angle)?;
        let value = precise::settle(value.clone(), value.fractional_digit_count() > 0);
        let (whole, scale) = value.normalized().into_bigint_and_exponent();
        if scale > 0 {
            return Err(Failure::NotWhole(name));
        }
        let whole =
            whole * bigdecimal::num_bigint::BigInt::from(10).pow(scale.unsigned_abs() as u32);
        let digits = whole.magnitude().to_str_radix(radix).to_uppercase();
        let sign = if whole.sign() == bigdecimal::num_bigint::Sign::Minus {
            "-"
        } else {
            ""
        };
        Ok((value, format!("{sign}{prefix}{digits}")))
    }

    /// Evaluates one line and returns the text to print.
    fn line(&mut self, line: &str, options: Options) -> Result<String, Failure> {
        let show = |value: &D| rustcalc::format::scientific_digits(value, options.digits);
        if let Some(request) = line
            .strip_prefix("convert")
            .filter(|rest| rest.starts_with(char::is_whitespace) || rest.is_empty())
        {
            let value = self.convert(request, options.angle)?;
            let text = show(&value);
            self.answer = Some(value);
            return Ok(text);
        }
        if radix_output(line).is_some() {
            let (value, text) = self.in_radix(line, options.angle)?;
            self.answer = Some(value);
            return Ok(text);
        }
        if let Some((name, expression)) = assignment(line) {
            if matches!(name, "ans" | "pi" | "e") || precise::is_function(name) {
                return Err(Failure::ReservedName(name.into()));
            }
            let (value, shown) = if radix_output(expression).is_some() {
                self.in_radix(expression, options.angle)?
            } else {
                let value = self.evaluate(expression, options.angle)?;
                let shown = show(&value);
                (value, shown)
            };
            let text = format!("{name} = {shown}");
            self.variables.insert(name.into(), value.clone());
            self.answer = Some(value);
            return Ok(text);
        }
        let value = self.evaluate(line, options.angle)?;
        let text = show(&value);
        self.answer = Some(value);
        Ok(text)
    }
}

/// What the arguments ask for.
#[derive(Debug, PartialEq)]
enum Request {
    Help,
    Version,
    Licenses,
    /// Evaluate the expression, or read lines from standard input when empty.
    Run(String),
}

fn parse_arguments(
    arguments: impl IntoIterator<Item = OsString>,
    options: &mut Options,
) -> Result<Request, String> {
    let mut words: Vec<String> = Vec::new();
    let mut arguments = arguments.into_iter();
    while let Some(argument) = arguments.next() {
        let Some(text) = argument.to_str() else {
            return Err(options
                .lang
                .pick(
                    "An argument is not valid Unicode text.",
                    "Аргумент не является текстом в Юникоде.",
                )
                .into());
        };
        // Options come first. Everything from the first other word on is
        // the expression, so -5 + 2 is read as an expression.
        if !words.is_empty() {
            words.push(text.to_owned());
            continue;
        }
        let (flag, inline) = match text.split_once('=') {
            Some((flag, value)) if flag.starts_with("--") => (flag, Some(value.to_owned())),
            _ => (text, None),
        };
        let lang = options.lang;
        let mut value = |name: &str| {
            inline
                .clone()
                .or_else(|| arguments.next()?.into_string().ok())
                .ok_or_else(|| match lang {
                    Lang::English => format!("{name} needs a value."),
                    Lang::Russian => format!("Параметру {name} нужно значение."),
                })
        };
        match flag {
            // Everything after -- is the expression.
            "--" => {
                words.extend(arguments.by_ref().map(|a| a.to_string_lossy().into_owned()));
            }
            "-h" | "--help" => return Ok(Request::Help),
            "-V" | "--version" => return Ok(Request::Version),
            "--licenses" => return Ok(Request::Licenses),
            "--deg" => options.angle = Angle::Degrees,
            "--rad" => options.angle = Angle::Radians,
            "--grad" => options.angle = Angle::Gradians,
            "--lang" => {
                options.lang = match value("--lang")?.as_str() {
                    "en" => Lang::English,
                    "ru" => Lang::Russian,
                    other => {
                        return Err(match lang {
                            Lang::English => format!("Unknown language '{other}'. Use en or ru."),
                            Lang::Russian => {
                                format!("Неизвестный язык «{other}». Выберите en или ru.")
                            }
                        });
                    }
                }
            }
            "--digits" => {
                let text = value("--digits")?;
                options.digits = text
                    .parse()
                    .ok()
                    .filter(|digits| (1..=rustcalc::format::SCIENTIFIC_DIGITS).contains(digits))
                    .ok_or_else(|| match lang {
                        Lang::English => {
                            format!("--digits takes a number from 1 to 32, not '{text}'.")
                        }
                        Lang::Russian => {
                            format!("--digits принимает число от 1 до 32, а не «{text}».")
                        }
                    })?;
            }
            _ if flag.starts_with("--") => {
                return Err(match lang {
                    Lang::English => format!("Unknown option '{flag}'. See --help."),
                    Lang::Russian => format!("Неизвестный параметр «{flag}». См. --help."),
                });
            }
            _ => words.push(text.to_owned()),
        }
    }
    Ok(Request::Run(words.join(" ")))
}

fn report(
    session: &mut Session,
    line: &str,
    options: Options,
    stdout: &mut impl Write,
) -> io::Result<bool> {
    // In English 1,000 often means a thousand, so say how it was read.
    if options.lang == Lang::English
        && let Some(number) = ambiguous_comma(line)
    {
        let read = number.replace(',', ".");
        let read = read.trim_end_matches('0').trim_end_matches('.');
        writeln!(
            io::stderr().lock(),
            "Note: {number} is read as {read}, because a comma is a decimal separator here."
        )?;
    }
    match session.line(line, options) {
        Ok(value) => {
            writeln!(stdout, "{value}")?;
            Ok(true)
        }
        Err(error) => {
            let prefix = options.lang.pick("Error", "Ошибка");
            writeln!(
                io::stderr().lock(),
                "{prefix}: {}",
                error.message(options.lang)
            )?;
            Ok(false)
        }
    }
}

/// The text of the `help` and `units` commands, if `line` is one of them.
fn command(line: &str, lang: Lang) -> Option<String> {
    match line.trim() {
        "help" | "?" | "помощь" | "справка" => {
            Some(lang.pick(HELP_EN, HELP_RU).to_owned())
        }
        "units" | "единицы" => Some(unit_list(lang)),
        _ => None,
    }
}

fn run() -> io::Result<bool> {
    let mut options = Options {
        lang: Lang::system(),
        angle: Angle::Degrees,
        digits: rustcalc::format::SCIENTIFIC_DIGITS,
    };
    let std_output = io::stdout();
    let mut stdout = std_output.lock();
    let request = match parse_arguments(std::env::args_os().skip(1), &mut options) {
        Ok(request) => request,
        Err(message) => {
            let prefix = options.lang.pick("Error", "Ошибка");
            writeln!(io::stderr().lock(), "{prefix}: {message}")?;
            return Ok(false);
        }
    };
    let help = options.lang.pick(HELP_EN, HELP_RU);
    let expression = match request {
        Request::Help => {
            writeln!(stdout, "{help}")?;
            return Ok(true);
        }
        Request::Version => {
            writeln!(stdout, "RustCalc {}", env!("CARGO_PKG_VERSION"))?;
            return Ok(true);
        }
        Request::Licenses => {
            for text in [
                include_str!("../LICENSE"),
                include_str!("../licenses/NOTICE-MICROSOFT-CALCULATOR.txt"),
                include_str!("../licenses/LICENSE-MICROSOFT-CALCULATOR"),
                rustcalc::THIRD_PARTY_LICENSES,
            ] {
                writeln!(stdout, "{text}")?;
            }
            return Ok(true);
        }
        Request::Run(expression) => expression,
    };
    let mut session = Session::default();
    if !expression.is_empty() {
        if let Some(text) = command(&expression, options.lang) {
            writeln!(stdout, "{text}")?;
            return Ok(true);
        }
        return report(&mut session, &expression, options, &mut stdout);
    }

    let stdin = io::stdin();
    let interactive = stdin.is_terminal() && std_output.is_terminal();
    if interactive {
        writeln!(stdout, "{help}")?;
    }
    let mut succeeded = true;
    let mut input = stdin.lock();
    let mut line = Vec::new();
    loop {
        if interactive {
            write!(stdout, "> ")?;
            stdout.flush()?;
        }
        line.clear();
        if input.read_until(b'\n', &mut line)? == 0 {
            break;
        }
        if line.capacity() > 64 * 1024 && line.len() <= 4096 {
            line.shrink_to(4096);
        }
        // A line in another encoding shows as an error, not as the end.
        let text = String::from_utf8_lossy(&line);
        // Windows PowerShell starts piped text with a byte order mark.
        let expression = text.trim().trim_start_matches('\u{feff}').trim();
        match expression {
            "" => continue,
            "exit" | "quit" | "выход" => break,
            _ => match command(expression, options.lang) {
                Some(text) => writeln!(stdout, "{text}")?,
                None => succeeded &= report(&mut session, expression, options, &mut stdout)?,
            },
        }
    }
    Ok(interactive || succeeded)
}

fn main() -> ExitCode {
    match run() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => ExitCode::SUCCESS,
        Err(error) => {
            let _ = writeln!(io::stderr().lock(), "I/O error: {error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RUSSIAN: Options = Options {
        lang: Lang::Russian,
        angle: Angle::Degrees,
        digits: rustcalc::format::SCIENTIFIC_DIGITS,
    };

    fn calculate(input: &str) -> Result<String, String> {
        Session::default()
            .line(input, RUSSIAN)
            .map_err(|error| error.message(Lang::Russian))
    }

    fn assert_values(cases: &[(&str, &str)]) {
        for (input, expected) in cases {
            assert_eq!(calculate(input).as_deref(), Ok(*expected), "{input}");
        }
    }

    #[test]
    fn applies_operator_precedence_and_associativity() {
        assert_values(&[
            ("2 + 3 * 4", "14"),
            ("(2 + 3) * 4", "20"),
            ("10 - 3 - 2", "5"),
            ("16 / 4 / 2", "2"),
            ("2 ^ 3 ^ 2", "512"),
            ("-2^2", "-4"),
            ("(-2)^2", "4"),
            ("2^-2", "0.25"),
            ("20 % 6", "2"),
        ]);
    }

    #[test]
    fn reads_decimal_and_scientific_notation() {
        assert_values(&[
            ("1,5 + .25", "1.75"),
            ("1. + ,5", "1.5"),
            ("1e2 + 25E-1", "102.5"),
            ("1,25e+2×.5", "62.5"),
            ("−6 ÷ 2 × 3", "-9"),
        ]);
    }

    #[test]
    fn keeps_decimal_digits_exact() {
        assert_values(&[
            ("0.1 + 0.2", "0.3"),
            ("9007199254740993 - 9007199254740992", "1"),
            ("1/3", "0.33333333333333333333333333333333"),
            ("2^100", "1267650600228229401496703205376"),
            ("1e308 * 10 / 1e309", "1"),
        ]);
    }

    #[test]
    fn evaluates_functions_and_constants() {
        assert_values(&[
            ("sqrt(16) + fact(5)", "124"),
            ("sin(30)", "0.5"),
            ("ln(e)", "1"),
            ("abs(-2,5)", "2.5"),
            ("root(8; 3)", "2"),
            ("logbase(8;2)", "3"),
            ("pow(2; 10)", "1024"),
            ("root(-8; 3) + 0,5", "-1.5"),
        ]);
        assert!(
            calculate("pi")
                .unwrap()
                .starts_with("3.14159265358979323846")
        );
    }

    #[test]
    fn evaluates_new_functions_and_symbols() {
        assert_values(&[
            ("gcd(12; 18)", "6"),
            ("lcm(4; 6)", "12"),
            ("nCr(5; 2)", "10"),
            ("nPr(5; 2)", "20"),
            ("round(2,5)", "3"),
            ("round(3,14159; 2)", "3.14"),
            ("min(3; -1) + max(3; -1)", "2"),
            ("hypot(3; 4)", "5"),
            ("atan2(1; -1)", "135"),
            ("fact(0,5)", "0.88622692545275801364908374167057"),
            ("2π", "6.283185307179586476925286766559"),
            ("√16 + 5² + ∛8", "31"),
            ("2(3 + 4)", "14"),
        ]);
        let random: D = calculate("rand()").unwrap().parse().unwrap();
        assert!(random >= <D as bigdecimal::Zero>::zero() && random < 1);
    }

    #[test]
    fn writes_other_bases_in_any_case_and_into_variables() {
        assert_values(&[
            ("HEX(255)", "0xFF"),
            ("Bin ((2 + 3))", "0b101"),
            ("a = hex(255)", "a = 0xFF"),
        ]);
        for input in [
            "hex(255) + 1",
            "hex(1) + (2)",
            "2 * Oct(8)",
            "a = 1 + bin(2)",
        ] {
            let message = calculate(input).unwrap_err();
            assert!(message.contains("вокруг всей строки"), "{input}: {message}");
        }
    }

    #[test]
    fn notices_a_comma_that_may_group_thousands() {
        for (line, found) in [
            ("1,000 + 1", Some("1,000")),
            ("2*(12,500)", Some("12,500")),
            ("root(1,728; 3)", Some("1,728")),
            ("0,125 + 1,5", None),
            ("1,0000 + 1234,567", None),
            ("a = 3,14", None),
        ] {
            assert_eq!(ambiguous_comma(line), found, "{line}");
        }
    }

    #[test]
    fn rejects_invalid_input_and_undefined_results() {
        for input in [
            "", "2+", "2 3", "()", "(2+3", "2+3)", "2**3", ".", "1e+", "1..2", "2x", "1/0", "1%-0",
            "(-1)^0.5", "x", "nope(2)", "sqrt(-1)",
        ] {
            assert!(calculate(input).is_err(), "{input}");
        }
        assert_eq!(calculate("1/0"), Err("Деление на ноль.".into()));
        assert_eq!(calculate("q"), Err("Неизвестное имя «q».".into()));
        assert_eq!(
            calculate("sin 30"),
            Err("«sin» — это функция: возьмите аргумент в скобки, например sin(2).".into())
        );
        assert_eq!(
            calculate("nope(2)"),
            Err("Неизвестная функция «nope».".into())
        );
        assert_eq!(
            calculate("root(8)"),
            Err(
                "Функция «root» принимает 2 аргумента через точку с запятой, например root(8; 3)."
                    .into()
            )
        );
        assert_eq!(
            calculate("sqrt(4; 2)"),
            Err("Функция «sqrt» принимает один аргумент.".into())
        );
    }

    #[test]
    fn writes_large_numbers_with_a_single_exponent() {
        assert_values(&[
            ("2^200", "1.6069380442589902755419620923412e+60"),
            ("10^40", "1e+40"),
            ("1e-50", "1e-50"),
            ("1/7e30", "1.4285714285714285714285714285714e-31"),
        ]);
    }

    #[test]
    fn reports_overflow_separately_from_undefined_results() {
        let overflow = Err("Результат вышел за пределы диапазона чисел.".into());
        for input in ["10^1000000", "exp(100000)", "fact(1001)"] {
            assert_eq!(calculate(input), overflow, "{input}");
        }
        assert_eq!(
            calculate("fact(-1)"),
            Err("Результат не определён в действительных числах.".into())
        );
        assert_eq!(calculate("0^-1"), Err("Деление на ноль.".into()));
    }

    #[test]
    fn limits_nesting_and_size_without_limiting_flat_expressions() {
        let nested = format!("{}1{}", "(".repeat(128), ")".repeat(128));
        assert!(calculate(&nested).is_err());
        let flat = format!("{}1", "1+".repeat(1000));
        assert_eq!(calculate(&flat).as_deref(), Ok("1001"));
        assert!(calculate(&"9".repeat(10_000)).is_err());
        assert!(calculate("10^1000000").is_err());
    }

    #[test]
    fn reads_and_writes_other_bases() {
        let mut session = Session::default();
        let mut line = |text: &str| session.line(text, RUSSIAN);
        assert_eq!(line("0x1F + 0b1"), Ok("32".into()));
        assert_eq!(line("0o17"), Ok("15".into()));
        assert_eq!(line("hex(255)"), Ok("0xFF".into()));
        assert_eq!(line("bin(ans - 250)"), Ok("0b101".into()));
        assert_eq!(line("oct(-8)"), Ok("-0o10".into()));
        assert_eq!(line("hex(1,5)"), Err(Failure::NotWhole("hex")));
        assert_eq!(line("hex(2^64)"), Ok("0x10000000000000000".into()));
        assert_eq!(line("5! + min(4; 2; 8)"), Ok("122".into()));
    }

    #[test]
    fn keeps_variables_and_the_last_answer() {
        let mut session = Session::default();
        let mut line = |text: &str| session.line(text, RUSSIAN);
        assert_eq!(line("a = 2 + 3"), Ok("a = 5".into()));
        assert_eq!(line("a * 2"), Ok("10".into()));
        assert_eq!(line("ans + 1"), Ok("11".into()));
        assert_eq!(line("rate_2 = ans / 2"), Ok("rate_2 = 5.5".into()));
        assert_eq!(line("2rate_2"), Ok("11".into()));
        assert_eq!(line("pi = 3"), Err(Failure::ReservedName("pi".into())));
        assert_eq!(line("sin = 3"), Err(Failure::ReservedName("sin".into())));
        assert_eq!(line("ans = 3"), Err(Failure::ReservedName("ans".into())));
        assert!(line("b").is_err());
        assert!(line("2 = 3").is_err());
    }

    #[test]
    fn converts_units_by_name_or_short_form() {
        assert_values(&[
            ("convert 5 km mi", "3.1068559611866698480871709218166"),
            ("convert 1 mi km", "1.609344"),
            ("convert 100 °F °C", "37.777777777777777777777777777778"),
            ("convert 2 + 3 kg g", "5000"),
            ("convert 1 ГБ МБ", "1000"),
            ("convert 1 GiB MB", "1073.741824"),
            ("convert 36 km/h m/s", "10"),
        ]);
        assert_eq!(
            calculate("convert 5 km kg"),
            Err("«km» и «kg» измеряют разные величины.".into())
        );
        assert_eq!(
            calculate("convert 5 parsec km"),
            Err("Неизвестная единица «parsec».".into())
        );
        assert_values(&[
            ("convert 5 km to mi", "3.1068559611866698480871709218166"),
            ("convert 5km mi", "3.1068559611866698480871709218166"),
            ("convert 12 in in cm", "30.48"),
            ("convert 5 in cm", "12.7"),
            ("convert 1 ft in in", "12"),
            ("convert 1 gal (US) L", "3.785411784"),
            ("convert 1 gal L", "3.785411784"),
            ("convert 2 fl oz mL", "59.147059125"),
            ("convert 1 kilometer meter", "1000"),
            ("convert 1 mile в km", "1.609344"),
            ("convert 1 ТБ ГБ", "1000"),
            ("convert (1 + 1) kg lb", "4.4092452436975516144594760269005"),
        ]);
        assert!(calculate("convert km mi").is_err());
        assert!(calculate("convert").is_err());
        let mut session = Session::default();
        session.line("convert 1 km m", RUSSIAN).unwrap();
        assert_eq!(session.line("ans / 2", RUSSIAN), Ok("500".into()));
    }

    #[test]
    fn answers_help_and_lists_units() {
        assert!(command("help", Lang::English).unwrap().contains("Usage"));
        assert!(
            command("единицы", Lang::Russian)
                .unwrap()
                .contains("мм рт. ст.")
        );
        assert_eq!(command("2+2", Lang::English), None);
    }

    #[test]
    fn reads_options_before_the_expression() {
        let parse = |words: &[&str]| {
            let mut options = RUSSIAN;
            let request = parse_arguments(words.iter().map(OsString::from), &mut options);
            (request, options)
        };
        let (request, options) = parse(&["--rad", "--digits", "5", "--lang=en", "sin(pi/6)"]);
        assert_eq!(request, Ok(Request::Run("sin(pi/6)".into())));
        assert_eq!(options.angle, Angle::Radians);
        assert_eq!(options.digits, 5);
        assert_eq!(options.lang, Lang::English);
        assert_eq!(parse(&["-V"]).0, Ok(Request::Version));
        assert_eq!(parse(&["--help"]).0, Ok(Request::Help));
        assert_eq!(
            parse(&["-5", "+", "2"]).0,
            Ok(Request::Run("-5 + 2".into()))
        );
        assert_eq!(parse(&["2", "--rad"]).0, Ok(Request::Run("2 --rad".into())));
        assert!(parse(&["--digits", "40"]).0.is_err());
        assert!(parse(&["--digits"]).0.is_err());
        assert!(parse(&["--lang", "de"]).0.is_err());
        assert_eq!(parse(&["--", "-5"]).0, Ok(Request::Run("-5".into())));
        assert!(parse(&["--nope"]).0.is_err());
    }

    #[test]
    fn writes_messages_in_english_and_rounds_to_the_requested_digits() {
        let options = Options {
            lang: Lang::English,
            angle: Angle::Radians,
            digits: 5,
        };
        let mut session = Session::default();
        assert_eq!(session.line("pi", options), Ok("3.1416".into()));
        assert_eq!(
            session
                .line("1/0", options)
                .unwrap_err()
                .message(Lang::English),
            "Division by zero."
        );
        assert_eq!(
            session
                .line("root(8)", options)
                .unwrap_err()
                .message(Lang::English),
            "'root' takes 2 arguments separated by semicolons, as in root(8; 3)."
        );
    }
}
