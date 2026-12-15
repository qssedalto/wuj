use crate::value::{Op, Value};
use crate::punctuation::{normalize, quote_end};

use crate::token::Token;
use crate::notation::superscript;

pub(crate) fn lex(s: &str) -> Result<Vec<Token>, String> {
    let normalized = normalize(s);
    let mut chars = normalized.chars().peekable();
    let mut tokens = Vec::new();
    while let Some(c) = chars.next() {
        let token = match c {
            c if c.is_whitespace() => continue,
            '#' => break,
            c if quote_end(c).is_some() => {
                let end = quote_end(c).unwrap();
                let mut text = String::new();
                loop {
                    match chars.next() {
                        Some(x) if x == end || (end == '〞' && x == '〟') => break,
                        Some('\\') => match chars.next() {
                            Some('n') => text.push('\n'),
                            Some('r') => text.push('\r'),
                            Some('t') => text.push('\t'),
                            Some('\\') => text.push('\\'),
                            Some(x) if x == end || (end == '〞' && x == '〟') => text.push(x),
                            _ => return Err("未知或不完整的文本转义".into()),
                        },
                        Some(x) => text.push(x),
                        None => return Err("文本缺少结束引号".into()),
                    }
                }
                Token::Literal(Value::Text(text))
            }
            '0'..='9' => {
                let mut n = c.to_string();
                while chars.peek().is_some_and(|x| x.is_ascii_digit()) {
                    n.push(chars.next().unwrap());
                }
                let mut float = false;
                if chars.peek() == Some(&'.') {
                    float = true;
                    n.push(chars.next().unwrap());
                    if !chars.peek().is_some_and(|x| x.is_ascii_digit()) {
                        return Err("小数点后缺少数字".into());
                    }
                    while chars.peek().is_some_and(|x| x.is_ascii_digit()) {
                        n.push(chars.next().unwrap());
                    }
                }
                let exponent = matches!(chars.peek(), Some(&('e' | 'E'))) && {
                    let mut look = chars.clone();
                    look.next();
                    matches!(look.peek(), Some(c) if c.is_ascii_digit() || *c == '+' || *c == '-')
                };
                if exponent {
                    float = true;
                    n.push(chars.next().unwrap());
                    if matches!(chars.peek(), Some(&('+' | '-'))) {
                        n.push(chars.next().unwrap());
                    }
                    if !chars.peek().is_some_and(|x| x.is_ascii_digit()) {
                        return Err("指数缺少数字".into());
                    }
                    while chars.peek().is_some_and(|x| x.is_ascii_digit()) {
                        n.push(chars.next().unwrap());
                    }
                }
                let value = if float {
                    let value = n.parse::<f64>().map_err(|_| "无效浮点数")?;
                    if !value.is_finite() { return Err("浮点数超出有限范围".into()); }
                    Value::Float(value)
                } else {
                    Value::Int(n.parse().map_err(|_| "整数溢出")?)
                };
                Token::Literal(value)
            }
            '+' => Token::Operator(Op::Add),
            '-' | '−' => Token::Operator(Op::Sub),
            '*' if chars.next_if_eq(&'*').is_some() => Token::Operator(Op::Pow),
            '*' | '×' | '·' | '⋅' => Token::Operator(Op::Mul),
            '/' if chars.next_if_eq(&'/').is_some() => Token::Operator(Op::FloorDiv),
            '/' | '÷' => Token::Operator(Op::Div),
            '%' => Token::Operator(Op::Rem),
            '=' if chars.next_if_eq(&'=').is_some() => Token::Operator(Op::Eq),
            '=' => Token::Assign,
            '!' if chars.next_if_eq(&'=').is_some() => Token::Operator(Op::Ne),
            '!' => Token::Bang,
            '<' if chars.next_if_eq(&'=').is_some() => Token::Operator(Op::Le),
            '<' => Token::Operator(Op::Lt),
            '>' if chars.next_if_eq(&'=').is_some() => Token::Operator(Op::Ge),
            '>' => Token::Operator(Op::Gt),
            '≤' => Token::Operator(Op::Le),
            '≥' => Token::Operator(Op::Ge),
            '≠' => Token::Operator(Op::Ne),
            '¬' => Token::Operator(Op::Not),
            '∧' => Token::Operator(Op::And),
            '∨' => Token::Operator(Op::Or),
            '∈' => Token::Operator(Op::In),
            '∉' => Token::Operator(Op::NotIn),
            '∪' => Token::Operator(Op::Union),
            '∩' => Token::Operator(Op::Intersect),
            '∖' => Token::Operator(Op::Difference),
            '⊆' => Token::Operator(Op::Subset),
            '⊂' => Token::Operator(Op::ProperSubset),
            '⊇' => Token::Operator(Op::Superset),
            '⊃' => Token::Operator(Op::ProperSuperset),
            '∅' => Token::Literal(Value::Set(Vec::new().into())),
            '√' => Token::Root(2), '∛' => Token::Root(3), '∜' => Token::Root(4),
            '|' => Token::Bar,
            '~' | '∼' => Token::Tilde,
            'Σ' | '∑' => Token::Fold(false),
            'Π' | '∏' => Token::Fold(true),
            '∫' => Token::Integral,
            c if superscript(c).is_some() || c == '⁻' || c == '⁺' => {
                let mut exponent = String::new();
                exponent.push(match c { '⁻' => '-', '⁺' => '+', _ => superscript(c).unwrap() });
                while let Some(digit) = chars.peek().and_then(|c| superscript(*c)) {
                    chars.next(); exponent.push(digit);
                }
                Token::SupPower(exponent.parse().map_err(|_| "无效上标整数幂")?)
            }
            '(' | '（' => Token::Left,
            ')' | '）' => Token::Right,
            '[' => Token::ListLeft, ']' => Token::ListRight,
            '{' => Token::MapLeft, '}' => Token::MapRight,
            '^' => Token::Operator(Op::Pow),
            '.' => Token::Dot,
            ':' | '：' => Token::Colon,
            ',' | '，' => Token::Comma,
            ';' => Token::Separator,
            c if c.is_alphabetic() || c == '_' => {
                let mut word = c.to_string();
                while chars.peek().is_some_and(|x| superscript(*x).is_none() && (x.is_alphanumeric() || *x == '_' || ('\u{0300}'..='\u{036f}').contains(x))) {
                    word.push(chars.next().unwrap());
                }
                match word.as_str() {
                    "空" | "None" => Token::Literal(Value::Null),
                    "真" | "True" => Token::Literal(Value::Bool(true)),
                    "假" | "False" => Token::Literal(Value::Bool(false)),
                    "且" => Token::Operator(Op::And),
                    "或" => Token::Operator(Op::Or),
                    "非" => Token::Operator(Op::Not),
                    "and" => Token::Operator(Op::PyAnd),
                    "or" => Token::Operator(Op::PyOr),
                    "not" => Token::Operator(Op::PyNot),
                    "in" => Token::Operator(Op::In),
                    _ => Token::Word(word),
                }
            }
            _ => return Err(format!("不支持的语法符号：{c}（U+{:04X}）", c as u32)),
        };
        tokens.push(token);
    }
    Ok(tokens)
}
