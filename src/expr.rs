//! Parses calculator expressions into reverse Polish notation.
//!
//! Number literals keep their exact decimal digits, so evaluation never
//! passes through binary floating point.
//!
//! Precedence, from lowest to highest: `+ -`, `* / %`, unary `+ -`, `^`.
//! `^` is right-associative, so `2^3^2` is `2^9` and `-2^2` is `-4`.
//!
//! A multiplication sign may be left out before a parenthesis, a name or a
//! root sign, and before a number that follows a name or a parenthesis:
//! `2x`, `2pi`, `3(1+2)`, `(1+2)(3+4)` and `x 2` multiply, while `2 3` is an
//! error and `x2` is a name. The parser also reads `π`, `√x`, `∛x`, `x²`, `x³`
//! and the factorial `x!`.

use bigdecimal::BigDecimal as D;
use std::fmt;
use std::str::FromStr;

/// Deepest nesting of parentheses, signs and powers that [`Expr`] accepts.
pub const MAX_NESTING: usize = 128;
/// Most significant digits accepted in one number literal.
pub const MAX_LITERAL_DIGITS: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    Pow,
}

impl Op {
    /// Binding power and whether the operator groups to the right.
    fn precedence(self) -> (u8, bool) {
        match self {
            Self::Add | Self::Sub => (1, false),
            Self::Mul | Self::Div | Self::Rem => (2, false),
            Self::Pow => (4, true),
        }
    }
}

/// Unary signs bind tighter than `*` and looser than `^`.
const SIGN_PRECEDENCE: u8 = 3;

#[derive(Clone, Debug, PartialEq)]
pub enum Token {
    Number(D),
    Var(String),
    Negate,
    Binary(Op),
    /// A function name and its number of arguments.
    Func(String, usize),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ParseError {
    /// The expression ended where an operand was expected.
    UnexpectedEnd,
    /// A character that does not fit at this position.
    Unexpected(char),
    /// A `(` without its `)`.
    MissingCloseParen,
    /// A number literal that cannot be read, such as `1e+`.
    InvalidNumber(String),
    /// A number literal with more than [`MAX_LITERAL_DIGITS`] digits.
    NumberTooLong,
    /// Nesting deeper than [`MAX_NESTING`].
    TooDeep,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnexpectedEnd => f.write_str("expected a number or ( but the expression ended"),
            Self::Unexpected(ch) => write!(f, "unexpected character '{ch}'"),
            Self::MissingCloseParen => f.write_str("expected a closing parenthesis"),
            Self::InvalidNumber(text) => write!(f, "invalid number '{text}'"),
            Self::NumberTooLong => f.write_str("number has too many digits"),
            Self::TooDeep => f.write_str("too many nested operations"),
        }
    }
}

impl std::error::Error for ParseError {}

/// Choices that differ between the desktop app and the command line.
#[derive(Clone, Copy, Debug, Default)]
pub struct Syntax {
    /// Read `,` as a decimal separator. Function arguments are then separated
    /// only by `;`, which every syntax accepts.
    pub decimal_comma: bool,
    /// Read `0x1F`, `0o17` and `0b101` as hexadecimal, octal and binary
    /// integers. Off where `x` is a variable, so that `0x` stays `0 * x`.
    pub radix_prefixes: bool,
}

/// A parsed expression in reverse Polish notation.
#[derive(Clone, Debug, PartialEq)]
pub struct Expr {
    tokens: Vec<Token>,
}

impl Expr {
    pub fn parse(text: &str, syntax: Syntax) -> Result<Self, ParseError> {
        let mut parser = Parser {
            text,
            pos: 0,
            syntax,
            output: Vec::new(),
            after_number: false,
        };
        parser.expression(0, 0)?;
        parser.skip_whitespace();
        if let Some(ch) = parser.peek() {
            return Err(ParseError::Unexpected(ch));
        }
        Ok(Self {
            tokens: parser.output,
        })
    }

    pub fn tokens(&self) -> &[Token] {
        &self.tokens
    }

    /// Names of the variables the expression reads.
    pub fn variables(&self) -> impl Iterator<Item = &str> {
        self.tokens.iter().filter_map(|token| match token {
            Token::Var(name) => Some(name.as_str()),
            _ => None,
        })
    }
}

impl FromStr for Expr {
    type Err = ParseError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::parse(text, Syntax::default())
    }
}

struct Parser<'a> {
    text: &'a str,
    pos: usize,
    syntax: Syntax,
    output: Vec<Token>,
    /// Whether the operand just read ended with a number literal.
    after_number: bool,
}

impl Parser<'_> {
    fn rest(&self) -> &str {
        &self.text[self.pos..]
    }

    fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }

    fn bump(&mut self) {
        if let Some(ch) = self.peek() {
            self.pos += ch.len_utf8();
        }
    }

    fn skip_whitespace(&mut self) {
        while self.peek().is_some_and(char::is_whitespace) {
            self.bump();
        }
    }

    fn binary_operator(&mut self) -> Option<Op> {
        self.skip_whitespace();
        match self.peek()? {
            '+' => Some(Op::Add),
            '-' | '−' => Some(Op::Sub),
            '*' | '×' | '·' => Some(Op::Mul),
            '/' | '÷' => Some(Op::Div),
            '%' => Some(Op::Rem),
            '^' => Some(Op::Pow),
            _ => None,
        }
    }

    /// Emits tokens for operators that bind at least as tightly as `min`.
    fn expression(&mut self, min: u8, depth: usize) -> Result<(), ParseError> {
        if depth >= MAX_NESTING {
            return Err(ParseError::TooDeep);
        }
        self.operand(depth)?;
        loop {
            let (op, written) = match self.binary_operator() {
                Some(op) => (op, true),
                None if self.implied_product() => (Op::Mul, false),
                None => break,
            };
            let (precedence, right) = op.precedence();
            if precedence < min {
                break;
            }
            if written {
                self.bump();
            }
            let next = if right { precedence } else { precedence + 1 };
            self.expression(next, depth + 1)?;
            self.output.push(Token::Binary(op));
        }
        Ok(())
    }

    /// Whether the next operand follows without a written operator, as in
    /// `2x` or `(1+2)(3+4)`. A number never directly follows a number.
    fn implied_product(&mut self) -> bool {
        self.skip_whitespace();
        match self.peek() {
            Some('(' | '_' | 'π' | '√' | '∛') => true,
            Some(ch) if ch.is_ascii_alphabetic() => true,
            Some('0'..='9' | '.') => !self.after_number,
            _ => false,
        }
    }

    fn operand(&mut self, depth: usize) -> Result<(), ParseError> {
        self.skip_whitespace();
        let Some(ch) = self.peek() else {
            return Err(ParseError::UnexpectedEnd);
        };
        match ch {
            '+' | '-' | '−' => {
                self.bump();
                // The operand of a sign takes only powers: -2^2 is -(2^2).
                self.expression(SIGN_PRECEDENCE + 1, depth + 1)?;
                if ch != '+' {
                    self.output.push(Token::Negate);
                }
            }
            '√' | '∛' => {
                self.bump();
                // A root sign takes a power, like a sign: √4^2 is √(4^2).
                self.expression(SIGN_PRECEDENCE + 1, depth + 1)?;
                let name = if ch == '√' { "sqrt" } else { "cbrt" };
                self.output.push(Token::Func(name.into(), 1));
            }
            '(' => {
                self.bump();
                self.expression(0, depth + 1)?;
                self.close_paren()?;
                self.after_number = false;
            }
            'π' => {
                self.bump();
                self.output.push(Token::Var("pi".into()));
                self.after_number = false;
            }
            '0'..='9' | '.' => self.number()?,
            ',' if self.syntax.decimal_comma => self.number()?,
            ch if ch.is_ascii_alphabetic() || ch == '_' => self.name(depth)?,
            ch => return Err(ParseError::Unexpected(ch)),
        }
        self.superscripts();
        Ok(())
    }

    /// Reads `²` and `³` after an operand as powers of that operand, and `!`
    /// as its factorial.
    fn superscripts(&mut self) {
        loop {
            let exponent = match self.peek() {
                Some('²') => 2,
                Some('³') => 3,
                Some('!') => {
                    self.bump();
                    self.output.push(Token::Func("fact".into(), 1));
                    self.after_number = false;
                    continue;
                }
                _ => return,
            };
            self.bump();
            self.output.push(Token::Number(D::from(exponent)));
            self.output.push(Token::Binary(Op::Pow));
            self.after_number = false;
        }
    }

    /// Reads an integer with a `0x`, `0o` or `0b` prefix, if one starts here.
    fn prefixed_integer(&mut self) -> Result<bool, ParseError> {
        let rest = self.rest().as_bytes();
        let radix = match (rest.first(), rest.get(1)) {
            (Some(b'0'), Some(b'x' | b'X')) => 16,
            (Some(b'0'), Some(b'o' | b'O')) => 8,
            (Some(b'0'), Some(b'b' | b'B')) => 2,
            _ => return Ok(false),
        };
        let digits = rest[2..]
            .iter()
            .take_while(|b| b.is_ascii_alphanumeric() || **b == b'_')
            .count();
        let literal = &self.text[self.pos..self.pos + 2 + digits];
        let body: String = literal[2..].chars().filter(|&c| c != '_').collect();
        if body.is_empty() || !body.chars().all(|c| c.is_digit(radix)) {
            return Err(ParseError::InvalidNumber(literal.to_owned()));
        }
        if body.len() > MAX_LITERAL_DIGITS {
            return Err(ParseError::NumberTooLong);
        }
        let value = bigdecimal::num_bigint::BigInt::parse_bytes(body.as_bytes(), radix)
            .ok_or_else(|| ParseError::InvalidNumber(literal.to_owned()))?;
        self.pos += 2 + digits;
        self.output.push(Token::Number(D::from(value)));
        self.after_number = true;
        Ok(true)
    }

    fn close_paren(&mut self) -> Result<(), ParseError> {
        self.skip_whitespace();
        if self.peek() == Some(')') {
            self.bump();
            Ok(())
        } else {
            Err(ParseError::MissingCloseParen)
        }
    }

    fn name(&mut self, depth: usize) -> Result<(), ParseError> {
        let start = self.pos;
        while self
            .peek()
            .is_some_and(|ch| ch.is_ascii_alphanumeric() || ch == '_')
        {
            self.bump();
        }
        let name = self.text[start..self.pos].to_owned();
        self.after_number = false;
        self.skip_whitespace();
        if self.peek() != Some('(') {
            self.output.push(Token::Var(name));
            return Ok(());
        }
        self.bump();
        self.skip_whitespace();
        if self.peek() == Some(')') {
            self.bump();
            self.output.push(Token::Func(name, 0));
            return Ok(());
        }
        let mut arguments = 1;
        self.expression(0, depth + 1)?;
        loop {
            self.skip_whitespace();
            let separator = match self.peek() {
                Some(';') => true,
                Some(',') => !self.syntax.decimal_comma,
                _ => false,
            };
            if separator {
                self.bump();
                self.expression(0, depth + 1)?;
                arguments += 1;
            } else {
                break;
            }
        }
        self.close_paren()?;
        self.output.push(Token::Func(name, arguments));
        self.after_number = false;
        Ok(())
    }

    /// Skips ASCII digits and returns how many there were.
    fn digits(&mut self) -> usize {
        let count = self.rest().bytes().take_while(u8::is_ascii_digit).count();
        self.pos += count;
        count
    }

    fn number(&mut self) -> Result<(), ParseError> {
        if self.syntax.radix_prefixes && self.prefixed_integer()? {
            return Ok(());
        }
        let comma = self.syntax.decimal_comma;
        let start = self.pos;
        let mut digits = self.digits();
        if self
            .peek()
            .is_some_and(|ch| ch == '.' || (ch == ',' && comma))
        {
            self.bump();
            digits += self.digits();
        }
        // Read an exponent only when digits follow, so 2e stays an error.
        let rest = self.rest().as_bytes();
        if matches!(rest.first(), Some(b'e' | b'E')) {
            let sign = usize::from(matches!(rest.get(1), Some(b'+' | b'-')));
            if rest.get(1 + sign).is_some_and(u8::is_ascii_digit) {
                self.pos += 1 + sign;
                self.digits();
            }
        }
        let literal = &self.text[start..self.pos];
        if digits == 0 {
            return Err(ParseError::InvalidNumber(literal.to_owned()));
        }
        if digits > MAX_LITERAL_DIGITS {
            return Err(ParseError::NumberTooLong);
        }
        let value = literal
            .replace(',', ".")
            .parse::<D>()
            .map_err(|_| ParseError::InvalidNumber(literal.to_owned()))?;
        self.output.push(Token::Number(value));
        self.after_number = true;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rpn(text: &str) -> String {
        let expr: Expr = text.parse().unwrap();
        expr.tokens()
            .iter()
            .map(|token| match token {
                Token::Number(n) => n.to_string(),
                Token::Var(name) => name.clone(),
                Token::Negate => "neg".into(),
                Token::Binary(op) => match op {
                    Op::Add => "+",
                    Op::Sub => "-",
                    Op::Mul => "*",
                    Op::Div => "/",
                    Op::Rem => "%",
                    Op::Pow => "^",
                }
                .into(),
                Token::Func(name, n) => format!("{name}/{n}"),
            })
            .collect::<Vec<_>>()
            .join(" ")
    }

    #[test]
    fn orders_operators_like_the_previous_parser() {
        for (text, expected) in [
            ("1 + 2 * 3", "1 2 3 * +"),
            ("10 - 3 - 2", "10 3 - 2 -"),
            ("2 ^ 3 ^ 2", "2 3 2 ^ ^"),
            ("-2^2", "2 2 ^ neg"),
            ("-2*3", "2 neg 3 *"),
            ("2^-3^2", "2 3 2 ^ neg ^"),
            ("2--3", "2 3 neg -"),
            ("+4", "4"),
            ("(1 + 2) % 4", "1 2 + 4 %"),
            ("sin(x) + pi", "x sin/1 pi +"),
            ("logbase(8, 2)", "8 2 logbase/2"),
            ("sqrt (2)", "2 sqrt/1"),
            ("6 ÷ 2 × 3 − 1", "6 2 / 3 * 1 -"),
        ] {
            assert_eq!(rpn(text), expected, "{text}");
        }
    }

    #[test]
    fn keeps_literal_digits_exactly() {
        for (text, expected) in [
            ("9007199254740993", "9007199254740993"),
            ("0.1", "0.1"),
            (".5", "0.5"),
            ("1.", "1"),
            ("1e2", "1E+2"),
            ("25E-1", "2.5"),
        ] {
            let expr: Expr = text.parse().unwrap();
            let Token::Number(n) = &expr.tokens()[0] else {
                panic!("{text}");
            };
            assert_eq!(n, &expected.parse::<D>().unwrap(), "{text}");
        }
    }

    #[test]
    fn reads_decimal_commas_only_when_asked() {
        let comma = Syntax {
            decimal_comma: true,
            ..Syntax::default()
        };
        let expr = Expr::parse("1,5 + ,5", comma).unwrap();
        assert_eq!(
            expr.tokens()[..2],
            [
                Token::Number("1.5".parse().unwrap()),
                Token::Number("0.5".parse().unwrap())
            ]
        );
        assert!("1,5".parse::<Expr>().is_err());
        assert!(Expr::parse("logbase(8, 2)", comma).is_err());
        assert_eq!(
            Expr::parse("logbase(8; 2,5)", comma).unwrap().tokens()[2],
            Token::Func("logbase".into(), 2)
        );
        assert_eq!(
            Expr::parse("root(8; 3)", Syntax::default()),
            Expr::parse("root(8, 3)", Syntax::default())
        );
    }

    #[test]
    fn rejects_malformed_expressions() {
        for (text, error) in [
            ("", ParseError::UnexpectedEnd),
            ("2+", ParseError::UnexpectedEnd),
            ("2 3", ParseError::Unexpected('3')),
            ("()", ParseError::Unexpected(')')),
            ("(2+3", ParseError::MissingCloseParen),
            ("2+3)", ParseError::Unexpected(')')),
            ("2**3", ParseError::Unexpected('*')),
            (".", ParseError::InvalidNumber(".".into())),
            ("1e+", ParseError::UnexpectedEnd),
            ("1..2", ParseError::Unexpected('.')),
            ("2 3", ParseError::Unexpected('3')),
            ("2.5 .5", ParseError::Unexpected('.')),
            ("f(1,)", ParseError::Unexpected(')')),
            ("√", ParseError::UnexpectedEnd),
            ("²", ParseError::Unexpected('²')),
        ] {
            assert_eq!(text.parse::<Expr>(), Err(error), "{text}");
        }
    }

    #[test]
    fn reads_implied_products_and_math_symbols() {
        for (text, expected) in [
            ("2x", "2 x *"),
            ("2pi", "2 pi *"),
            ("2π", "2 pi *"),
            ("2e", "2 e *"),
            ("2e3x", "2000 x *"),
            ("3(1+2)", "3 1 2 + *"),
            ("(1+2)(3+4)", "1 2 + 3 4 + *"),
            ("(2)3", "2 3 *"),
            ("x 2", "x 2 *"),
            ("log2(8)", "8 log2/1"),
            ("2 sqrt(4)", "2 4 sqrt/1 *"),
            ("-2x", "2 neg x *"),
            ("2x^2", "2 x 2 ^ *"),
            ("1/2x", "1 2 / x *"),
            ("√4", "4 sqrt/1"),
            ("2√9", "2 9 sqrt/1 *"),
            ("√4^2", "4 2 ^ sqrt/1"),
            ("∛8", "8 cbrt/1"),
            ("x²", "x 2 ^"),
            ("-2²", "2 2 ^ neg"),
            ("(1+2)³", "1 2 + 3 ^"),
            ("2x²", "2 x 2 ^ *"),
            ("rand()", "rand/0"),
            ("f( )", "f/0"),
        ] {
            assert_eq!(rpn(text), expected, "{text}");
        }
    }

    #[test]
    fn limits_nesting_and_literal_size() {
        let nested = format!("{}1{}", "(".repeat(MAX_NESTING), ")".repeat(MAX_NESTING));
        assert_eq!(nested.parse::<Expr>(), Err(ParseError::TooDeep));
        let flat = format!("{}1", "1+".repeat(1000));
        assert!(flat.parse::<Expr>().is_ok());
        let long = "1".repeat(MAX_LITERAL_DIGITS + 1);
        assert_eq!(long.parse::<Expr>(), Err(ParseError::NumberTooLong));
    }

    #[test]
    fn reads_factorial_signs_and_radix_prefixes() {
        assert_eq!(rpn("3!"), "3 fact/1");
        assert_eq!(rpn("2^3!"), "2 3 fact/1 ^");
        assert_eq!(rpn("-3!"), "3 fact/1 neg");
        assert_eq!(rpn("(1+2)!²"), "1 2 + fact/1 2 ^");
        // Without prefixes, 0x is a product, as Graphing needs.
        assert_eq!(rpn("0x"), "0 x *");
        let prefixes = Syntax {
            radix_prefixes: true,
            ..Syntax::default()
        };
        let parse = |text| Expr::parse(text, prefixes).map(|e| e.tokens().to_vec());
        assert_eq!(parse("0x1F"), Ok(vec![Token::Number(D::from(31))]));
        assert_eq!(parse("0b1010_1010"), Ok(vec![Token::Number(D::from(170))]));
        assert_eq!(parse("0o17"), Ok(vec![Token::Number(D::from(15))]));
        assert_eq!(
            parse("0b102"),
            Err(ParseError::InvalidNumber("0b102".into()))
        );
        assert_eq!(parse("0x"), Err(ParseError::InvalidNumber("0x".into())));
    }
}
