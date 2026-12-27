use rustcalc::Angle;
use rustcalc::expr::{Expr, ParseError, Syntax};
use rustcalc::precise::{self, EvalError};
use std::io::{self, BufRead, IsTerminal, Write};
use std::process::ExitCode;

const HELP: &str = "Калькулятор поддерживает +, -, *, /, %, ^ и скобки. % — остаток от деления.\n\
                    Числа считаются в десятичной записи без ошибок округления, до 32 значащих цифр.\n\
                    Доступны функции вроде sqrt, sin, ln, fact и константы pi и e. Углы в градусах.\n\
                    Аргументы функций разделяются точкой с запятой: root(8; 3), logbase(8; 2).\n\
                    Введите выражение (например, (2 + 3) * 4) или «выход».\n\
                    Пример запуска с аргументом — calculator \"(2 + 3) * 4\".";

/// Commas are decimal separators here, as in Russian: 1,5 is 1.5.
const SYNTAX: Syntax = Syntax {
    decimal_comma: true,
};

fn parse_message(error: ParseError) -> String {
    match error {
        ParseError::UnexpectedEnd => "Ожидалось число или «(», но выражение закончилось.".into(),
        ParseError::Unexpected(ch) => format!("Неожиданный символ «{ch}»."),
        ParseError::MissingCloseParen => "Ожидалась закрывающая скобка «)».".into(),
        ParseError::InvalidNumber(literal) => format!("Неверная запись числа «{literal}»."),
        ParseError::NumberTooLong => "Слишком длинное число.".into(),
        ParseError::TooDeep => "Слишком много вложенных операций.".into(),
    }
}

fn eval_message(error: EvalError) -> String {
    match error {
        EvalError::DivisionByZero => "Деление на ноль.".into(),
        EvalError::UnknownVariable(name) => format!("Неизвестное имя «{name}»."),
        EvalError::UnknownFunction(name, _) => format!("Неизвестная функция «{name}»."),
        EvalError::WrongArgumentCount { name, expected, .. } => {
            if expected == 1 {
                format!("Функция «{name}» принимает один аргумент.")
            } else {
                format!(
                    "Функция «{name}» принимает {expected} аргумента через точку с запятой, например {name}(8; 3)."
                )
            }
        }
        EvalError::InvalidExpression => "Неверная запись выражения.".into(),
        EvalError::OutOfRange => "Результат вышел за пределы диапазона чисел.".into(),
        EvalError::Undefined => "Результат не определён в действительных числах.".into(),
    }
}

fn calculate(expression: &str) -> Result<String, String> {
    let expr = Expr::parse(expression, SYNTAX).map_err(parse_message)?;
    let value = precise::evaluate(&expr, Angle::Degrees, None, None, &mut Vec::new())
        .map_err(eval_message)?;
    Ok(precise::display(&value))
}

fn report(expression: &str, stdout: &mut impl Write) -> io::Result<bool> {
    match calculate(expression) {
        Ok(value) => {
            writeln!(stdout, "{value}")?;
            Ok(true)
        }
        Err(error) => {
            writeln!(io::stderr().lock(), "Ошибка: {error}")?;
            Ok(false)
        }
    }
}

fn run() -> io::Result<bool> {
    let arguments: Vec<_> = std::env::args().skip(1).collect();
    let stdin = io::stdin();
    let std_output = io::stdout();
    let interactive = stdin.is_terminal() && std_output.is_terminal();
    let mut stdout = std_output.lock();

    if matches!(arguments.as_slice(), [flag] if flag == "--help" || flag == "-h") {
        writeln!(stdout, "{HELP}")?;
        return Ok(true);
    }

    if !arguments.is_empty() {
        return report(&arguments.join(" "), &mut stdout);
    }

    if interactive {
        writeln!(stdout, "{HELP}")?;
    }
    let mut succeeded = true;
    let mut input = stdin.lock();
    let mut line = String::new();
    loop {
        if interactive {
            write!(stdout, "> ")?;
            stdout.flush()?;
        }
        line.clear();
        if input.read_line(&mut line)? == 0 {
            break;
        }
        if line.capacity() > 64 * 1024 && line.len() <= 4096 {
            line.shrink_to(4096);
        }
        let expression = line.trim();
        match expression {
            "" => continue,
            "exit" | "quit" | "выход" => break,
            _ => succeeded &= report(expression, &mut stdout)?,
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
            let _ = writeln!(io::stderr().lock(), "Ошибка ввода-вывода: {error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::calculate;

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
            calculate("fact(0,5)"),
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
}
