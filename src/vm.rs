use crate::compiler::{compile, Instruction};
use crate::diagnostic::runtime_trace;
use crate::environment::Environment;
use crate::{containers, stdlib};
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
    globals: Environment,
    functions: HashMap<String, Function>,
    instruction_limit: usize,
}

impl Default for Vm {
    fn default() -> Self {
        Self {
            globals: Environment::default(),
            functions: HashMap::new(),
            instruction_limit: DEFAULT_LIMIT,
        }
    }
}

enum RangeFrame {
    Numeric { name: String, current: i64, end: i64 },
    Items { name: String, values: Arc<[Value]>, next: usize },
}

struct Frame {
    name: String,
    code: Arc<[Instruction]>,
    pc: usize,
    line: usize,
    locals: Option<Environment>,
    stack: Vec<Value>,
    ranges: Vec<RangeFrame>,
}

impl Frame {
    fn new(name: String, code: Arc<[Instruction]>, locals: Option<Environment>) -> Self {
        Self { name, code, pc: 0, line: 1, locals, stack: Vec::new(), ranges: Vec::new() }
    }

    fn pop(&mut self) -> Result<Value, String> {
        self.stack.pop().ok_or_else(|| "操作数栈为空".into())
    }

    fn take(&mut self, count: usize) -> Result<Vec<Value>, String> {
        let start = self.stack.len().checked_sub(count).ok_or("操作数栈为空")?;
        Ok(self.stack.split_off(start))
    }

    fn bindings<'a>(&'a mut self, globals: &'a mut Environment) -> &'a mut Environment {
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
    runtime_trace(message, frames.iter().rev().map(|frame| (frame.name.as_str(), frame.line)))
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
            Instruction::BuildList(n) => { let values = frame.take(n)?; frame.stack.push(Value::List(values.into())); }
            Instruction::BuildTuple(n) => { let values = frame.take(n)?; frame.stack.push(Value::Tuple(values.into())); }
            Instruction::BuildMap(n) => { let values = frame.take(n.checked_mul(2).ok_or("字典过大")?)?; frame.stack.push(containers::map(values)?); }
            Instruction::Index => { let key = frame.pop()?; let value = frame.pop()?; frame.stack.push(containers::index(value, key)?); }
            Instruction::Slice => { let step = frame.pop()?; let end = frame.pop()?; let start = frame.pop()?; let value = frame.pop()?; frame.stack.push(containers::slice(value, start, end, step)?); }
            Instruction::DropLoop => { frame.ranges.pop().ok_or("循环栈为空")?; }
            Instruction::Load(n) => {
                let value = Environment::resolve(frame.locals.as_ref(), &self.globals, &n)?.clone();
                frame.stack.push(value);
            }
            Instruction::Store(n) => {
                let value = frame.pop()?;
                frame.bindings(&mut self.globals).define(n, value);
            }
            Instruction::Assign(n) => {
                let value = frame.pop()?;
                frame.bindings(&mut self.globals).assign(&n, value)?;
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
                    let text = value.repr();
                    output(&text)?;
                    self.globals.define("_".into(), value);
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
                    frame.bindings(&mut self.globals).define(n.clone(), Value::Int(start));
                    frame.ranges.push(RangeFrame::Numeric { name: n, current: start, end });
                }
            }
            Instruction::ForNext(target) => {
                let Some(RangeFrame::Numeric { name, current, end }) = frame.ranges.last_mut() else { return Err("数值循环栈错误".into()); };
                if *current < *end {
                    *current += 1;
                    let name = name.clone();
                    let value = Value::Int(*current);
                    frame.bindings(&mut self.globals).define(name, value);
                    frame.pc = target;
                } else { frame.ranges.pop(); }
            }
            Instruction::EachStart(name, target) => {
                let values = containers::iterable(frame.pop()?)?;
                if let Some(first) = values.first() {
                    frame.bindings(&mut self.globals).define(name.clone(), first.clone());
                    frame.ranges.push(RangeFrame::Items { name, values, next: 1 });
                } else { frame.pc = target; }
            }
            Instruction::EachNext(target) => {
                let Some(RangeFrame::Items { name, values, next }) = frame.ranges.last_mut() else { return Err("遍历循环栈错误".into()); };
                if let Some(value) = values.get(*next) {
                    *next += 1;
                    let name = name.clone();
                    let value = value.clone();
                    frame.bindings(&mut self.globals).define(name, value);
                    frame.pc = target;
                } else { frame.ranges.pop(); }
            }
            Instruction::Function(name, params, body) => {
                if depth != 1 { return Err("函数只能在主程序定义".into()); }
                self.functions.insert(name, Function { params, code: Arc::from(body) });
            }
            Instruction::Call(name, count) => {
                let start = frame.stack.len().checked_sub(count).ok_or("操作数栈为空")?;
                if !self.functions.contains_key(&name) {
                    let args = &frame.stack[start..];
                    let value = stdlib::call(&name, args)
                        .ok_or_else(|| format!("未定义函数：{name}"))??;
                    frame.stack.truncate(start);
                    frame.stack.push(value);
                    return Ok(());
                }
                if depth >= MAX_FRAMES { return Err("函数调用深度超过上限".into()); }
                let function = self.functions.get(&name).ok_or_else(|| format!("未定义函数：{name}"))?;
                if count != function.params.len() {
                    return Err(format!("函数 {name} 需要 {} 个参数，实际收到 {count} 个", function.params.len()));
                }
                let args = frame.stack.split_off(start);
                let locals = Environment::from_parameters(&function.params, args);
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
