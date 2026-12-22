pub fn calc(raw: &str) -> Option<String> {
    let s = raw.trim().replace(',', ".").to_ascii_lowercase();
    if s.len() > 512
        || !s.bytes().any(|c| c.is_ascii_digit())
        || !s.contains(['+', '-', '/', '%', '*', '^', '(', ')'])
    {
        return None;
    }
    let mut p = Parser(s.as_str());
    let n = p.expr(0, 0)?;
    if !p.0.trim().is_empty() || !n.is_finite() {
        return None;
    }
    if n == 0.0 {
        return Some("0".into());
    }
    let rounded = format!("{n:.11e}");
    let (m, e) = rounded.split_once('e')?;
    let exp = e.parse::<i32>().ok()?;
    if !(-6..15).contains(&exp) {
        return Some(format!("{}e{}", trim(m), exp));
    }
    let fixed = format!(
        "{:.*}",
        (11 - exp).max(0) as usize,
        rounded.parse::<f64>().ok()?
    );
    Some(trim(&fixed).to_owned())
}
fn trim(s: &str) -> &str {
    if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.')
    } else {
        s
    }
}
struct Parser<'a>(&'a str);
impl Parser<'_> {
    fn eat(&mut self, c: char) -> bool {
        self.0 = self.0.trim_start();
        if let Some(t) = self.0.strip_prefix(c) {
            self.0 = t;
            true
        } else {
            false
        }
    }
    fn expr(&mut self, min: u8, depth: u8) -> Option<f64> {
        if depth > 64 {
            return None;
        }
        let mut n = if self.eat('-') {
            -self.expr(4, depth + 1)?
        } else if self.eat('+') {
            self.expr(4, depth + 1)?
        } else if self.eat('(') {
            let v = self.expr(0, depth + 1)?;
            self.eat(')').then_some(v)?
        } else {
            let i = self.0.bytes().take_while(u8::is_ascii_alphabetic).count();
            let (name, rest) = self.0.split_at(i);
            self.0 = rest;
            match name {
                "" => {
                    let l = self
                        .0
                        .bytes()
                        .take_while(|c| c.is_ascii_digit() || *c == b'.')
                        .count();
                    let (num, r) = self.0.split_at(l);
                    self.0 = r;
                    num.parse().ok()?
                }
                "pi" => std::f64::consts::PI,
                "e" => std::f64::consts::E,
                _ => {
                    if !self.eat('(') {
                        return None;
                    }
                    let x = self.expr(0, depth + 1)?;
                    if !self.eat(')') {
                        return None;
                    }
                    match name {
                        "sqrt" => x.sqrt(),
                        "abs" => x.abs(),
                        "floor" => x.floor(),
                        "ceil" => x.ceil(),
                        "round" => x.round(),
                        "log" => x.log10(),
                        "ln" => x.ln(),
                        "sin" => x.sin(),
                        "cos" => x.cos(),
                        "tan" => x.tan(),
                        "asin" => x.asin(),
                        "acos" => x.acos(),
                        "atan" => x.atan(),
                        _ => return None,
                    }
                }
            }
        };
        loop {
            if !n.is_finite() {
                return None;
            }
            self.0 = self.0.trim_start();
            let Some(op) = self.0.chars().next() else {
                break;
            };
            let p = match op {
                '+' | '-' => 1,
                '*' | '/' | '%' => 2,
                '^' => 3,
                _ => break,
            };
            if p < min {
                break;
            }
            self.0 = &self.0[1..];
            let r = self.expr(p + u8::from(op != '^'), depth + 1)?;
            n = match op {
                '+' => n + r,
                '-' => n - r,
                '*' => n * r,
                '/' => n / r,
                '%' => n % r,
                _ => n.powf(r),
            }
        }
        Some(n)
    }
}
