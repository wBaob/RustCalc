//! The Programmer keypad: integer words of 8 to 64 bits in four bases, with
//! operator precedence, parentheses and bitwise operators.

use crate::CalcError;

/// A Programmer operator on words of 8 to 64 bits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    And,
    Or,
    Xor,
    Nand,
    Nor,
    Lsh,
    Rsh,
    LogicalRsh,
    Rol,
    Ror,
}

impl Op {
    /// The operator as the equation shows it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Add => "+",
            Self::Sub => "−",
            Self::Mul => "×",
            Self::Div => "÷",
            Self::Mod => "mod",
            Self::And => "AND",
            Self::Or => "OR",
            Self::Xor => "XOR",
            Self::Nand => "NAND",
            Self::Nor => "NOR",
            Self::Lsh => "«",
            Self::Rsh => "»",
            Self::LogicalRsh => ">>>",
            Self::Rol => "RoL",
            Self::Ror => "RoR",
        }
    }

    /// How tightly the operator binds, in the order Windows Calculator uses:
    /// OR and XOR, then AND, NAND and NOR, then + and −, then the rest.
    fn precedence(self) -> u8 {
        match self {
            Self::Or | Self::Xor => 0,
            Self::And | Self::Nand | Self::Nor => 1,
            Self::Add | Self::Sub => 2,
            Self::Mul
            | Self::Div
            | Self::Mod
            | Self::Lsh
            | Self::Rsh
            | Self::LogicalRsh
            | Self::Rol
            | Self::Ror => 3,
        }
    }

    /// Applies the operator to two words of `width` bits.
    pub fn apply(self, left: u64, right: u64, width: u32) -> Result<u64, CalcError> {
        let amount = (right % u64::from(width)) as u32;
        let a = signed(left, width);
        let b = signed(right, width);
        let value = match self {
            Self::Add => left.wrapping_add(right),
            Self::Sub => left.wrapping_sub(right),
            Self::Mul => left.wrapping_mul(right),
            Self::Div | Self::Mod if right == 0 => return Err(CalcError::DivideByZero),
            // Windows Calculator rejects shifts by the word size or more.
            Self::Lsh | Self::Rsh | Self::LogicalRsh if right >= u64::from(width) => {
                return Err(CalcError::Undefined);
            }
            Self::Div => a.wrapping_div(b) as u64,
            Self::Mod => a.wrapping_rem(b) as u64,
            Self::And => left & right,
            Self::Or => left | right,
            Self::Xor => left ^ right,
            Self::Nand => !(left & right),
            Self::Nor => !(left | right),
            Self::Lsh => left << amount,
            Self::Rsh => (a >> amount) as u64,
            Self::LogicalRsh => left >> amount,
            Self::Rol if amount > 0 => (left << amount) | (left >> (width - amount)),
            Self::Ror if amount > 0 => (left >> amount) | (left << (width - amount)),
            Self::Rol | Self::Ror => left,
        };
        Ok(value & mask(width))
    }
}
/// The word read as a signed two's complement number.
pub fn signed(value: u64, width: u32) -> i64 {
    ((value << (64 - width)) as i64) >> (64 - width)
}
/// The bits a word of `width` bits keeps.
pub fn mask(width: u32) -> u64 {
    u64::MAX >> (64 - width)
}

/// The state of the Programmer keypad.
#[derive(Debug)]
pub struct Programmer {
    /// The word on the display, masked to `width` bits.
    pub value: u64,
    /// The base that keys enter and the display shows: 16, 10, 8 or 2.
    pub radix: u32,
    /// The word size in bits: 8, 16, 32 or 64.
    pub width: u32,
    /// The pending operation, as the line above the display shows it.
    pub equation: String,
    pub error: Option<CalcError>,
    pub memory: Option<u64>,
    /// The right shift that » uses: arithmetic, logical or rotation.
    pub shift: Op,
    /// Operations waiting for their right operand, each binding more tightly
    /// than the one before it.
    pending: Vec<(u64, Op)>,
    repeat: Option<(u64, Op)>,
    waiting: bool,
    replace: bool,
    /// The pending operations and equation outside each open parenthesis.
    stack: Vec<(Vec<(u64, Op)>, String)>,
    /// Whether the display holds a group that `)` just closed.
    group: bool,
}

impl Default for Programmer {
    fn default() -> Self {
        Self {
            value: 0,
            radix: 10,
            width: 64,
            equation: String::new(),
            error: None,
            memory: None,
            shift: Op::Rsh,
            pending: Vec::new(),
            repeat: None,
            waiting: false,
            replace: false,
            stack: Vec::new(),
            group: false,
        }
    }
}

impl Programmer {
    /// Whether digits extend the value on the display, so C acts as CE.
    pub fn is_entering(&self) -> bool {
        self.value != 0 && !self.waiting && !self.replace
    }

    /// Flips one bit of the value, as the bit keypad does.
    pub fn toggle_bit(&mut self, bit: u32) {
        self.value ^= 1u64 << bit;
        self.group = false;
        self.error = None;
        self.waiting = false;
        self.replace = true;
        self.repeat = None;
    }

    /// Shows `value`, masked to the word size, as a finished entry.
    pub fn set_value(&mut self, value: u64) {
        self.value = value & mask(self.width);
        self.group = false;
        self.replace = true;
        self.waiting = false;
        self.error = None;
    }

    /// Shows a pasted number. Digits are read in the current base unless a
    /// `0x`, `0o` or `0b` prefix names another one (in HEX, `0b` starts a
    /// hexadecimal number). Spaces, commas and underscores are ignored and a
    /// leading minus sign negates the word. A number that doesn't fit the
    /// word size shows Overflow; text that isn't a number changes nothing.
    pub fn paste(&mut self, text: &str) -> Result<(), CalcError> {
        match parse_word(text, self.radix, self.width) {
            Ok(value) => {
                self.set_value(value);
                Ok(())
            }
            Err(CalcError::Overflow) => {
                self.error = Some(CalcError::Overflow);
                self.pending.clear();
                self.repeat = None;
                self.stack.clear();
                self.equation.clear();
                Err(CalcError::Overflow)
            }
            Err(error) => Err(error),
        }
    }

    /// Changes the word size, keeping a decimal value's sign.
    pub fn set_width(&mut self, width: u32) {
        let signed_decimal = self.radix == 10;
        let current = if signed_decimal {
            signed(self.value, self.width) as u64
        } else {
            self.value
        };
        self.width = width;
        self.stack.clear();
        self.set_value(current);
        self.pending.clear();
        self.repeat = None;
        self.equation.clear();
    }

    /// Enters a digit of the current base.
    pub fn digit(&mut self, ch: char) {
        if let Some(digit) = ch.to_digit(self.radix) {
            let had_error = self.error.take().is_some();
            if self.waiting || self.replace || had_error {
                self.value = 0;
                self.waiting = false;
                self.replace = false;
                self.repeat = None;
            }
            self.group = false;
            if self.radix == 10 {
                // Decimal words are signed, and a negated entry grows downwards.
                let value = i128::from(signed(self.value, self.width));
                let digit = i128::from(digit);
                let next = value * 10 + if value < 0 { -digit } else { digit };
                let max = i128::from(mask(self.width) >> 1);
                if (-max - 1..=max).contains(&next) {
                    self.value = next as u64 & mask(self.width);
                }
            } else if let Some(value) = self
                .value
                .checked_mul(u64::from(self.radix))
                .and_then(|v| v.checked_add(u64::from(digit)))
                .filter(|&v| v <= mask(self.width))
            {
                self.value = value;
            }
        }
    }

    /// Starts an operation with the value on the display.
    pub fn choose(&mut self, op: Op) {
        if self.error.is_some() {
            return;
        }
        // An operator pressed right after another one replaces it.
        if self.waiting
            && let Some((left, _)) = self.pending.pop()
        {
            self.value = left;
        }
        let equation = self.chain(Some(self.value));
        if !self.reduce(op.precedence()) {
            self.equation = format!("{}{equation} =", self.outer());
            return;
        }
        self.pending.push((self.value, op));
        self.equation = format!("{}{}", self.outer(), self.chain(None));
        self.group = false;
        self.waiting = true;
        self.repeat = None;
    }

    /// The pending operations as written, followed by `right`.
    fn chain(&self, right: Option<u64>) -> String {
        let word = |value| number(value, self.radix, self.width);
        self.pending
            .iter()
            .map(|&(left, op)| format!("{} {}", word(left), op.name()))
            .chain(right.map(word))
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// Applies the pending operations that bind at least as tightly as
    /// `precedence` to the value on the display. Returns false on an error.
    fn reduce(&mut self, precedence: u8) -> bool {
        while let Some(&(left, op)) = self.pending.last() {
            if op.precedence() < precedence {
                break;
            }
            self.pending.pop();
            if !self.apply(left, self.value, op) {
                return false;
            }
        }
        true
    }

    /// Shows `left op right` and keeps it for a repeated `=`.
    fn apply(&mut self, left: u64, right: u64, op: Op) -> bool {
        match op.apply(left, right, self.width) {
            Ok(value) => {
                self.set_value(value);
                self.repeat = Some((right, op));
                true
            }
            Err(error) => {
                self.error = Some(error);
                self.pending.clear();
                self.repeat = None;
                false
            }
        }
    }

    /// The equation up to the innermost open parenthesis.
    fn outer(&self) -> String {
        self.stack
            .last()
            .map_or_else(String::new, |(_, equation)| equation.clone())
    }

    fn equals(&mut self) {
        if self.error.is_some() {
            return;
        }
        if !self.pending.is_empty() {
            let equation = format!("{}{} =", self.outer(), self.chain(Some(self.value)));
            self.reduce(0);
            self.equation = equation;
        } else if let Some((right, op)) = self.repeat {
            self.equation = format!(
                "{}{} {} {} =",
                self.outer(),
                number(self.value, self.radix, self.width),
                op.name(),
                number(right, self.radix, self.width)
            );
            self.apply(self.value, right, op);
        }
    }

    /// Presses a key other than a digit, by its label.
    pub fn command(&mut self, key: &str) {
        match key {
            "(" => {
                // After a finished calculation the old equation is done with.
                let mut equation = if self.equation.ends_with('=') {
                    String::new()
                } else {
                    self.equation.clone()
                };
                if !equation.is_empty() && !equation.ends_with('(') {
                    equation.push(' ');
                }
                equation.push('(');
                self.equation.clone_from(&equation);
                self.stack
                    .push((std::mem::take(&mut self.pending), equation));
                self.group = false;
                self.value = 0;
                self.waiting = false;
                self.replace = true;
                self.repeat = None;
            }
            ")" => {
                if !self.stack.is_empty() {
                    let operand = if !self.pending.is_empty() {
                        self.equals();
                        String::new()
                    } else if self.group {
                        String::new()
                    } else {
                        number(self.value, self.radix, self.width)
                    };
                    let inner = self.equation.trim_end_matches(" =").to_owned();
                    if let Some((pending, _)) = self.stack.pop() {
                        // The finished group, as in `12 + (3 × 4)`.
                        self.equation = format!("{inner}{operand})");
                        self.pending = pending;
                        self.waiting = false;
                        self.replace = true;
                        self.repeat = None;
                        self.group = true;
                    }
                }
            }
            "=" => {
                while !self.stack.is_empty() {
                    self.command(")");
                }
                self.equals();
            }
            "CE" => {
                self.set_value(0);
                self.replace = false;
            }
            "C" => {
                self.stack.clear();
                self.set_value(0);
                self.pending.clear();
                self.repeat = None;
                self.equation.clear();
                self.replace = false;
            }
            "⌫" if !self.waiting && !self.replace && self.error.is_none() => {
                self.value = if self.radix == 10 {
                    // A word typed in another base may read as negative.
                    (signed(self.value, self.width) / 10) as u64 & mask(self.width)
                } else {
                    self.value / u64::from(self.radix)
                };
            }
            // While a decimal number is being typed, only its sign changes.
            "±" if self.radix == 10 && self.is_entering() && self.error.is_none() => {
                self.value = self.value.wrapping_neg() & mask(self.width);
            }
            "±" => self.set_value(0u64.wrapping_sub(self.value)),
            "NOT" => self.set_value(!self.value),
            "+" => self.choose(Op::Add),
            "−" | "-" => self.choose(Op::Sub),
            "×" | "*" => self.choose(Op::Mul),
            "÷" | "/" => self.choose(Op::Div),
            "%" => self.choose(Op::Mod),
            "&" | "AND" => self.choose(Op::And),
            "|" => self.choose(Op::Or),
            "^" => self.choose(Op::Xor),
            "«" | "<" => self.choose(if self.shift == Op::Ror {
                Op::Rol
            } else {
                Op::Lsh
            }),
            "»" | ">" => self.choose(self.shift),
            _ => {}
        }
    }

    /// The value in `radix`, grouped as the display shows it.
    pub fn value_in(&self, radix: u32) -> String {
        number(self.value, radix, self.width)
    }
}

/// Reads a number for a word of `width` bits, as [`Programmer::paste`] does.
pub fn parse_word(text: &str, radix: u32, width: u32) -> Result<u64, CalcError> {
    // A comma groups digits, so one before fewer than three is a decimal
    // comma, and 1,5 must not become 15.
    if text
        .trim()
        .split(',')
        .skip(1)
        .any(|run| run.chars().take_while(char::is_ascii_alphanumeric).count() < 3)
    {
        return Err(CalcError::InvalidInput);
    }
    let digits: String = text
        .trim()
        .chars()
        .filter(|c| !matches!(c, ' ' | ',' | '_' | '\u{a0}' | '\u{202f}'))
        .collect();
    let (negative, digits) = match digits.strip_prefix(['-', '−']) {
        Some(rest) => (true, rest),
        None => (false, digits.strip_prefix('+').unwrap_or(&digits)),
    };
    let lower = digits.to_ascii_lowercase();
    let (radix, digits) = if let Some(rest) = lower.strip_prefix("0x") {
        (16, rest)
    } else if let Some(rest) = lower.strip_prefix("0o") {
        (8, rest)
    } else if let Some(rest) = lower.strip_prefix("0b").filter(|_| radix != 16) {
        (2, rest)
    } else {
        (radix, lower.as_str())
    };
    if digits.is_empty() || !digits.chars().all(|c| c.is_digit(radix)) {
        return Err(CalcError::InvalidInput);
    }
    let magnitude = u128::from_str_radix(digits, radix).map_err(|_| CalcError::Overflow)?;
    let limit = u128::from(mask(width));
    let fits = if negative {
        magnitude <= (limit >> 1) + 1
    } else if radix == 10 {
        // Decimal shows signed words, as Windows Calculator does.
        magnitude <= limit >> 1
    } else {
        magnitude <= limit
    };
    if !fits {
        return Err(CalcError::Overflow);
    }
    let value = magnitude as u64;
    Ok(if negative {
        value.wrapping_neg()
    } else {
        value
    } & mask(width))
}

/// A word in `radix`: grouped digits, or a signed decimal.
pub fn number(value: u64, radix: u32, width: u32) -> String {
    let (text, grouping) = match radix {
        16 => (format!("{value:X}"), 4),
        8 => (format!("{value:o}"), 3),
        2 => (format!("{value:b}"), 4),
        _ => return signed(value, width).to_string(),
    };
    let mut output = String::new();
    for (i, ch) in text.chars().enumerate() {
        if i != 0 && (text.len() - i) % grouping == 0 {
            output.push(' ');
        }
        output.push(ch);
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wraps_signed_words_and_implements_shift_modes() {
        assert_eq!(signed(255, 8), -1);
        assert_eq!(Op::Add.apply(255, 1, 8), Ok(0));
        assert_eq!(Op::Rsh.apply(240, 2, 8), Ok(252));
        assert_eq!(Op::LogicalRsh.apply(240, 2, 8), Ok(60));
        assert_eq!(Op::Rol.apply(129, 1, 8), Ok(3));
        assert_eq!(Op::Ror.apply(3, 1, 8), Ok(129));
        assert_eq!(Op::Lsh.apply(1, 7, 8), Ok(128));
    }

    #[test]
    fn chains_operations_and_parentheses() {
        let mut p = Programmer::default();
        for key in ["1", "2"] {
            p.digit(key.chars().next().unwrap());
        }
        p.command("+");
        p.command("(");
        p.digit('3');
        p.command("×");
        p.digit('4');
        p.command(")");
        p.command("=");
        assert_eq!(p.value, 24);
        p.radix = 16;
        assert_eq!(p.value_in(16), "18");
        p.command("÷");
        p.digit('0');
        p.command("=");
        assert_eq!(p.error, Some(CalcError::DivideByZero));
        p.set_width(8);
        p.set_value(300);
        assert_eq!(p.value, 44);
        p.radix = 10;
        p.set_value(255);
        assert_eq!(p.value_in(10), "-1");
        p.toggle_bit(7);
        assert_eq!(p.value, 127);
        assert!(!p.is_entering());
    }

    #[test]
    fn shows_the_whole_expression_inside_parentheses() {
        let mut p = Programmer::default();
        for key in ["1", "2", "+", "(", "3", "×"] {
            match key.chars().next().filter(char::is_ascii_digit) {
                Some(digit) => p.digit(digit),
                None => p.command(key),
            }
        }
        assert_eq!(p.equation, "12 + (3 ×");
        p.digit('4');
        p.command(")");
        assert_eq!(p.equation, "12 + (3 × 4)");
        assert_eq!(p.value, 12);
        p.command("=");
        assert_eq!(p.equation, "12 + 12 =");
        assert_eq!(p.value, 24);
        p.command("(");
        assert_eq!(p.equation, "(");
    }

    #[test]
    fn backspace_keeps_a_negative_decimal_word_in_range() {
        let mut p = Programmer::default();
        p.set_width(8);
        p.radix = 16;
        p.command("C");
        p.digit('F');
        p.digit('F');
        p.radix = 10;
        p.command("⌫");
        assert_eq!(p.value_in(10), "0");
    }

    fn press(keys: &str) -> Programmer {
        let mut p = Programmer::default();
        for key in keys.split(' ') {
            match key.chars().next().filter(char::is_ascii_digit) {
                Some(_) => key.chars().for_each(|digit| p.digit(digit)),
                None => p.command(key),
            }
        }
        p
    }

    #[test]
    fn applies_operator_precedence() {
        for (keys, value) in [
            ("2 + 3 × 4 =", 14),
            ("2 × 3 + 4 =", 10),
            ("5 ^ 3 =", 6),
            ("1 | 2 & 3 =", 3),
            ("6 & 2 + 1 =", 2),
            ("1 + 2 < 3 =", 17),
            ("2 + 3 × ( 1 + 1 ) =", 8),
            ("2 + 3 × 4 = =", 26),
            ("( 2 + 3 ) =", 5),
            // A replaced operator keeps what was already worked out.
            ("2 + 3 × + 1 =", 6),
            ("2 + 3 + × 4 =", 20),
        ] {
            assert_eq!(press(keys).value, value, "{keys}");
        }
        assert_eq!(press("2 + 3 ×").equation, "2 + 3 ×");
        assert_eq!(press("2 + 3 ×").value, 3);
        assert_eq!(press("2 × 3 +").equation, "6 +");
        assert_eq!(press("2 + 3 × 4 =").equation, "2 + 3 × 4 =");
        assert_eq!(press("( ( 1 + 2 ) )").equation, "((1 + 2))");
        let p = press("1 ÷ 0 + 5");
        assert_eq!(p.value, 5);
        assert_eq!(p.error, None);
        assert_eq!(press("1 ÷ 0 +").error, Some(CalcError::DivideByZero));
    }

    #[test]
    fn changes_the_sign_of_a_number_being_typed() {
        let p = press("1 ± 2");
        assert_eq!(p.value_in(10), "-12");
        assert_eq!(press("12 ± ⌫").value_in(10), "-1");
        assert_eq!(press("12 ± ± 3").value_in(10), "123");
        // After a result ± starts over, as for any finished value.
        assert_eq!(press("2 + 3 = ± 7").value_in(10), "7");
        let mut p = Programmer::default();
        p.set_width(8);
        for key in ["1", "2", "±", "8", "9"] {
            match key.parse::<char>().ok().filter(char::is_ascii_digit) {
                Some(digit) => p.digit(digit),
                None => p.command(key),
            }
        }
        assert_eq!(p.value_in(10), "-128");
    }

    #[test]
    fn rejects_shifts_by_the_word_size_or_more() {
        for op in [Op::Lsh, Op::Rsh, Op::LogicalRsh] {
            assert_eq!(op.apply(1, 8, 8), Err(CalcError::Undefined));
            assert_eq!(op.apply(1, 64, 64), Err(CalcError::Undefined));
            // A negative amount is a large unsigned word.
            assert_eq!(op.apply(1, mask(8), 8), Err(CalcError::Undefined));
        }
        assert_eq!(Op::Lsh.apply(1, 63, 64), Ok(1 << 63));
    }

    #[test]
    fn reads_pasted_numbers_with_prefixes_and_reports_overflow() {
        for (text, radix, width, expected) in [
            ("255", 10, 64, Ok(255)),
            ("0x1F", 10, 64, Ok(31)),
            ("0b101", 10, 64, Ok(5)),
            ("0o17", 16, 64, Ok(15)),
            ("0b1", 16, 64, Ok(0xB1)),
            ("FF FF", 16, 16, Ok(0xFFFF)),
            ("1_000,000", 10, 64, Ok(1_000_000)),
            ("1,5", 10, 64, Err(CalcError::InvalidInput)),
            ("-1", 10, 8, Ok(255)),
            ("-128", 10, 8, Ok(128)),
            ("127", 10, 8, Ok(127)),
            ("128", 10, 8, Err(CalcError::Overflow)),
            ("300", 10, 8, Err(CalcError::Overflow)),
            ("FF", 16, 8, Ok(255)),
            ("100", 16, 8, Err(CalcError::Overflow)),
            (
                "99999999999999999999999999999999999999999",
                10,
                64,
                Err(CalcError::Overflow),
            ),
            ("12", 2, 64, Err(CalcError::InvalidInput)),
            ("abc", 10, 64, Err(CalcError::InvalidInput)),
            ("", 10, 64, Err(CalcError::InvalidInput)),
        ] {
            assert_eq!(
                parse_word(text, radix, width),
                expected,
                "{text} in base {radix}"
            );
        }
        let mut p = Programmer::default();
        p.set_width(8);
        p.set_value(5);
        assert_eq!(p.paste("300"), Err(CalcError::Overflow));
        assert_eq!(p.error, Some(CalcError::Overflow));
        p.digit('7');
        assert_eq!(p.value, 7);
        assert_eq!(p.paste("words"), Err(CalcError::InvalidInput));
        assert_eq!(p.value, 7);
    }
}
