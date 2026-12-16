#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operator {
    Add,
    Subtract,
    Multiply,
    Divide,
}

impl Operator {
    pub fn symbol(self) -> &'static str {
        match self {
            Self::Add => "+",
            Self::Subtract => "−",
            Self::Multiply => "×",
            Self::Divide => "÷",
        }
    }

    fn apply(self, left: f64, right: f64) -> Result<f64, &'static str> {
        // Quarter units below 2^24 need at most 26 bits each. Their products
        // fit in 52 bits, and division by a power of two only shifts the exponent.
        let exact = |x: f64| x.abs() < 16_777_216.0 && (x * 4.).fract() == 0.;
        if exact(left) && exact(right) {
            match self {
                Self::Add => return Ok(left + right),
                Self::Subtract => return Ok(left - right),
                Self::Multiply => return Ok(left * right),
                Self::Divide if right != 0. && right.to_bits() & ((1_u64 << 52) - 1) == 0 => {
                    return Ok(left / right)
                }
                Self::Divide => {}
            }
        }
        self.decimal_apply(left, right)
    }

    fn decimal_apply(self, left: f64, right: f64) -> Result<f64, &'static str> {
        use bigdecimal::{BigDecimal, ToPrimitive};
        if matches!(self, Self::Divide) && right == 0.0 {
            return Err(if left == 0.0 {
                "Result is undefined"
            } else {
                "Cannot divide by zero"
            });
        }
        // Start with the shortest decimal representation of each operand.
        let decimal = |x: f64| {
            x.to_string()
                .parse::<BigDecimal>()
                .map_err(|_| "Invalid input")
        };
        let (a, b) = (decimal(left)?, decimal(right)?);
        let value = match self {
            Self::Add => a + b,
            Self::Subtract => a - b,
            Self::Multiply => a * b,
            Self::Divide => a / b,
        };
        checked(value.to_f64().ok_or("Overflow")?)
    }
}

#[derive(Clone, Copy)]
pub enum Action {
    Digit(char),
    Decimal,
    Binary(Operator),
    Equals,
    Clear,
    ClearEntry,
    Backspace,
    Negate,
    Percent,
    Square,
    Root,
    Inverse,
    MemoryClear,
    MemoryRecall,
    MemoryAdd,
    MemorySubtract,
    MemoryStore,
}

#[derive(Default)]
enum Entry {
    Editing(String),
    #[default]
    Empty,
    Waiting(f64),
    Result(f64),
    Error(&'static str),
}

impl Entry {
    fn value(&self) -> Option<f64> {
        match self {
            Self::Editing(text) => Some(text.parse().expect("complete numeric entry")),
            Self::Empty => Some(0.0),
            Self::Waiting(value) | Self::Result(value) => Some(*value),
            Self::Error(_) => None,
        }
    }
}

pub struct HistoryItem {
    pub expression: String,
    pub result: f64,
}

#[derive(Default)]
pub struct Calculator {
    entry: Entry,
    pending: Option<(f64, Operator)>,
    repeat: Option<(Operator, f64)>,
    equation: String,
    unary_operand: Option<String>,
    pub memory: Option<f64>,
    saved_memory: Vec<f64>,
    pub history: Vec<HistoryItem>,
}

impl Calculator {
    pub fn display(&self) -> String {
        match &self.entry {
            Entry::Editing(text) => text.replace('.', ",").replace('-', "−"),
            Entry::Error(message) => (*message).into(),
            _ => format_number(self.entry.value().unwrap_or_default()),
        }
    }

    pub fn equation(&self) -> &str {
        &self.equation
    }

    pub fn memory_items(&self) -> impl Iterator<Item = f64> + '_ {
        self.memory
            .into_iter()
            .chain(self.saved_memory.iter().copied())
    }

    pub fn recall_memory(&mut self, index: usize) {
        let value = self.memory_items().nth(index);
        if let Some(value) = value {
            self.begin_entry();
            self.entry = Entry::Result(value);
        }
    }

    pub fn number_for_clipboard(&self) -> Option<String> {
        self.entry.value().map(|_| self.display().replace('−', "-"))
    }

    pub fn paste_number(&mut self, text: &str) {
        let normalized = text.trim().replace(',', ".").replace('−', "-");
        if let Ok(value) = normalized.parse::<f64>() {
            if value.is_finite() {
                self.begin_entry();
                self.entry = Entry::Result(value);
            }
        }
    }

    pub fn recall_history(&mut self, index: usize) {
        let item = &self.history[index];
        self.equation.clone_from(&item.expression);
        self.entry = Entry::Result(item.result);
        self.pending = None;
        self.repeat = None;
        self.unary_operand = None;
    }

    pub fn press(&mut self, action: Action) {
        match action {
            Action::Digit(digit) => self.digit(digit),
            Action::Decimal => self.decimal(),
            Action::Binary(operator) => self.select_operator(operator),
            Action::Equals => self.equals(),
            Action::Clear => self.clear(),
            Action::ClearEntry => {
                self.begin_entry();
                self.entry = Entry::Editing("0".into());
            }
            Action::Backspace => {
                if let Entry::Editing(text) = &mut self.entry {
                    text.pop();
                    if text.is_empty() || text == "-" {
                        text.clear();
                        text.push('0');
                    }
                }
            }
            Action::Negate => self.negate(),
            Action::Percent | Action::Square | Action::Root | Action::Inverse => {
                self.transform(action);
            }
            Action::MemoryClear => {
                self.memory = None;
                self.saved_memory.clear();
            }
            Action::MemoryRecall => self.recall_memory(0),
            Action::MemoryAdd | Action::MemorySubtract | Action::MemoryStore => {
                self.update_memory(action);
            }
        }
    }

    fn begin_entry(&mut self) {
        self.repeat = None;
        self.unary_operand = None;
        self.equation = self.pending.map_or_else(String::new, |(left, operator)| {
            format!("{} {}", format_number(left), operator.symbol())
        });
    }

    fn edit(&mut self) -> &mut String {
        if !matches!(self.entry, Entry::Editing(_)) {
            self.begin_entry();
            self.entry = Entry::Editing("0".into());
        }
        let Entry::Editing(text) = &mut self.entry else {
            unreachable!();
        };
        text
    }

    fn digit(&mut self, digit: char) {
        let text = self.edit();
        if text == "0" || text == "-0" {
            text.pop();
        }
        if text.bytes().filter(u8::is_ascii_digit).count() < 16 {
            text.push(digit);
        }
    }

    fn decimal(&mut self) {
        let text = self.edit();
        if !text.contains('.') {
            text.push('.');
        }
    }

    fn negate(&mut self) {
        if matches!(
            self.entry,
            Entry::Editing(_) | Entry::Empty | Entry::Waiting(_)
        ) {
            let text = self.edit();
            if text.starts_with('-') {
                text.remove(0);
            } else {
                text.insert(0, '-');
            }
        } else if let Some(value) = self.entry.value() {
            self.begin_entry();
            self.entry = Entry::Result(-value);
        }
    }

    fn clear(&mut self) {
        self.entry = Entry::Empty;
        self.pending = None;
        self.repeat = None;
        self.unary_operand = None;
        self.equation.clear();
    }

    fn error(&mut self, message: &'static str) {
        self.entry = Entry::Error(message);
        self.pending = None;
        self.repeat = None;
        self.unary_operand = None;
    }

    fn select_operator(&mut self, next: Operator) {
        let Some(value) = self.entry.value() else {
            return;
        };
        let accumulator = match self.pending {
            Some((left, _)) if matches!(self.entry, Entry::Waiting(_)) => Ok(left),
            Some((left, operator)) => operator.apply(left, value),
            None => Ok(value),
        };
        match accumulator {
            Ok(left) => {
                self.pending = Some((left, next));
                self.repeat = None;
                self.unary_operand = None;
                self.entry = Entry::Waiting(left);
                self.equation = format!("{} {}", format_number(left), next.symbol());
            }
            Err(message) => self.error(message),
        }
    }

    fn equals(&mut self) {
        let Some(value) = self.entry.value() else {
            return;
        };
        let (left, operator, right) = if let Some((left, operator)) = self.pending.take() {
            (left, operator, value)
        } else if let Some((operator, right)) = self.repeat {
            (value, operator, right)
        } else {
            self.equation = format!(
                "{} =",
                self.unary_operand
                    .take()
                    .unwrap_or_else(|| format_number(value))
            );
            self.entry = Entry::Result(value);
            return;
        };

        let rhs = self
            .unary_operand
            .take()
            .unwrap_or_else(|| format_number(right));
        self.equation = format!("{} {} {rhs} =", format_number(left), operator.symbol());
        match operator.apply(left, right) {
            Ok(result) => {
                self.repeat = Some((operator, right));
                self.entry = Entry::Result(result);
                self.history.push(HistoryItem {
                    expression: self.equation.clone(),
                    result,
                });
                if self.history.len() > 100 {
                    self.history.remove(0);
                }
            }
            Err(message) => self.error(message),
        }
    }

    fn transform(&mut self, action: Action) {
        let Some(value) = self.entry.value() else {
            return;
        };
        let operand = self
            .unary_operand
            .as_deref()
            .map_or_else(|| format_number(value), str::to_owned);
        let (expression, result) = match action {
            Action::Percent => {
                let right = Operator::Divide.apply(value, 100.0);
                let result = match self.pending {
                    Some((left, Operator::Add | Operator::Subtract)) => {
                        right.and_then(|v| Operator::Multiply.apply(left, v))
                    }
                    Some((_, Operator::Multiply | Operator::Divide)) => right,
                    None => Ok(0.0),
                };
                (result.map(format_number).unwrap_or_default(), result)
            }
            Action::Square => (
                format!("sqr({operand})"),
                Operator::Multiply.apply(value, value),
            ),
            Action::Root => (format!("√({operand})"), checked(value.sqrt())),
            Action::Inverse => (format!("1/({operand})"), Operator::Divide.apply(1.0, value)),
            _ => unreachable!(),
        };
        self.equation = match self.pending {
            Some((left, operator)) => {
                format!("{} {} {expression}", format_number(left), operator.symbol())
            }
            None => expression.clone(),
        };
        self.unary_operand = Some(expression);
        self.repeat = None;
        match result {
            Ok(result) => self.entry = Entry::Result(result),
            Err(message) => self.error(message),
        }
    }

    fn update_memory(&mut self, action: Action) {
        let Some(value) = self.entry.value() else {
            return;
        };
        let previous = self.memory.unwrap_or(0.0);
        let updated = match action {
            Action::MemoryAdd => Operator::Add.apply(previous, value),
            Action::MemorySubtract => Operator::Subtract.apply(previous, value),
            Action::MemoryStore => {
                if let Some(previous) = self.memory {
                    self.saved_memory.insert(0, previous);
                }
                Ok(value)
            }
            _ => unreachable!(),
        };
        match updated {
            Ok(updated) => self.memory = Some(updated),
            Err(message) => self.error(message),
        }
    }
}

fn checked(value: f64) -> Result<f64, &'static str> {
    if value.is_nan() {
        Err("Invalid input")
    } else if value.is_infinite() {
        Err("Overflow")
    } else {
        Ok(value)
    }
}

pub fn format_number(value: f64) -> String {
    if value == 0.0 {
        return "0".into();
    }
    // Match the standard view's display precision while hiding representation noise.
    let scientific = format!("{value:.15e}");
    let rounded = scientific.parse::<f64>().unwrap_or(value);
    let display = if !rounded.is_finite() || rounded == 0.0 {
        format!("{value:e}")
    } else if !(1.0e-8..1.0e15).contains(&rounded.abs()) {
        format!("{rounded:e}")
    } else {
        rounded.to_string()
    };
    display.replace('.', ",").replace('-', "−")
}

#[cfg(test)]
mod tests {
    use super::{Action::*, Calculator, Operator::*};

    #[test]
    fn fast_path_matches_decimal() {
        use super::Operator::*;
        for a in [-16_777_215.75, -1., 0., 0.1, 0.25, 12.5, 16_777_216.] {
            for b in [-4., -0.25, 0., 0.1, 0.5, 3., 8., 16_777_215.75] {
                for op in [Add, Subtract, Multiply, Divide] {
                    assert_eq!(op.apply(a, b), op.decimal_apply(a, b), "{a} {op:?} {b}");
                }
            }
        }
    }

    #[test]
    fn decimal_operations_cancel_exactly() {
        use super::Operator;
        let sum = Operator::Add.apply(0.1, 0.2).unwrap();
        assert_eq!(Operator::Subtract.apply(sum, 0.3), Ok(0.));
        assert_eq!(Operator::Multiply.apply(0.1, 0.2), Ok(0.02));
        assert_eq!(Operator::Divide.apply(0.3, 0.1), Ok(3.));
    }
    #[test]
    fn displays_the_applied_percent_and_nested_root_in_the_equation() {
        let mut calculator = Calculator::default();
        for action in [Digit('1'), Digit('0'), Binary(Add), Percent] {
            calculator.press(action);
        }
        assert_eq!(calculator.display(), "1");
        assert_eq!(calculator.equation(), "10 + 1");
        calculator.press(Percent);
        calculator.press(Root);
        assert_eq!(calculator.display(), "0,3162277660168379");
        assert_eq!(calculator.equation(), "10 + √(0,1)");
    }

    #[test]
    fn chains_left_to_right_and_repeats_equals() {
        let mut calculator = Calculator::default();
        for action in [
            Digit('2'),
            Binary(Add),
            Digit('3'),
            Binary(Multiply),
            Digit('4'),
            Equals,
        ] {
            calculator.press(action);
        }
        assert_eq!(calculator.display(), "20");
        calculator.press(Equals);
        assert_eq!(calculator.display(), "80");
        assert_eq!(calculator.history.len(), 2);
        calculator.recall_history(0);
        assert_eq!(calculator.display(), "20");
    }

    #[test]
    fn handles_contextual_percentage_and_memory() {
        let mut calculator = Calculator::default();
        for action in [
            Digit('2'),
            Digit('0'),
            Digit('0'),
            Binary(Add),
            Digit('1'),
            Digit('0'),
            Percent,
            Equals,
            MemoryStore,
            Clear,
            MemoryRecall,
        ] {
            calculator.press(action);
        }
        assert_eq!(calculator.display(), "220");
        calculator.press(MemorySubtract);
        assert_eq!(calculator.memory, Some(0.0));
        calculator.press(MemoryClear);
        assert_eq!(calculator.memory, None);
    }

    #[test]
    fn recovers_from_a_division_error_and_keeps_the_left_operand_on_clear_entry() {
        let mut calculator = Calculator::default();
        for action in [Digit('4'), Binary(Divide), Digit('0'), Equals] {
            calculator.press(action);
        }
        assert_eq!(calculator.display(), "Cannot divide by zero");
        for action in [
            Digit('7'),
            Binary(Add),
            Digit('8'),
            ClearEntry,
            Digit('2'),
            Equals,
        ] {
            calculator.press(action);
        }
        assert_eq!(calculator.display(), "9");
    }

    #[test]
    fn checks_unary_functions_and_decimal_editing() {
        let mut calculator = Calculator::default();
        for action in [Digit('8'), Digit('1'), Root, Square, Inverse] {
            calculator.press(action);
        }
        assert_eq!(calculator.display(), "0,01234567901234568");
        for action in [
            Clear,
            Negate,
            Digit('2'),
            Decimal,
            Digit('3'),
            Digit('4'),
            Backspace,
        ] {
            calculator.press(action);
        }
        assert_eq!(calculator.display(), "−2,3");
    }
}
