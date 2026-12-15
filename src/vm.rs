use crate::compiler::{compile, Instruction};
use crate::value::{binary, boolean, unary, Value};
use std::collections::HashMap;

const DEFAULT_LIMIT: usize = 10_000_000;

pub struct Vm {
    globals: HashMap<String, Value>,
    instruction_limit: usize,
}

impl Default for Vm {
    fn default() -> Self {
        Self { globals: HashMap::new(), instruction_limit: DEFAULT_LIMIT }
    }
}

struct RangeFrame {
    name: String,
    current: i64,
    end: i64,
}

fn pop(stack: &mut Vec<Value>) -> Result<Value, String> {
    stack.pop().ok_or_else(|| "操作数栈为空".into())
}

fn integer(v: Value) -> Result<i64, String> {
    match v {
        Value::Int(n) => Ok(n),
        _ => Err("对于循环的边界必须为整数".into()),
    }
}

impl Vm {
    pub fn with_instruction_limit(limit: usize) -> Self {
        Self { instruction_limit: limit, ..Self::default() }
    }

    pub fn run(&mut self, code: &[Instruction]) -> Result<Vec<String>, String> {
        let mut stack = Vec::new();
        let mut ranges: Vec<RangeFrame> = Vec::new();
        let mut output = Vec::new();
        let mut pc = 0;
        let mut line = 1;
        let mut steps = 0;
        while pc < code.len() {
            if steps >= self.instruction_limit {
                return Err(format!("第 {line} 行：超过字节码执行步数上限"));
            }
            steps += 1;
            let instruction = &code[pc];
            pc += 1;
            let result = (|| -> Result<(), String> {
                match instruction {
                    Instruction::Line(n) => line = *n,
                    Instruction::Constant(v) => stack.push(v.clone()),
                    Instruction::Load(n) => stack.push(self.globals.get(n).cloned().ok_or_else(|| format!("未定义变量：{n}"))?),
                    Instruction::Store(n) => { self.globals.insert(n.clone(), pop(&mut stack)?); }
                    Instruction::Assign(n) => {
                        let v = pop(&mut stack)?;
                        let slot = self.globals.get_mut(n).ok_or_else(|| format!("未定义变量：{n}"))?;
                        *slot = v;
                    }
                    Instruction::Unary(op) => {
                        let v = pop(&mut stack)?;
                        stack.push(unary(*op, v)?);
                    }
                    Instruction::Binary(op) => {
                        let b = pop(&mut stack)?;
                        let a = pop(&mut stack)?;
                        stack.push(binary(*op, a, b)?);
                    }
                    Instruction::RequireBool => {
                        let b = boolean(pop(&mut stack)?)?;
                        stack.push(Value::Bool(b));
                    }
                    Instruction::Print => output.push(pop(&mut stack)?.to_string()),
                    Instruction::Pop => { pop(&mut stack)?; }
                    Instruction::Jump(target) => pc = *target,
                    Instruction::JumpIfFalse(target) => {
                        if !boolean(pop(&mut stack)?)? { pc = *target; }
                    }
                    Instruction::ForStart(n, target) => {
                        let end = integer(pop(&mut stack)?)?;
                        let start = integer(pop(&mut stack)?)?;
                        if start > end {
                            pc = *target;
                        } else {
                            self.globals.insert(n.clone(), Value::Int(start));
                            ranges.push(RangeFrame { name: n.clone(), current: start, end });
                        }
                    }
                    Instruction::ForNext(target) => {
                        let frame = ranges.last_mut().ok_or("循环栈为空")?;
                        if frame.current < frame.end {
                            frame.current += 1;
                            self.globals.insert(frame.name.clone(), Value::Int(frame.current));
                            pc = *target;
                        } else {
                            ranges.pop();
                        }
                    }
                }
                if pc > code.len() { return Err("无效的字节码跳转地址".into()); }
                Ok(())
            })();
            result.map_err(|e| format!("第 {line} 行：{e}"))?;
        }
        if !stack.is_empty() || !ranges.is_empty() { return Err("字节码执行结束时栈不平衡".into()); }
        Ok(output)
    }

    pub fn line(&mut self, source: &str, interactive: bool) -> Result<Vec<String>, String> {
        self.run(&compile(source, interactive)?)
    }
}
