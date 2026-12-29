//! The Standard keypad: immediate left-to-right evaluation with exact decimals.

use crate::CalcError;
use crate::format::standard as format_number;
use bigdecimal::{BigDecimal as D, Zero};
use std::collections::VecDeque;

/// How many calculations a history keeps before dropping the oldest.
pub const HISTORY_LIMIT: usize = 100;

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

    /// Applies the operator, or says why the result has no value.
    pub fn apply(self, left: D, right: D) -> Result<D, CalcError> {
        let value = match self {
            Self::Add | Self::Subtract => {
                let sum = if self == Self::Add {
                    &left + &right
                } else {
                    &left - &right
                };
                // Quotients and roots keep 100 digits. When a sum cancels
                // all of them, as 1 ÷ 3 × 3 − 1 does, show 0 rather than the
                // rounding error.
                let rounded =
                    crate::precise::is_rounded(&left) || crate::precise::is_rounded(&right);
                if rounded && crate::precise::cancels(&left, &right, &sum) {
                    D::zero()
                } else {
                    sum
                }
            }
            Self::Multiply => left * right,
            Self::Divide if right.is_zero() => {
                return Err(if left.is_zero() {
                    CalcError::Undefined
                } else {
                    CalcError::DivideByZero
                });
            }
            Self::Divide => left / right,
        };
        checked(value)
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
    Waiting(D),
    Result(D),
    Error(CalcError),
}

impl Entry {
    fn value(&self) -> Option<D> {
        match self {
            Self::Editing(text) => Some(text.parse().expect("complete numeric entry")),
            Self::Empty => Some(D::zero()),
            Self::Waiting(value) | Self::Result(value) => Some(value.clone()),
            Self::Error(_) => None,
        }
    }
}

pub struct HistoryItem {
    pub expression: String,
    pub result: D,
}

#[derive(Default)]
pub struct Calculator {
    entry: Entry,
    pending: Option<(D, Operator)>,
    repeat: Option<(Operator, D)>,
    equation: String,
    unary_operand: Option<String>,
    /// Memory items, the current one first, as the memory panel lists them.
    memory: Vec<D>,
    pub history: VecDeque<HistoryItem>,
}

impl Calculator {
    /// The number on the display in ASCII, or the English error message.
    pub fn display(&self) -> String {
        match &self.entry {
            Entry::Editing(text) => text.clone(),
            Entry::Error(error) => error.english().into(),
            _ => format_number(&self.entry.value().unwrap_or_default()),
        }
    }

    /// Why the display shows no number, if it doesn't.
    pub fn error(&self) -> Option<CalcError> {
        match self.entry {
            Entry::Error(error) => Some(error),
            _ => None,
        }
    }

    pub fn equation(&self) -> &str {
        &self.equation
    }

    /// The value that MR recalls and M+ and M− change.
    pub fn memory(&self) -> Option<&D> {
        self.memory.first()
    }

    pub fn memory_items(&self) -> impl Iterator<Item = D> + '_ {
        self.memory.iter().cloned()
    }

    /// Puts back memory items in the order `memory_items` lists them.
    pub fn restore_memory(&mut self, items: impl IntoIterator<Item = D>) {
        self.memory = items.into_iter().collect();
    }

    pub fn recall_memory(&mut self, index: usize) {
        let value = self.memory_items().nth(index);
        if let Some(value) = value {
            self.begin_entry();
            self.entry = Entry::Result(value);
        }
    }

    pub fn number_for_clipboard(&self) -> Option<String> {
        self.entry.value().map(|_| self.display())
    }

    /// Shows a pasted number, read as [`crate::format::pasted_number`] does.
    pub fn paste_number(&mut self, text: &str, decimal_comma: bool) {
        if let Some(value) = crate::format::pasted_number(text, decimal_comma) {
            self.begin_entry();
            self.entry = Entry::Result(value);
        }
    }

    pub fn recall_history(&mut self, index: usize) {
        let item = &self.history[index];
        self.equation.clone_from(&item.expression);
        self.entry = Entry::Result(item.result.clone());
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
                if self.error().is_some() {
                    self.clear();
                } else if let Entry::Editing(text) = &mut self.entry {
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
            Action::MemoryClear => self.memory.clear(),
            Action::MemoryRecall => self.recall_memory(0),
            Action::MemoryAdd | Action::MemorySubtract | Action::MemoryStore => {
                self.update_memory(action);
            }
        }
    }

    fn begin_entry(&mut self) {
        self.repeat = None;
        self.unary_operand = None;
        self.equation = self
            .pending
            .clone()
            .map_or_else(String::new, |(left, operator)| {
                format!("{} {}", format_number(&left), operator.symbol())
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

    fn fail(&mut self, error: CalcError) {
        self.entry = Entry::Error(error);
        self.pending = None;
        self.repeat = None;
        self.unary_operand = None;
    }

    fn select_operator(&mut self, next: Operator) {
        let Some(value) = self.entry.value() else {
            return;
        };
        let accumulator = match self.pending.clone() {
            Some((left, _)) if matches!(self.entry, Entry::Waiting(_)) => Ok(left),
            Some((left, operator)) => operator.apply(left, value),
            None => Ok(value),
        };
        match accumulator {
            Ok(left) => {
                self.pending = Some((left.clone(), next));
                self.repeat = None;
                self.unary_operand = None;
                self.entry = Entry::Waiting(left.clone());
                self.equation = format!("{} {}", format_number(&left), next.symbol());
            }
            Err(error) => self.fail(error),
        }
    }

    fn equals(&mut self) {
        // = also dismisses an error, as in Windows Calculator.
        let Some(value) = self.entry.value() else {
            self.clear();
            return;
        };
        let (left, operator, right) = if let Some((left, operator)) = self.pending.take() {
            (left, operator, value)
        } else if let Some((operator, right)) = self.repeat.clone() {
            (value, operator, right)
        } else {
            self.equation = format!(
                "{} =",
                self.unary_operand
                    .take()
                    .unwrap_or_else(|| format_number(&value))
            );
            self.entry = Entry::Result(value);
            return;
        };

        let rhs = self
            .unary_operand
            .take()
            .unwrap_or_else(|| format_number(&right));
        self.equation = format!("{} {} {rhs} =", format_number(&left), operator.symbol());
        match operator.apply(left, right.clone()) {
            Ok(result) => {
                self.repeat = Some((operator, right));
                self.entry = Entry::Result(result.clone());
                self.history.push_back(HistoryItem {
                    expression: self.equation.clone(),
                    result,
                });
                if self.history.len() > HISTORY_LIMIT {
                    self.history.pop_front();
                }
            }
            Err(error) => self.fail(error),
        }
    }

    fn transform(&mut self, action: Action) {
        let Some(value) = self.entry.value() else {
            return;
        };
        let operand = self
            .unary_operand
            .as_deref()
            .map_or_else(|| format_number(&value), str::to_owned);
        let (expression, result) = match action {
            Action::Percent => {
                let right = Operator::Divide.apply(value, D::from(100));
                let result = match self.pending.clone() {
                    Some((left, Operator::Add | Operator::Subtract)) => {
                        right.and_then(|v| Operator::Multiply.apply(left, v))
                    }
                    Some((_, Operator::Multiply | Operator::Divide)) => right,
                    None => Ok(D::zero()),
                };
                (
                    result.as_ref().map(format_number).unwrap_or_default(),
                    result,
                )
            }
            Action::Square => (
                format!("sqr({operand})"),
                Operator::Multiply.apply(value.clone(), value),
            ),
            Action::Root => (
                format!("√({operand})"),
                value.sqrt().ok_or(CalcError::InvalidInput),
            ),
            Action::Inverse => (
                format!("1/({operand})"),
                Operator::Divide.apply(D::from(1), value),
            ),
            _ => unreachable!(),
        };
        self.equation = match self.pending.clone() {
            Some((left, operator)) => {
                format!(
                    "{} {} {expression}",
                    format_number(&left),
                    operator.symbol()
                )
            }
            None => expression.clone(),
        };
        self.unary_operand = Some(expression);
        self.repeat = None;
        match result {
            Ok(result) => self.entry = Entry::Result(result),
            Err(error) => self.fail(error),
        }
    }

    fn update_memory(&mut self, action: Action) {
        let Some(value) = self.entry.value() else {
            return;
        };
        if matches!(action, Action::MemoryStore) {
            self.memory.insert(0, value);
            return;
        }
        let previous = self.memory().cloned().unwrap_or_default();
        let updated = if matches!(action, Action::MemoryAdd) {
            Operator::Add.apply(previous, value)
        } else {
            Operator::Subtract.apply(previous, value)
        };
        match updated {
            Ok(updated) if self.memory.is_empty() => self.memory.push(updated),
            Ok(updated) => self.memory[0] = updated,
            Err(error) => self.fail(error),
        }
    }
}

fn checked(value: D) -> Result<D, CalcError> {
    let digits = value.digits();
    if value.fractional_digit_count().unsigned_abs() > 20000 || digits > 20000 {
        return Err(CalcError::Overflow);
    }
    Ok(if digits > 100 {
        value.with_prec(100).normalized()
    } else {
        value
    })
}
#[cfg(test)]
mod tests {
    use super::{Action::*, CalcError, Calculator, D, Operator::*, Zero};

    #[test]
    fn exact_history_and_memory() {
        let mut c = Calculator::default();
        c.paste_number("9007199254740993", false);
        c.press(MemoryStore);
        c.press(Binary(Add));
        c.press(Digit('1'));
        c.press(Equals);
        c.recall_history(0);
        c.press(Binary(Subtract));
        c.press(MemoryRecall);
        c.press(Equals);
        assert_eq!(c.display(), "1");
    }
    #[test]
    fn decimal_operations_cancel_exactly() {
        let mut c = Calculator::default();
        for key in [
            Decimal,
            Digit('1'),
            Binary(Add),
            Decimal,
            Digit('2'),
            Binary(Subtract),
            Decimal,
            Digit('3'),
            Equals,
        ] {
            c.press(key);
        }
        assert_eq!(c.display(), "0");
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
        assert_eq!(calculator.display(), "0.3162277660168379");
        assert_eq!(calculator.equation(), "10 + √(0.1)");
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
        assert_eq!(calculator.memory(), Some(&D::zero()));
        calculator.press(MemoryClear);
        assert_eq!(calculator.memory(), None);
    }

    #[test]
    fn recovers_from_a_division_error_and_keeps_the_left_operand_on_clear_entry() {
        let mut calculator = Calculator::default();
        for action in [Digit('4'), Binary(Divide), Digit('0'), Equals] {
            calculator.press(action);
        }
        assert_eq!(calculator.error(), Some(CalcError::DivideByZero));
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
        assert_eq!(calculator.display(), "0.01234567901234568");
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
        assert_eq!(calculator.display(), "-2.3");
    }

    #[test]
    fn backspace_and_equals_dismiss_an_error() {
        for key in [Backspace, Equals] {
            let mut c = Calculator::default();
            for action in [Digit('1'), Binary(Divide), Digit('0'), Equals, key] {
                c.press(action);
            }
            assert_eq!(c.error(), None);
            assert_eq!(c.display(), "0");
            assert_eq!(c.equation(), "");
        }
    }

    #[test]
    fn rounding_error_cancels_to_zero() {
        let mut c = Calculator::default();
        for key in [
            Digit('1'),
            Binary(Divide),
            Digit('3'),
            Binary(Multiply),
            Digit('3'),
            Binary(Subtract),
            Digit('1'),
            Equals,
        ] {
            c.press(key);
        }
        assert_eq!(c.display(), "0");
    }
}
