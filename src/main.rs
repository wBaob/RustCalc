use std::io::{self, BufRead, IsTerminal, Write};
use std::process::ExitCode;
use std::str::Chars;

const HELP: &str = "Калькулятор поддерживает +, -, *, /, %, ^ и скобки. % — остаток от деления.\n\
                    Введите выражение (например, (2 + 3) * 4) или «выход».\n\
                    Пример запуска с аргументом — calculator \"(2 + 3) * 4\".";
const POWER_PRECEDENCE: u8 = 5;
const MAX_NESTING: usize = 128;

struct Parser<'a> {
    input: Chars<'a>,
}

impl Parser<'_> {
    fn peek(&mut self) -> Option<char> {
        while self
            .input
            .clone()
            .next()
            .is_some_and(|ch| ch.is_whitespace())
        {
            self.input.next();
        }
        self.input.clone().next()
    }

    fn expression(&mut self, min_precedence: u8, depth: usize) -> Result<f64, String> {
        if depth >= MAX_NESTING {
            return Err("Слишком много вложенных операций.".into());
        }

        let mut left = match self.peek() {
            Some('+') => {
                self.input.next();
                self.expression(POWER_PRECEDENCE, depth + 1)?
            }
            Some('-' | '−') => {
                self.input.next();
                -self.expression(POWER_PRECEDENCE, depth + 1)?
            }
            Some('(') => {
                self.input.next();
                let value = self.expression(0, depth + 1)?;
                if self.peek() != Some(')') {
                    return Err("Ожидалась закрывающая скобка «)».".into());
                }
                self.input.next();
                value
            }
            Some('0'..='9' | '.' | ',') => self.number()?,
            Some(ch) => return Err(format!("Ожидалось число или «(», получено «{ch}».")),
            None => return Err("Ожидалось число или «(», но выражение закончилось.".into()),
        };

        while let Some(operator) = self.peek() {
            // Equal binding powers make exponentiation right-associative.
            let (precedence, right_precedence) = match operator {
                '+' | '-' | '−' => (1, 2),
                '*' | '×' | '/' | '÷' | '%' => (3, 4),
                '^' => (POWER_PRECEDENCE, POWER_PRECEDENCE),
                _ => break,
            };
            if precedence < min_precedence {
                break;
            }
            self.input.next();
            let right = self.expression(right_precedence, depth + 1)?;
            left = match operator {
                '+' => left + right,
                '-' | '−' => left - right,
                '*' | '×' => left * right,
                '/' | '÷' | '%' if right == 0.0 => return Err("Деление на ноль.".into()),
                '/' | '÷' => left / right,
                '%' => left % right,
                '^' => left.powf(right),
                _ => unreachable!(),
            };
            finite(left)?;
        }

        Ok(left)
    }

    fn number(&mut self) -> Result<f64, String> {
        let start = self.input.as_str();
        self.read_digits();
        let comma = self.input.as_str().starts_with(',');
        if comma || self.input.as_str().starts_with('.') {
            self.input.next();
            self.read_digits();
        }
        if self.input.as_str().starts_with(['e', 'E']) {
            self.input.next();
            if self.input.as_str().starts_with(['+', '-']) {
                self.input.next();
            }
            self.read_digits();
        }
        let literal = &start[..start.len() - self.input.as_str().len()];
        let normalized;
        let literal = if comma {
            normalized = literal.replace(',', ".");
            normalized.as_str()
        } else {
            literal
        };
        let value = literal
            .parse::<f64>()
            .map_err(|_| format!("Неверная запись числа «{literal}»."))?;
        finite(value)
    }

    fn read_digits(&mut self) {
        while matches!(self.input.as_str().as_bytes().first(), Some(b'0'..=b'9')) {
            self.input.next();
        }
    }
}

fn finite(value: f64) -> Result<f64, String> {
    if value.is_nan() {
        Err("Результат не определён в действительных числах.".into())
    } else if value.is_infinite() {
        Err("Результат вышел за пределы диапазона чисел.".into())
    } else {
        Ok(value)
    }
}

fn calculate(expression: &str) -> Result<f64, String> {
    let mut parser = Parser {
        input: expression.chars(),
    };
    let value = parser.expression(0, 0)?;
    if let Some(ch) = parser.peek() {
        return Err(format!("Лишний символ «{ch}» после выражения."));
    }
    Ok(value)
}

fn report(expression: &str, stdout: &mut impl Write) -> io::Result<bool> {
    match calculate(expression) {
        Ok(value) => {
            writeln!(stdout, "{}", if value == 0.0 { 0.0 } else { value })?;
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

    #[test]
    fn applies_operator_precedence_and_associativity() {
        for (input, expected) in [
            ("2 + 3 * 4", 14.0),
            ("(2 + 3) * 4", 20.0),
            ("10 - 3 - 2", 5.0),
            ("16 / 4 / 2", 2.0),
            ("2 ^ 3 ^ 2", 512.0),
            ("-2^2", -4.0),
            ("(-2)^2", 4.0),
            ("2^-2", 0.25),
            ("20 % 6", 2.0),
        ] {
            assert_eq!(calculate(input), Ok(expected), "{input}");
        }
    }

    #[test]
    fn reads_decimal_and_scientific_notation() {
        for (input, expected) in [
            ("1,5 + .25", 1.75),
            ("1. + ,5", 1.5),
            ("1e2 + 25E-1", 102.5),
            ("1,25e+2×.5", 62.5),
            ("5e-324", f64::from_bits(1)),
            ("−6 ÷ 2 × 3", -9.0),
        ] {
            assert_eq!(calculate(input), Ok(expected), "{input}");
        }
    }

    #[test]
    fn rejects_invalid_input_and_non_finite_results() {
        for input in [
            "", "2+", "2 3", "()", "(2+3", "2+3)", "2**3", ".", "1e+", "1..2", "2x", "1/0", "1%-0",
            "(-1)^0.5", "1e400", "1e308*10",
        ] {
            assert!(calculate(input).is_err(), "{input}");
        }
    }

    #[test]
    fn limits_nesting_without_limiting_flat_expressions() {
        let nested = format!("{}1{}", "(".repeat(128), ")".repeat(128));
        assert!(calculate(&nested).is_err());
        let flat = format!("{}1", "1+".repeat(1000));
        assert_eq!(calculate(&flat), Ok(1001.0));
    }
}
