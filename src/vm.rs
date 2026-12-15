use crate::compiler::{compile, Instruction};
use crate::value::{binary, boolean, unary, Value};
use std::{collections::HashMap, sync::Arc};

const DEFAULT_LIMIT: usize = 10_000_000;
const MAX_FRAMES: usize = 256;

#[derive(Clone)]
struct Function {
    params: Vec<String>,
    code: Arc<[Instruction]>,
}

pub struct Vm {
    globals: HashMap<String, Value>,
    functions: HashMap<String, Function>,
    instruction_limit: usize,
}

impl Default for Vm {
    fn default() -> Self {
        Self {
            globals: HashMap::new(),
            functions: HashMap::new(),
            instruction_limit: DEFAULT_LIMIT,
        }
    }
}

struct RangeFrame {
    name: String,
    current: i64,
    end: i64,
}

struct Frame {
    name: String,
    code: Arc<[Instruction]>,
    pc: usize,
    line: usize,
    locals: Option<HashMap<String, Value>>,
    stack: Vec<Value>,
    ranges: Vec<RangeFrame>,
}

impl Frame {
    fn new(name: String, code: Arc<[Instruction]>, locals: Option<HashMap<String, Value>>) -> Self {
        Self { name, code, pc: 0, line: 1, locals, stack: Vec::new(), ranges: Vec::new() }
    }

    fn pop(&mut self) -> Result<Value, String> {
        self.stack.pop().ok_or_else(|| "操作数栈为空".into())
    }

    fn bindings<'a>(&'a mut self, globals: &'a mut HashMap<String, Value>) -> &'a mut HashMap<String, Value> {
        self.locals.as_mut().unwrap_or(globals)
    }
}

fn integer(v: Value) -> Result<i64, String> {
    match v {
        Value::Int(n) => Ok(n),
        _ => Err("对于循环的边界必须为整数".into()),
    }
}

fn trace(frames: &[Frame], message: &str) -> String {
    let mut result = message.to_string();
    for frame in frames.iter().rev() {
        result.push_str(&format!("\n  在 {}，第 {} 行", frame.name, frame.line));
    }
    result
}

impl Vm {
    pub fn with_instruction_limit(limit: usize) -> Self {
        Self { instruction_limit: limit, ..Self::default() }
    }

    pub fn run(&mut self, code: &[Instruction]) -> Result<Vec<String>, String> {
        let mut output = Vec::new();
        self.run_with_output(code, |text| {
            output.push(text.to_owned());
            Ok(())
        })?;
        Ok(output)
    }

    /// Execute with a streaming output sink. Already emitted output survives errors.
    pub fn run_with_output(
        &mut self,
        code: &[Instruction],
        mut output: impl FnMut(&str) -> Result<(), String>,
    ) -> Result<(), String> {
        let mut frames = vec![Frame::new("主程序".into(), Arc::from(code), None)];
        let mut steps = 0;
        loop {
            let depth = frames.len();
            let instruction = {
                let frame = frames.last_mut().ok_or("调用栈为空")?;
                if frame.pc == frame.code.len() {
                    if depth != 1 {
                        return Err(trace(&frames, "函数缺少返回指令"));
                    }
                    if !frame.stack.is_empty() || !frame.ranges.is_empty() {
                        return Err(trace(&frames, "字节码执行结束时栈不平衡"));
                    }
                    return Ok(());
                }
                if steps >= self.instruction_limit {
                    return Err(trace(&frames, "超过字节码执行步数上限"));
                }
                steps += 1;
                let instruction = frame.code[frame.pc].clone();
                frame.pc += 1;
                instruction
            };
            let result = self.step(&mut frames, instruction, &mut output);
            if let Err(message) = result {
                return Err(trace(&frames, &message));
            }
        }
    }

    fn step(&mut self, frames: &mut Vec<Frame>, instruction: Instruction, output: &mut impl FnMut(&str) -> Result<(), String>) -> Result<(), String> {
        let depth = frames.len();
        let frame = frames.last_mut().ok_or("调用栈为空")?;
        match instruction {
            Instruction::Line(n) => frame.line = n,
            Instruction::Constant(v) => frame.stack.push(v),
            Instruction::Load(n) => {
                let value = frame.locals.as_ref().and_then(|m| m.get(&n))
                    .or_else(|| self.globals.get(&n)).cloned()
                    .ok_or_else(|| format!("未定义变量：{n}"))?;
                frame.stack.push(value);
            }
            Instruction::Store(n) => {
                let value = frame.pop()?;
                frame.bindings(&mut self.globals).insert(n, value);
            }
            Instruction::Assign(n) => {
                let value = frame.pop()?;
                let slot = frame.bindings(&mut self.globals).get_mut(&n)
                    .ok_or_else(|| format!("未定义当前作用域变量：{n}"))?;
                *slot = value;
            }
            Instruction::Unary(op) => {
                let v = frame.pop()?;
                frame.stack.push(unary(op, v)?);
            }
            Instruction::Binary(op) => {
                let b = frame.pop()?;
                let a = frame.pop()?;
                frame.stack.push(binary(op, a, b)?);
            }
            Instruction::RequireBool => {
                let b = boolean(frame.pop()?)?;
                frame.stack.push(Value::Bool(b));
            }
            Instruction::Print => output(&frame.pop()?.to_string())?,
            Instruction::Display => {
                let value = frame.pop()?;
                if value != Value::Null {
                    let text = match &value {
                        Value::Text(s) => format!("{s:?}"),
                        _ => value.to_string(),
                    };
                    output(&text)?;
                    self.globals.insert("_".into(), value);
                }
            }
            Instruction::Pop => { frame.pop()?; }
            Instruction::Jump(target) => frame.pc = target,
            Instruction::JumpIfFalse(target) => {
                if !boolean(frame.pop()?)? { frame.pc = target; }
            }
            Instruction::ForStart(n, target) => {
                let end = integer(frame.pop()?)?;
                let start = integer(frame.pop()?)?;
                if start > end {
                    frame.pc = target;
                } else {
                    frame.bindings(&mut self.globals).insert(n.clone(), Value::Int(start));
                    frame.ranges.push(RangeFrame { name: n, current: start, end });
                }
            }
            Instruction::ForNext(target) => {
                let range = frame.ranges.last_mut().ok_or("循环栈为空")?;
                if range.current < range.end {
                    range.current += 1;
                    let name = range.name.clone();
                    let value = Value::Int(range.current);
                    frame.bindings(&mut self.globals).insert(name, value);
                    frame.pc = target;
                } else {
                    frame.ranges.pop();
                }
            }
            Instruction::Function(name, params, body) => {
                if depth != 1 { return Err("函数只能在主程序定义".into()); }
                self.functions.insert(name, Function { params, code: Arc::from(body) });
            }
            Instruction::Call(name, count) => {
                if depth >= MAX_FRAMES { return Err("函数调用深度超过上限".into()); }
                let function = self.functions.get(&name).ok_or_else(|| format!("未定义函数：{name}"))?;
                if count != function.params.len() {
                    return Err(format!("函数 {name} 需要 {} 个参数，实际收到 {count} 个", function.params.len()));
                }
                let start = frame.stack.len().checked_sub(count).ok_or("操作数栈为空")?;
                let args = frame.stack.split_off(start);
                let locals = function.params.iter().cloned().zip(args).collect();
                let code = Arc::clone(&function.code);
                frames.push(Frame::new(name, code, Some(locals)));
                return Ok(());
            }
            Instruction::Return => {
                if depth == 1 { return Err("主程序不能执行返回指令".into()); }
                let value = frame.pop()?;
                if !frame.stack.is_empty() { return Err("函数返回时操作数栈不平衡".into()); }
                frames.pop();
                frames.last_mut().ok_or("调用栈为空")?.stack.push(value);
                return Ok(());
            }
        }
        if frame.pc > frame.code.len() { return Err("无效的字节码跳转地址".into()); }
        Ok(())
    }

    pub fn line(&mut self, source: &str, interactive: bool) -> Result<Vec<String>, String> {
        self.run(&compile(source, interactive)?)
    }
}
