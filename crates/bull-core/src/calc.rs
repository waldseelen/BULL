use std::f64::consts::{E, PI};

/// Result of evaluating a mathematical expression.
#[derive(Debug, Clone, PartialEq)]
pub struct CalcResult {
    /// Numeric value.
    pub value: f64,
    /// Formatted display string (no leading `=`).
    pub formatted: String,
    /// Normalized expression shown as subtitle.
    pub normalized_expr: String,
}

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Number(f64),
    Ident(String),
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Caret,
    LParen,
    RParen,
}

const KNOWN_FUNCS: &[&str] = &[
    "sqrt", "sin", "cos", "tan", "asin", "acos", "atan", "ln", "log", "abs", "round", "floor",
    "ceil",
];

/// Evaluates `input` as a math expression if it satisfies the calculator trigger rule.
///
/// Trigger rule (`SPEC.md` §3.3): must contain at least one ASCII digit AND at least one
/// operator (`+ - * / % ^ ( )`) or a known function name.
#[must_use]
pub fn eval(input: &str) -> Option<CalcResult> {
    let trimmed = input.trim();
    if trimmed.is_empty() || !trimmed.bytes().any(|b| b.is_ascii_digit()) {
        return None;
    }

    let tokens = tokenize(trimmed)?;
    let has_op_or_func = tokens.iter().any(|t| match t {
        Token::Plus
        | Token::Minus
        | Token::Star
        | Token::Slash
        | Token::Percent
        | Token::Caret
        | Token::LParen
        | Token::RParen => true,
        Token::Ident(name) => KNOWN_FUNCS.contains(&name.as_str()),
        Token::Number(_) => false,
    });
    if !has_op_or_func {
        return None;
    }

    let mut parser = Parser { tokens, pos: 0 };
    let value = parser.parse_expr(0)?;
    if parser.pos != parser.tokens.len() || !value.is_finite() {
        return None;
    }

    let formatted = format_number(value);
    let normalized_expr = trimmed.replace(',', ".");
    Some(CalcResult {
        value,
        formatted,
        normalized_expr,
    })
}

/// Formats a finite `f64` with up to 12 significant digits, trimming trailing zeros.
///
/// Uses scientific notation outside `[1e-6, 1e15)`.
#[must_use]
pub fn format_number(v: f64) -> String {
    if v == 0.0 {
        return "0".to_owned();
    }
    let abs = v.abs();
    if !(1e-6..1e15).contains(&abs) {
        let s = format!("{v:.11e}");
        if let Some((mantissa, exp)) = s.split_once('e') {
            let trimmed_m = trim_decimal_zeros(mantissa);
            return format!("{trimmed_m}e{exp}");
        }
        return s;
    }

    // Round to 12 significant digits to clean up binary float artifacts like 0.1 + 0.2.
    let s = format!("{v:.11e}");
    let parsed: f64 = s.parse().unwrap_or(v);
    let rounded = if (parsed - parsed.round()).abs() < 1e-12 && parsed.abs() < 1e15 {
        format!("{:.0}", parsed.round())
    } else {
        // Determine how many decimal places are needed for 12 significant digits.
        let exp_part = s
            .split_once('e')
            .and_then(|(_, e)| e.parse::<i32>().ok())
            .unwrap_or(0);
        let decimals = usize::try_from((11 - exp_part).max(0)).unwrap_or(0);
        let fixed = format!("{parsed:.decimals$}");
        trim_decimal_zeros(&fixed)
    };

    if rounded == "-0" {
        "0".to_owned()
    } else {
        rounded
    }
}

fn trim_decimal_zeros(s: &str) -> String {
    if !s.contains('.') {
        return s.to_owned();
    }
    let trimmed = s.trim_end_matches('0').trim_end_matches('.');
    trimmed.to_owned()
}

fn tokenize(input: &str) -> Option<Vec<Token>> {
    let mut tokens = Vec::new();
    let bytes = input.as_bytes();
    let mut i = 0;

    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }

        if b.is_ascii_digit() || b == b'.' || b == b',' {
            let start = i;
            let mut seen_dot = false;
            while i < bytes.len() {
                let c = bytes[i];
                if c.is_ascii_digit() {
                    i += 1;
                } else if (c == b'.' || c == b',') && !seen_dot {
                    seen_dot = true;
                    i += 1;
                } else {
                    break;
                }
            }
            let num_str = input[start..i].replace(',', ".");
            let val: f64 = num_str.parse().ok()?;
            tokens.push(Token::Number(val));
            continue;
        }

        if b.is_ascii_alphabetic() {
            let start = i;
            while i < bytes.len() && bytes[i].is_ascii_alphabetic() {
                i += 1;
            }
            let ident = input[start..i].to_ascii_lowercase();
            tokens.push(Token::Ident(ident));
            continue;
        }

        let tok = match b {
            b'+' => Token::Plus,
            b'-' => Token::Minus,
            b'*' => Token::Star,
            b'/' => Token::Slash,
            b'%' => Token::Percent,
            b'^' => Token::Caret,
            b'(' => Token::LParen,
            b')' => Token::RParen,
            _ => return None,
        };
        tokens.push(tok);
        i += 1;
    }

    Some(tokens)
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

    fn next(&mut self) -> Option<Token> {
        let tok = self.tokens.get(self.pos)?.clone();
        self.pos += 1;
        Some(tok)
    }

    fn parse_expr(&mut self, min_bp: u8) -> Option<f64> {
        let mut lhs = self.parse_prefix()?;

        while let Some(op) = self.peek() {
            let Some((l_bp, r_bp)) = infix_binding_power(op) else {
                break;
            };
            if l_bp < min_bp {
                break;
            }
            let op = self.next()?;
            let rhs = self.parse_expr(r_bp)?;
            lhs = apply_binary(&op, lhs, rhs)?;
        }

        Some(lhs)
    }

    fn parse_prefix(&mut self) -> Option<f64> {
        match self.next()? {
            Token::Number(n) => Some(n),
            Token::Plus => self.parse_expr(7),
            Token::Minus => Some(-self.parse_expr(7)?),
            Token::LParen => {
                let inner = self.parse_expr(0)?;
                match self.next()? {
                    Token::RParen => Some(inner),
                    _ => None,
                }
            }
            Token::Ident(name) => match name.as_str() {
                "pi" => Some(PI),
                "e" => Some(E),
                func if KNOWN_FUNCS.contains(&func) => {
                    if !matches!(self.next()?, Token::LParen) {
                        return None;
                    }
                    let arg = self.parse_expr(0)?;
                    if !matches!(self.next()?, Token::RParen) {
                        return None;
                    }
                    apply_func(func, arg)
                }
                _ => None,
            },
            _ => None,
        }
    }
}

const fn infix_binding_power(tok: &Token) -> Option<(u8, u8)> {
    match tok {
        Token::Plus | Token::Minus => Some((1, 2)),
        Token::Star | Token::Slash | Token::Percent => Some((3, 4)),
        // Right-associative exponentiation: 2^3^2 = 2^(3^2) = 512.
        Token::Caret => Some((6, 5)),
        _ => None,
    }
}

fn apply_binary(op: &Token, lhs: f64, rhs: f64) -> Option<f64> {
    let val = match op {
        Token::Plus => lhs + rhs,
        Token::Minus => lhs - rhs,
        Token::Star => lhs * rhs,
        Token::Slash => {
            if rhs == 0.0 {
                return None;
            }
            lhs / rhs
        }
        Token::Percent => {
            if rhs == 0.0 {
                return None;
            }
            lhs % rhs
        }
        Token::Caret => lhs.powf(rhs),
        _ => return None,
    };
    val.is_finite().then_some(val)
}

fn apply_func(name: &str, arg: f64) -> Option<f64> {
    let val = match name {
        "sqrt" => arg.sqrt(),
        "sin" => arg.sin(),
        "cos" => arg.cos(),
        "tan" => arg.tan(),
        "asin" => arg.asin(),
        "acos" => arg.acos(),
        "atan" => arg.atan(),
        "ln" => arg.ln(),
        "log" => arg.log10(),
        "abs" => arg.abs(),
        "round" => arg.round(),
        "floor" => arg.floor(),
        "ceil" => arg.ceil(),
        _ => return None,
    };
    val.is_finite().then_some(val)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_eval_precedence_and_turkish_comma() {
        assert_eq!(eval("12*7+3").map(|r| r.formatted).as_deref(), Some("87"));
        assert_eq!(eval("12*7+7").map(|r| r.formatted).as_deref(), Some("91"));
        assert_eq!(eval("0,1+0,2").map(|r| r.formatted).as_deref(), Some("0.3"));
        assert_eq!(
            eval("sqrt(9)+2^3").map(|r| r.formatted).as_deref(),
            Some("11")
        );
    }

    #[test]
    fn test_eval_rejects_plain_number_and_div_zero() {
        assert!(eval("7").is_none());
        assert!(eval("e").is_none());
        assert!(eval("1/0").is_none());
        assert!(eval("sqrt(-1)").is_none());
    }
}
