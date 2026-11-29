#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CalcResult {
    pub display_expr: String,
    pub result: String,
}

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Num(f64),
    Hex(f64),
    Ident(String),
    Plus,
    Minus,
    Mul,
    Div,
    Pow,
    Percent,
    Bang,
    LParen,
    RParen,
    Comma,
    Of,
}

fn is_date_like(s: &str) -> bool {
    let bytes = s.as_bytes();
    let check = |sep: u8| -> bool {
        let parts: Vec<&str> = s.split(sep as char).collect();
        if parts.len() != 3 || !parts.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit())) {
            return false;
        }
        (parts[0].len() == 4 && parts[1].len() <= 2 && parts[2].len() <= 2)
            || (parts[0].len() <= 2 && parts[1].len() <= 2 && parts[2].len() == 4)
    };
    if bytes.len() <= 12 && (check(b'-') || check(b'/') || check(b'.')) {
        return true;
    }
    false
}

fn contains_url_or_date(s: &str) -> bool {
    let lower = s.to_ascii_lowercase();
    if lower.contains("http://")
        || lower.contains("https://")
        || lower.contains("www.")
        || lower.contains("://")
        || lower.contains(".com")
        || lower.contains(".lt")
        || lower.contains(".org")
        || lower.contains(".net")
    {
        return true;
    }
    for word in s.split_whitespace() {
        let clean = word.trim_matches(|c: char| matches!(c, '(' | ')' | '[' | ']' | ',' | ';' | '='));
        if is_date_like(clean) {
            return true;
        }
    }
    false
}

fn tokenize(src: &str) -> Option<Vec<Token>> {
    let chars: Vec<char> = src.chars().collect();
    let n = chars.len();
    let mut i = 0;
    let mut tokens = Vec::new();
    while i < n {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if c == '0' && i + 1 < n && matches!(chars[i + 1], 'x' | 'X') {
            let start = i + 2;
            let mut end = start;
            while end < n && chars[end].is_ascii_hexdigit() {
                end += 1;
            }
            if end == start {
                return None;
            }
            let hex_str: String = chars[start..end].iter().collect();
            let val = u64::from_str_radix(&hex_str, 16).ok()? as f64;
            tokens.push(Token::Hex(val));
            i = end;
            continue;
        }
        if c.is_ascii_digit() || (c == '.' && i + 1 < n && chars[i + 1].is_ascii_digit()) {
            let start = i;
            let mut has_dot = c == '.';
            i += 1;
            while i < n {
                if chars[i].is_ascii_digit() {
                    i += 1;
                } else if chars[i] == '.' && !has_dot {
                    has_dot = true;
                    i += 1;
                } else {
                    break;
                }
            }
            let num_str: String = chars[start..i].iter().collect();
            let val = num_str.parse::<f64>().ok()?;
            tokens.push(Token::Num(val));
            continue;
        }
        if c == 'π' {
            tokens.push(Token::Ident("pi".into()));
            i += 1;
            continue;
        }
        if c.is_ascii_alphabetic() {
            let start = i;
            while i < n && chars[i].is_ascii_alphabetic() {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            let lower = word.to_ascii_lowercase();
            if lower == "x" {
                let prev_val = matches!(
                    tokens.last(),
                    Some(Token::Num(_) | Token::Hex(_) | Token::RParen | Token::Bang | Token::Percent | Token::Ident(_))
                );
                if prev_val {
                    tokens.push(Token::Mul);
                    continue;
                }
                return None;
            }
            if lower == "of" {
                tokens.push(Token::Of);
                continue;
            }
            match lower.as_str() {
                "sqrt" | "sin" | "cos" | "tan" | "log" | "ln" | "abs" | "gcd" | "lcm" | "pi" | "e" => {
                    tokens.push(Token::Ident(lower));
                }
                _ => return None,
            }
            continue;
        }
        match c {
            '+' => tokens.push(Token::Plus),
            '-' | '−' => tokens.push(Token::Minus),
            '*' | '×' | '·' => tokens.push(Token::Mul),
            '/' | '÷' => tokens.push(Token::Div),
            '^' => tokens.push(Token::Pow),
            '%' => tokens.push(Token::Percent),
            '!' => tokens.push(Token::Bang),
            '(' => tokens.push(Token::LParen),
            ')' => tokens.push(Token::RParen),
            ',' => tokens.push(Token::Comma),
            _ => return None,
        }
        i += 1;
    }
    if tokens.is_empty() {
        None
    } else {
        Some(tokens)
    }
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
    has_computation: bool,
}

impl Parser {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

    fn next(&mut self) -> Option<Token> {
        let tok = self.tokens.get(self.pos).cloned()?;
        self.pos += 1;
        Some(tok)
    }

    fn parse_expr(&mut self) -> Option<f64> {
        self.parse_add_sub()
    }

    fn parse_add_sub(&mut self) -> Option<f64> {
        let mut lhs = self.parse_mul_div()?;
        while let Some(tok) = self.peek() {
            match tok {
                Token::Plus => {
                    self.next();
                    let rhs = self.parse_mul_div()?;
                    self.has_computation = true;
                    lhs += rhs;
                }
                Token::Minus => {
                    self.next();
                    let rhs = self.parse_mul_div()?;
                    self.has_computation = true;
                    lhs -= rhs;
                }
                _ => break,
            }
        }
        Some(lhs)
    }

    fn parse_mul_div(&mut self) -> Option<f64> {
        let mut lhs = self.parse_power()?;
        while let Some(tok) = self.peek() {
            match tok {
                Token::Mul => {
                    self.next();
                    let rhs = self.parse_power()?;
                    self.has_computation = true;
                    lhs *= rhs;
                }
                Token::Div => {
                    self.next();
                    let rhs = self.parse_power()?;
                    if rhs == 0.0 {
                        return None;
                    }
                    self.has_computation = true;
                    lhs /= rhs;
                }
                Token::Percent => {
                    if matches!(self.tokens.get(self.pos + 1), Some(Token::Of)) {
                        self.next();
                        self.next();
                        let rhs = self.parse_power()?;
                        self.has_computation = true;
                        lhs = (lhs / 100.0) * rhs;
                    } else if self.pos + 1 < self.tokens.len()
                        && !matches!(
                            self.tokens.get(self.pos + 1),
                            Some(Token::Plus | Token::Minus | Token::Mul | Token::Div | Token::RParen | Token::Comma)
                        )
                    {
                        self.next();
                        let rhs = self.parse_power()?;
                        if rhs == 0.0 {
                            return None;
                        }
                        self.has_computation = true;
                        lhs %= rhs;
                    } else {
                        self.next();
                        self.has_computation = true;
                        lhs /= 100.0;
                    }
                }
                _ => break,
            }
        }
        Some(lhs)
    }

    fn parse_power(&mut self) -> Option<f64> {
        let base = self.parse_unary()?;
        if matches!(self.peek(), Some(Token::Pow)) {
            self.next();
            let exp = self.parse_power()?;
            self.has_computation = true;
            Some(base.powf(exp))
        } else {
            Some(base)
        }
    }

    fn parse_unary(&mut self) -> Option<f64> {
        match self.peek() {
            Some(Token::Minus) => {
                self.next();
                let v = self.parse_unary()?;
                Some(-v)
            }
            Some(Token::Plus) => {
                self.next();
                self.parse_unary()
            }
            _ => self.parse_postfix(),
        }
    }

    fn parse_postfix(&mut self) -> Option<f64> {
        let mut val = self.parse_primary()?;
        while matches!(self.peek(), Some(Token::Bang)) {
            self.next();
            if val < 0.0 || val > 170.0 || val.fract().abs() > 1e-12 {
                return None;
            }
            let n = val.round() as u64;
            let mut acc = 1.0_f64;
            for k in 2..=n {
                acc *= k as f64;
            }
            self.has_computation = true;
            val = acc;
        }
        Some(val)
    }

    fn parse_primary(&mut self) -> Option<f64> {
        match self.next()? {
            Token::Num(v) => Some(v),
            Token::Hex(v) => {
                self.has_computation = true;
                Some(v)
            }
            Token::LParen => {
                let v = self.parse_expr()?;
                if !matches!(self.next(), Some(Token::RParen)) {
                    return None;
                }
                Some(v)
            }
            Token::Ident(name) => match name.as_str() {
                "pi" => {
                    self.has_computation = true;
                    Some(std::f64::consts::PI)
                }
                "e" => {
                    self.has_computation = true;
                    Some(std::f64::consts::E)
                }
                func => {
                    if !matches!(self.next(), Some(Token::LParen)) {
                        return None;
                    }
                    let arg1 = self.parse_expr()?;
                    let res = match func {
                        "sqrt" => {
                            if arg1 < 0.0 {
                                return None;
                            }
                            arg1.sqrt()
                        }
                        "sin" => arg1.sin(),
                        "cos" => arg1.cos(),
                        "tan" => arg1.tan(),
                        "log" => {
                            if arg1 <= 0.0 {
                                return None;
                            }
                            arg1.log10()
                        }
                        "ln" => {
                            if arg1 <= 0.0 {
                                return None;
                            }
                            arg1.ln()
                        }
                        "abs" => arg1.abs(),
                        "gcd" | "lcm" => {
                            if !matches!(self.next(), Some(Token::Comma)) {
                                return None;
                            }
                            let arg2 = self.parse_expr()?;
                            if arg1.fract().abs() > 1e-9 || arg2.fract().abs() > 1e-9 {
                                return None;
                            }
                            let a = arg1.round().abs() as u128;
                            let b = arg2.round().abs() as u128;
                            let g = gcd_u128(a, b);
                            if func == "gcd" {
                                g as f64
                            } else if g == 0 {
                                0.0
                            } else {
                                ((a / g).checked_mul(b)?) as f64
                            }
                        }
                        _ => return None,
                    };
                    if !matches!(self.next(), Some(Token::RParen)) {
                        return None;
                    }
                    self.has_computation = true;
                    Some(res)
                }
            },
            _ => None,
        }
    }
}

fn gcd_u128(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a
}

fn format_number(val: f64) -> Option<String> {
    if !val.is_finite() {
        return None;
    }
    let clean = if val.abs() < 1e-12 { 0.0 } else { val };
    if clean.fract().abs() < 1e-9 && clean.abs() < 1e15 {
        return Some(format!("{}", clean.round() as i64));
    }
    let s = format!("{clean:.10}");
    let trimmed = s.trim_end_matches('0').trim_end_matches('.');
    if trimmed == "-0" || trimmed.is_empty() {
        Some("0".into())
    } else {
        Some(trimmed.to_string())
    }
}

pub fn evaluate_orang_calc(input: &str) -> Option<CalcResult> {
    let trimmed = input.trim();
    if trimmed.is_empty() || trimmed.len() > 200 || trimmed.contains('\n') {
        return None;
    }
    if contains_url_or_date(trimmed) {
        return None;
    }
    let expr = trimmed.trim_end_matches('=').trim();
    if expr.is_empty() || is_date_like(expr) {
        return None;
    }
    let tokens = tokenize(expr)?;
    let mut parser = Parser {
        tokens,
        pos: 0,
        has_computation: false,
    };
    let val = parser.parse_expr()?;
    if parser.pos != parser.tokens.len() || !parser.has_computation {
        return None;
    }
    let result = format_number(val)?;
    Some(CalcResult {
        display_expr: expr.to_string(),
        result,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evaluates_basic_and_advanced_expressions() {
        assert_eq!(evaluate_orang_calc("1x1=").unwrap().result, "1");
        assert_eq!(evaluate_orang_calc("1×1=").unwrap().result, "1");
        assert_eq!(evaluate_orang_calc("2+2").unwrap().result, "4");
        assert_eq!(evaluate_orang_calc("sqrt(144)").unwrap().result, "12");
        assert_eq!(evaluate_orang_calc("25% of 80").unwrap().result, "20");
        assert_eq!(evaluate_orang_calc("20% of 80=").unwrap().result, "16");
        assert_eq!(evaluate_orang_calc("0xff").unwrap().result, "255");
        assert_eq!(evaluate_orang_calc("5!").unwrap().result, "120");
        assert_eq!(evaluate_orang_calc("gcd(48, 18)").unwrap().result, "6");
        assert_eq!(evaluate_orang_calc("lcm(4, 6)").unwrap().result, "12");
        assert_eq!(evaluate_orang_calc("2^10").unwrap().result, "1024");
        assert_eq!(evaluate_orang_calc("-3 + 5 * (2 + 1)").unwrap().result, "12");
        assert_eq!(evaluate_orang_calc("10 % 3").unwrap().result, "1");
        assert_eq!(evaluate_orang_calc("log(100)").unwrap().result, "2");
        assert_eq!(evaluate_orang_calc("ln(e)").unwrap().result, "1");
        assert_eq!(evaluate_orang_calc("abs(-7)").unwrap().result, "7");
        assert_eq!(evaluate_orang_calc("sin(0) + cos(0) + tan(0)").unwrap().result, "1");
    }

    #[test]
    fn ignores_non_math_inputs() {
        assert!(evaluate_orang_calc("hello 2026-11-26").is_none());
        assert!(evaluate_orang_calc("2026-11-26").is_none());
        assert!(evaluate_orang_calc("42").is_none());
        assert!(evaluate_orang_calc("-5").is_none());
        assert!(evaluate_orang_calc("https://chat.oranges.lt/1+1").is_none());
        assert!(evaluate_orang_calc("hello world").is_none());
    }
}