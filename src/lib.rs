use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq)]
pub enum Value { Int(i64), Text(String) }
impl std::fmt::Display for Value {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self { Self::Int(n) => write!(f, "{n}"), Self::Text(s) => write!(f, "{s}") }
    }
}
#[derive(Debug, Clone, PartialEq)]
enum Token { Word(String), Value(Value), Op(char), Left, Right }
fn lex(s: &str) -> Result<Vec<Token>, String> {
    let mut it = s.chars().peekable();
    let mut out = Vec::new();
    while let Some(c) = it.next() {
        match c {
            c if c.is_whitespace() => {},
            '#' => break,
            '"' | '“' => {
                let end = if c == '"' { '"' } else { '”' };
                let mut text = String::new();
                loop {
                    match it.next() {
                        Some(x) if x == end => break,
                        Some(x) => text.push(x),
                        None => return Err("文本缺少结束引号".into()),
                    }
                }
                out.push(Token::Value(Value::Text(text)));
            }
            '0'..='9' => {
                let mut n = c.to_string();
                while it.peek().is_some_and(|x| x.is_ascii_digit()) {
                    n.push(it.next().unwrap());
                }
                out.push(Token::Value(Value::Int(n.parse().map_err(|_| "整数溢出")?)));
            }
            '+' | '-' | '*' | '/' | '%' => out.push(Token::Op(c)),
            '×' => out.push(Token::Op('*')),
            '÷' => out.push(Token::Op('/')),
            '(' | '（' => out.push(Token::Left),
            ')' | '）' => out.push(Token::Right),
            c if c.is_alphabetic() || c == '_' => {
                let mut word = c.to_string();
                while it.peek().is_some_and(|x| x.is_alphanumeric() || *x == '_') {
                    word.push(it.next().unwrap());
                }
                out.push(Token::Word(word));
            }
            _ => return Err(format!("未知字符：{c}")),
        }
    }
    Ok(out)
}
#[derive(Debug)]
enum Expr { Literal(Value), Name(String), Neg(Box<Expr>), Binary(char, Box<Expr>, Box<Expr>) }
#[derive(Debug)]
enum Statement { Define(String, Expr), Print(Expr), Evaluate(Expr) }
struct Parser<'a> { tokens: &'a [Token], pos: usize }
impl Parser<'_> {
    fn expression(&mut self, min: u8, depth: usize) -> Result<Expr, String> {
        if depth > 128 { return Err("表达式嵌套过深".into()); }
        let token = self.tokens.get(self.pos).cloned().ok_or("缺少表达式")?;
        self.pos += 1;
        let mut left = match token {
            Token::Value(v) => Expr::Literal(v),
            Token::Word(n) => Expr::Name(n),
            Token::Op('-') => Expr::Neg(Box::new(self.expression(3, depth + 1)?)),
            Token::Left => {
                let e = self.expression(0, depth + 1)?;
                if self.tokens.get(self.pos) != Some(&Token::Right) { return Err("缺少右括号".into()); }
                self.pos += 1;
                e
            }
            _ => return Err("无效表达式".into()),
        };
        while let Some(Token::Op(op)) = self.tokens.get(self.pos) {
            let op = *op;
            let precedence = match op { '+' | '-' => 1, '*' | '/' | '%' => 2, _ => break };
            if precedence < min { break; }
            self.pos += 1;
            let right = self.expression(precedence + 1, depth + 1)?;
            left = Expr::Binary(op, Box::new(left), Box::new(right));
        }
        Ok(left)
    }
}
fn parse(tokens: &[Token]) -> Result<Option<Statement>, String> {
    if tokens.is_empty() { return Ok(None); }
    if tokens.len() > 512 { return Err("语句过长".into()); }
    let (kind, offset, name) = match tokens {
        [Token::Word(k), Token::Word(n), Token::Word(link), ..] if k == "定义" && link == "为" => {
            if ["定义", "为", "输出", "退出"].contains(&n.as_str()) { return Err("变量名不能是保留字".into()); }
            (0, 3, n.clone())
        }
        [Token::Word(k), ..] if k == "输出" => (1, 1, String::new()),
        _ => (2, 0, String::new()),
    };
    let mut p = Parser { tokens, pos: offset };
    let expr = p.expression(0, 0)?;
    if p.pos != tokens.len() { return Err("表达式后存在多余内容".into()); }
    Ok(Some(match kind { 0 => Statement::Define(name, expr), 1 => Statement::Print(expr), _ => Statement::Evaluate(expr) }))
}

#[derive(Debug, Clone)]
pub enum Instruction { Constant(Value), Load(String), Store(String), Neg, Binary(char), Print, Pop }
fn emit(e: Expr, code: &mut Vec<Instruction>) {
    match e {
        Expr::Literal(v) => code.push(Instruction::Constant(v)),
        Expr::Name(n) => code.push(Instruction::Load(n)),
        Expr::Neg(x) => { emit(*x, code); code.push(Instruction::Neg); }
        Expr::Binary(op, a, b) => { emit(*a, code); emit(*b, code); code.push(Instruction::Binary(op)); }
    }
}
pub fn compile(line: &str, interactive: bool) -> Result<Vec<Instruction>, String> {
    let mut code = Vec::new();
    match parse(&lex(line)?)? {
        Some(Statement::Define(n, e)) => { emit(e, &mut code); code.push(Instruction::Store(n)); }
        Some(Statement::Print(e)) => { emit(e, &mut code); code.push(Instruction::Print); }
        Some(Statement::Evaluate(e)) => { emit(e, &mut code); code.push(if interactive { Instruction::Print } else { Instruction::Pop }); }
        None => {}
    }
    Ok(code)
}
fn binary(op: char, a: Value, b: Value) -> Result<Value, String> {
    match (a, b) {
        (Value::Int(a), Value::Int(b)) => {
            if (op == '/' || op == '%') && b == 0 { return Err("除数不能为零".into()); }
            let n = match op {
                '+' => a.checked_add(b), '-' => a.checked_sub(b), '*' => a.checked_mul(b),
                '/' => a.checked_div(b), '%' => a.checked_rem(b), _ => None,
            };
            n.map(Value::Int).ok_or_else(|| "整数运算溢出或无效运算".into())
        }
        (Value::Text(a), Value::Text(b)) if op == '+' => Ok(Value::Text(a + &b)),
        _ => Err("数据类型不匹配".into()),
    }
}
#[derive(Default)]
pub struct Vm { globals: HashMap<String, Value> }
impl Vm {
    pub fn run(&mut self, code: &[Instruction]) -> Result<Vec<String>, String> {
        let mut stack = Vec::new();
        let mut output = Vec::new();
        for i in code {
            match i {
                Instruction::Constant(v) => stack.push(v.clone()),
                Instruction::Load(n) => stack.push(self.globals.get(n).cloned().ok_or_else(|| format!("未定义变量：{n}"))?),
                Instruction::Store(n) => { self.globals.insert(n.clone(), stack.pop().ok_or("栈为空")?); }
                Instruction::Neg => {
                    match stack.pop().ok_or("栈为空")? {
                        Value::Int(n) => stack.push(Value::Int(n.checked_neg().ok_or("整数溢出")?)),
                        _ => return Err("负号需要整数".into()),
                    }
                }
                Instruction::Binary(op) => {
                    let b = stack.pop().ok_or("栈为空")?;
                    let a = stack.pop().ok_or("栈为空")?;
                    stack.push(binary(*op, a, b)?);
                }
                Instruction::Print => output.push(stack.pop().ok_or("栈为空")?.to_string()),
                Instruction::Pop => { stack.pop().ok_or("栈为空")?; }
            }
        }
        Ok(output)
    }
    pub fn line(&mut self, source: &str, interactive: bool) -> Result<Vec<String>, String> {
        self.run(&compile(source, interactive)?)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn arithmetic() {
        let mut vm = Vm::default();
        assert_eq!(vm.line("输出 2 + 3 × 4", false).unwrap(), vec!["14"]);
        assert_eq!(vm.line("输出 （2 + 3）× 4", false).unwrap(), vec!["20"]);
        assert_eq!(vm.line("-2 * 3", true).unwrap(), vec!["-6"]);
    }
    #[test]
    fn variables() {
        let mut vm = Vm::default();
        vm.line("定义 甲 为 100", true).unwrap();
        assert_eq!(vm.line("甲 + 200", true).unwrap(), vec!["300"]);
        assert_eq!(vm.line("输出 “你好” + “世界”", false).unwrap(), vec!["你好世界"]);
    }
    #[test]
    fn errors() {
        let mut vm = Vm::default();
        for s in ["1 / 0", "未知", "1 +", "(1", "9223372036854775807 + 1"] {
            assert!(vm.line(s, true).is_err(), "{s}");
        }
    }
}
