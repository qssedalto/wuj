use crate::value::{Op, Value};
use crate::punctuation::{normalize, quote_end};

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Token {
    Word(String), Literal(Value), Operator(Op), Left, Right, Colon, Assign, Comma, Separator,
}

pub(crate) fn reserved(s: &str) -> bool {
    matches!(s, "定义" | "为" | "输出" | "如果" | "否则" | "结束" | "当" | "对于" | "从" | "到" | "真" | "假" | "且" | "或" | "非" | "退出" | "函数" | "返回" | "空")
}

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
                if matches!(chars.peek(), Some(&('e' | 'E'))) {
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
            '*' | '×' => Token::Operator(Op::Mul),
            '/' | '÷' => Token::Operator(Op::Div),
            '%' => Token::Operator(Op::Rem),
            '=' if chars.next_if_eq(&'=').is_some() => Token::Operator(Op::Eq),
            '=' => Token::Assign,
            '!' if chars.next_if_eq(&'=').is_some() => Token::Operator(Op::Ne),
            '!' => Token::Operator(Op::Not),
            '<' if chars.next_if_eq(&'=').is_some() => Token::Operator(Op::Le),
            '<' => Token::Operator(Op::Lt),
            '>' if chars.next_if_eq(&'=').is_some() => Token::Operator(Op::Ge),
            '>' => Token::Operator(Op::Gt),
            '≤' => Token::Operator(Op::Le),
            '≥' => Token::Operator(Op::Ge),
            '≠' => Token::Operator(Op::Ne),
            '(' | '（' => Token::Left,
            ')' | '）' => Token::Right,
            ':' | '：' => Token::Colon,
            ',' | '，' => Token::Comma,
            ';' => Token::Separator,
            c if c.is_alphabetic() || c == '_' => {
                let mut word = c.to_string();
                while chars.peek().is_some_and(|x| x.is_alphanumeric() || *x == '_') {
                    word.push(chars.next().unwrap());
                }
                match word.as_str() {
                    "空" => Token::Literal(Value::Null),
                    "真" => Token::Literal(Value::Bool(true)),
                    "假" => Token::Literal(Value::Bool(false)),
                    "且" => Token::Operator(Op::And),
                    "或" => Token::Operator(Op::Or),
                    "非" => Token::Operator(Op::Not),
                    _ => Token::Word(word),
                }
            }
            _ => return Err(format!("不支持的语法符号：{c}（U+{:04X}）", c as u32)),
        };
        tokens.push(token);
    }
    Ok(tokens)
}
