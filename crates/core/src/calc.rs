//! The calculation in Start search: a query such as `12*(3+4)` shows its
//! result, and Enter copies it. A small recursive-descent evaluator over
//! numbers, `+ - * / ^ %` and parentheses; nothing is ever run as code.
//!
//! Bounded: at most [`MAX_LEN`] characters and [`MAX_DEPTH`] levels of
//! nesting. Anything it can't read, a division or remainder by zero, or a
//! result that isn't a finite number gives no calculation (`None`), so
//! search shows nothing for it rather than an error.
//!
//! `%` after a value is a percentage (`200*15%` is 30); between two values
//! it is the remainder (`10 % 3` is 1). `^` is a power, right to left, and
//! binds tighter than a leading minus (`-2^2` is -4), as in maths.

/// The longest query read as a calculation.
pub const MAX_LEN: usize = 200;
/// The deepest nesting of parentheses, leading signs and powers.
pub const MAX_DEPTH: usize = 32;
/// Significant digits a result is rounded to, so `0.1+0.2` shows 0.3.
const SIGNIFICANT: i32 = 12;

/// How the user's regional format writes numbers: the decimal mark and the
/// mark between groups of thousands (Windows' `LOCALE_SDECIMAL` and
/// `LOCALE_STHOUSAND`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Marks {
    pub decimal: String,
    pub group: String,
}

impl Default for Marks {
    fn default() -> Self {
        Self {
            decimal: ".".into(),
            group: ",".into(),
        }
    }
}

impl Marks {
    /// Whether `c` is read as the decimal point: the locale's mark, and a
    /// full stop too where it can't mean a group of thousands.
    fn is_decimal(&self, c: char) -> bool {
        let mut own = self.decimal.chars();
        let single = match (own.next(), own.next()) {
            (Some(mark), None) => Some(mark),
            _ => None,
        };
        single == Some(c) || (c == '.' && !self.group.contains('.'))
    }
}

/// A query that is a calculation, and its result.
#[derive(Debug, Clone, PartialEq)]
pub struct Calculation {
    /// The query as search shows it: `128 × 12`.
    pub expression: String,
    pub value: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Op {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    Pow,
}

#[derive(Debug, Clone, PartialEq)]
enum Token {
    /// A number, and how it was typed.
    Num(f64, String),
    Binary(Op),
    Neg,
    Pos,
    /// `%` after a value: a hundredth of it.
    Percent,
    Open,
    Close,
}

/// What the characters are before it is known whether a sign or `%` is
/// unary or binary.
#[derive(Debug, Clone, PartialEq)]
enum Raw {
    Num(f64, String),
    Plus,
    Minus,
    Times,
    Divide,
    Caret,
    PercentSign,
    Open,
    Close,
}

/// Reads `input` as a calculation. `None` when it is not one: no operator
/// (a bare number is not a calculation), anything it can't read, or no
/// finite result.
pub fn evaluate(input: &str, marks: &Marks) -> Option<Calculation> {
    if input.chars().count() > MAX_LEN {
        return None;
    }
    let raw = scan(input, marks)?;
    let tokens = classify(&raw)?;
    if !tokens
        .iter()
        .any(|token| matches!(token, Token::Binary(_) | Token::Percent))
    {
        return None;
    }
    let mut parser = Parser {
        tokens: &tokens,
        at: 0,
        depth: 0,
    };
    let value = parser.expression()?;
    if parser.at != tokens.len() || !value.is_finite() {
        return None;
    }
    Some(Calculation {
        expression: display(&tokens),
        value: if value == 0.0 { 0.0 } else { value },
    })
}

fn scan(input: &str, marks: &Marks) -> Option<Vec<Raw>> {
    let chars: Vec<char> = input.chars().collect();
    let mut raw = Vec::new();
    let mut at = 0;
    while let Some(&c) = chars.get(at) {
        at += 1;
        let token = match c {
            c if c.is_whitespace() => continue,
            '+' => Raw::Plus,
            '-' | '\u{2212}' => Raw::Minus,
            '*' | '\u{00D7}' => Raw::Times,
            '/' | '\u{00F7}' => Raw::Divide,
            '^' => Raw::Caret,
            '%' => Raw::PercentSign,
            '(' => Raw::Open,
            ')' => Raw::Close,
            c if c.is_ascii_digit() || marks.is_decimal(c) => {
                let start = at - 1;
                let mut end = at;
                while chars
                    .get(end)
                    .is_some_and(|&c| c.is_ascii_digit() || marks.is_decimal(c))
                {
                    end += 1;
                }
                at = end;
                let typed: String = chars.get(start..end)?.iter().collect();
                raw.push(Raw::Num(number(&typed, marks)?, typed));
                continue;
            }
            _ => return None,
        };
        raw.push(token);
    }
    Some(raw)
}

/// A number as typed: digits with at most one decimal point, and at least
/// one digit.
fn number(typed: &str, marks: &Marks) -> Option<f64> {
    let mut plain = String::with_capacity(typed.len());
    let mut points = 0;
    for c in typed.chars() {
        if c.is_ascii_digit() {
            plain.push(c);
        } else if marks.is_decimal(c) {
            points += 1;
            plain.push('.');
        } else {
            return None;
        }
    }
    if points > 1 || !plain.chars().any(|c| c.is_ascii_digit()) {
        return None;
    }
    plain.parse().ok()
}

/// Decides each sign and `%` from what comes before (and, for `%`, after).
fn classify(raw: &[Raw]) -> Option<Vec<Token>> {
    let mut tokens: Vec<Token> = Vec::with_capacity(raw.len());
    for (at, item) in raw.iter().enumerate() {
        let after_value = matches!(
            tokens.last(),
            Some(Token::Num(..) | Token::Close | Token::Percent)
        );
        let token = match item {
            Raw::Num(value, typed) => Token::Num(*value, typed.clone()),
            Raw::Open => Token::Open,
            Raw::Close => Token::Close,
            Raw::Plus if after_value => Token::Binary(Op::Add),
            Raw::Minus if after_value => Token::Binary(Op::Sub),
            Raw::Plus => Token::Pos,
            Raw::Minus => Token::Neg,
            Raw::Times if after_value => Token::Binary(Op::Mul),
            Raw::Divide if after_value => Token::Binary(Op::Div),
            Raw::Caret if after_value => Token::Binary(Op::Pow),
            Raw::PercentSign if after_value => {
                let value_next = matches!(raw.get(at + 1), Some(Raw::Num(..) | Raw::Open));
                if value_next {
                    Token::Binary(Op::Rem)
                } else {
                    Token::Percent
                }
            }
            Raw::Times | Raw::Divide | Raw::Caret | Raw::PercentSign => return None,
        };
        tokens.push(token);
    }
    Some(tokens)
}

struct Parser<'a> {
    tokens: &'a [Token],
    at: usize,
    depth: usize,
}

impl Parser<'_> {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.at)
    }

    fn deeper(&mut self) -> Option<()> {
        self.depth += 1;
        (self.depth <= MAX_DEPTH).then_some(())
    }

    /// Sums and differences of terms.
    fn expression(&mut self) -> Option<f64> {
        let mut value = self.term()?;
        while let Some(Token::Binary(op @ (Op::Add | Op::Sub))) = self.peek() {
            let op = *op;
            self.at += 1;
            let right = self.term()?;
            value = if op == Op::Add {
                value + right
            } else {
                value - right
            };
        }
        Some(value)
    }

    /// Products, quotients and remainders of signed values.
    fn term(&mut self) -> Option<f64> {
        let mut value = self.unary()?;
        while let Some(Token::Binary(op @ (Op::Mul | Op::Div | Op::Rem))) = self.peek() {
            let op = *op;
            self.at += 1;
            let right = self.unary()?;
            value = match op {
                Op::Mul => value * right,
                _ if right == 0.0 => return None,
                Op::Div => value / right,
                _ => value % right,
            };
        }
        Some(value)
    }

    /// A leading sign, then a power.
    fn unary(&mut self) -> Option<f64> {
        match self.peek() {
            Some(Token::Neg) => {
                self.at += 1;
                self.deeper()?;
                let value = self.unary()?;
                self.depth -= 1;
                Some(-value)
            }
            Some(Token::Pos) => {
                self.at += 1;
                self.deeper()?;
                let value = self.unary()?;
                self.depth -= 1;
                Some(value)
            }
            _ => self.power(),
        }
    }

    /// A value raised to a power, right to left (`2^3^2` is 2^9).
    fn power(&mut self) -> Option<f64> {
        let base = self.postfix()?;
        if !matches!(self.peek(), Some(Token::Binary(Op::Pow))) {
            return Some(base);
        }
        self.at += 1;
        self.deeper()?;
        let exponent = self.unary()?;
        self.depth -= 1;
        let value = base.powf(exponent);
        value.is_finite().then_some(value)
    }

    /// A value and any percent signs after it.
    fn postfix(&mut self) -> Option<f64> {
        let mut value = self.primary()?;
        while matches!(self.peek(), Some(Token::Percent)) {
            self.at += 1;
            value /= 100.0;
        }
        Some(value)
    }

    /// A number, or an expression in parentheses.
    fn primary(&mut self) -> Option<f64> {
        match self.peek()? {
            Token::Num(value, _) => {
                let value = *value;
                self.at += 1;
                Some(value)
            }
            Token::Open => {
                self.at += 1;
                self.deeper()?;
                let value = self.expression()?;
                if self.peek() != Some(&Token::Close) {
                    return None;
                }
                self.at += 1;
                self.depth -= 1;
                Some(value)
            }
            _ => None,
        }
    }
}

/// The query written out: numbers as typed, binary operators spaced, `×`,
/// `÷` and a minus sign for `*`, `/` and `-`.
fn display(tokens: &[Token]) -> String {
    let mut out = String::new();
    for token in tokens {
        match token {
            Token::Num(_, typed) => out.push_str(typed),
            Token::Binary(op) => {
                out.push_str(match op {
                    Op::Add => " + ",
                    Op::Sub => " \u{2212} ",
                    Op::Mul => " \u{00D7} ",
                    Op::Div => " \u{00F7} ",
                    Op::Rem => " % ",
                    Op::Pow => "^",
                });
            }
            Token::Neg => out.push('\u{2212}'),
            Token::Pos => out.push('+'),
            Token::Percent => out.push('%'),
            Token::Open => out.push('('),
            Token::Close => out.push(')'),
        }
    }
    out
}

/// The power of ten of `value`'s first significant digit (`value` finite
/// and not zero).
fn magnitude(value: f64) -> i32 {
    // A finite f64's log10 is within ±324: it fits.
    #[allow(clippy::cast_possible_truncation)]
    let exponent = value.abs().log10().floor() as i32;
    exponent
}

/// `value` written in the user's format, rounded to 12 significant digits.
/// `grouped`: thousands are grouped (for showing); without, the text is
/// for the clipboard. Very large and very small values are written with an
/// exponent (`1.5e20`).
pub fn format(value: f64, marks: &Marks, grouped: bool) -> String {
    if !value.is_finite() {
        return String::new();
    }
    if value == 0.0 {
        return "0".into();
    }
    let exponent = magnitude(value);
    if !(-9..15).contains(&exponent) {
        let digits = usize::try_from(SIGNIFICANT - 1).unwrap_or(11);
        let text = format!("{value:.digits$e}");
        let (mantissa, power) = text.split_once('e').unwrap_or((&text, "0"));
        return format!(
            "{}e{power}",
            trim_fraction(mantissa).replace('.', &marks.decimal)
        );
    }
    let decimals = usize::try_from((SIGNIFICANT - 1 - exponent).clamp(0, 20)).unwrap_or(0);
    let text = format!("{value:.decimals$}");
    let text = trim_fraction(&text);
    let (sign, digits) = text
        .strip_prefix('-')
        .map_or(("", text), |rest| ("\u{2212}", rest));
    let (whole, fraction) = digits.split_once('.').unwrap_or((digits, ""));
    let mut out = String::from(sign);
    let count = whole.len();
    for (at, digit) in whole.chars().enumerate() {
        if grouped && at > 0 && (count - at) % 3 == 0 {
            out.push_str(&marks.group);
        }
        out.push(digit);
    }
    if !fraction.is_empty() {
        out.push_str(&marks.decimal);
        out.push_str(fraction);
    }
    if !grouped {
        // The clipboard gets a plain minus that other apps read as one.
        out = out.replace('\u{2212}', "-");
    }
    out
}

/// Drops trailing zeros after a decimal point, and the point if nothing is
/// left after it.
fn trim_fraction(text: &str) -> &str {
    if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.')
    } else {
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn en() -> Marks {
        Marks::default()
    }

    fn de() -> Marks {
        Marks {
            decimal: ",".into(),
            group: ".".into(),
        }
    }

    fn fr() -> Marks {
        Marks {
            decimal: ",".into(),
            group: "\u{202F}".into(),
        }
    }

    fn value(input: &str) -> Option<f64> {
        evaluate(input, &en()).map(|calc| calc.value)
    }

    #[test]
    fn the_basics() {
        assert_eq!(value("1+2"), Some(3.0));
        assert_eq!(value("12*(3+4)"), Some(84.0));
        assert_eq!(value("128*12"), Some(1536.0));
        assert_eq!(value("10 - 4 - 3"), Some(3.0));
        assert_eq!(value("100/4/5"), Some(5.0));
        assert_eq!(value("2+3*4"), Some(14.0));
        assert_eq!(value("(2+3)*4"), Some(20.0));
        assert_eq!(value(" 7 / 2 "), Some(3.5));
    }

    #[test]
    fn powers_are_right_to_left_and_above_a_sign() {
        assert_eq!(value("2^3^2"), Some(512.0));
        assert_eq!(value("-2^2"), Some(-4.0));
        assert_eq!(value("(-2)^2"), Some(4.0));
        assert_eq!(value("2^-1"), Some(0.5));
        assert_eq!(value("2*3^2"), Some(18.0));
    }

    #[test]
    fn percent_and_remainder() {
        assert_eq!(value("200*15%"), Some(30.0));
        assert_eq!(value("50%"), Some(0.5));
        assert_eq!(value("10 % 3"), Some(1.0));
        assert_eq!(value("10%(4)"), Some(2.0));
        assert_eq!(value("10 % 0"), None);
    }

    #[test]
    fn signs() {
        assert_eq!(value("-3+5"), Some(2.0));
        assert_eq!(value("3--2"), Some(5.0));
        assert_eq!(value("+3*-2"), Some(-6.0));
        assert_eq!(value("3\u{2212}1"), Some(2.0));
        assert_eq!(value("6\u{00D7}7"), Some(42.0));
        assert_eq!(value("9\u{00F7}3"), Some(3.0));
    }

    #[test]
    fn a_bare_number_is_not_a_calculation() {
        assert_eq!(value("42"), None);
        assert_eq!(value("-42"), None);
        assert_eq!(value("(42)"), None);
        assert_eq!(value(""), None);
        assert_eq!(value("   "), None);
    }

    #[test]
    fn anything_else_is_not_one_either() {
        for input in [
            "notepad", "1+", "*2", "2**3", "(1+2", "1+2)", "1..2+1", "1+a", "2^", "()", "1 2+3",
            ".+1", "%5", "3+%", "1e5+1", "1,5+1",
        ] {
            assert_eq!(value(input), None, "{input}");
        }
    }

    #[test]
    fn division_by_zero_shows_nothing() {
        assert_eq!(value("1/0"), None);
        assert_eq!(value("0/0"), None);
        assert_eq!(value("5/(2-2)"), None);
        assert_eq!(value("0^-1"), None);
    }

    #[test]
    fn overflow_shows_nothing() {
        assert_eq!(value("10^400"), None);
        assert_eq!(value("9^9^9"), None);
    }

    #[test]
    fn bounded_in_length_and_depth() {
        let long = format!("1{}", "+1".repeat(MAX_LEN));
        assert_eq!(value(&long), None);
        let nested = format!(
            "{}1{}+1",
            "(".repeat(MAX_DEPTH + 1),
            ")".repeat(MAX_DEPTH + 1)
        );
        assert_eq!(value(&nested), None);
        let fits = format!(
            "{}1{}+1",
            "(".repeat(MAX_DEPTH - 1),
            ")".repeat(MAX_DEPTH - 1)
        );
        assert_eq!(value(&fits), Some(2.0));
        let signs = format!("{}1+1", "-".repeat(MAX_DEPTH + 1));
        assert_eq!(value(&signs), None);
        // Deep input never overflows the stack, however long.
        let deep = "(".repeat(100_000);
        assert_eq!(value(&deep), None);
    }

    #[test]
    fn decimal_marks_follow_the_locale() {
        assert_eq!(evaluate("1,5*2", &de()).map(|calc| calc.value), Some(3.0));
        // In German a full stop groups thousands: not read as a point.
        assert_eq!(evaluate("1.5*2", &de()).map(|calc| calc.value), None);
        // In French it can't, so it is read as one too.
        assert_eq!(evaluate("1.5*2", &fr()).map(|calc| calc.value), Some(3.0));
        assert_eq!(evaluate("1,5*2", &fr()).map(|calc| calc.value), Some(3.0));
        assert_eq!(value(".5*2"), Some(1.0));
    }

    #[test]
    fn the_expression_is_written_out() {
        let calc = evaluate("128*12", &en());
        assert_eq!(
            calc.map(|calc| calc.expression),
            Some("128 \u{00D7} 12".into())
        );
        let calc = evaluate("-(1.5+2)/4%", &en());
        assert_eq!(
            calc.map(|calc| calc.expression),
            Some("\u{2212}(1.5 + 2) \u{00F7} 4%".into())
        );
    }

    #[test]
    fn results_are_formatted_for_the_locale() {
        assert_eq!(format(1536.0, &en(), true), "1,536");
        assert_eq!(format(1536.0, &en(), false), "1536");
        assert_eq!(format(1_234_567.25, &de(), true), "1.234.567,25");
        assert_eq!(format(1_234_567.25, &de(), false), "1234567,25");
        assert_eq!(format(-84.0, &en(), true), "\u{2212}84");
        assert_eq!(format(-84.0, &en(), false), "-84");
        assert_eq!(format(0.1 + 0.2, &en(), true), "0.3");
        assert_eq!(format(1.0 / 3.0, &en(), true), "0.333333333333");
        assert_eq!(format(100.0, &en(), true), "100");
        assert_eq!(format(999.0, &en(), true), "999");
        assert_eq!(format(0.0, &en(), true), "0");
        assert_eq!(format(-0.0, &en(), true), "0");
        assert_eq!(format(1.5e20, &en(), true), "1.5e20");
        assert_eq!(format(2.5e-12, &de(), true), "2,5e-12");
        assert_eq!(format(f64::NAN, &en(), true), "");
    }

    #[test]
    fn zero_is_never_negative() {
        let calc = evaluate("-0*5", &en());
        assert_eq!(calc.map(|calc| calc.value.is_sign_negative()), Some(false));
    }
}
