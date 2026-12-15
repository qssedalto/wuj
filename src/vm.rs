use crate::compiler::{compile, Instruction};
use crate::diagnostic::runtime_trace;
use crate::environment::Environment;
use crate::{containers, stdlib, modules, notation_runtime};
use crate::notation_runtime::MathFrame;
use crate::value::{binary, boolean, unary, Value};
use std::{collections::HashMap, path::{Path, PathBuf}, sync::Arc};

const DEFAULT_LIMIT: usize = 10_000_000;
const MAX_FRAMES: usize = 256;

#[derive(Clone)]
struct Function {
    params: Vec<String>,
    defaults: Vec<Value>,
    variadic: Option<String>,
    code: Arc<[Instruction]>,
}

#[derive(Default)]
struct Scope {
    globals: Environment,
    functions: HashMap<String, Function>,
    aliases: HashMap<String, modules::ModuleRef>,
}

struct Module {
    scope: Scope,
    loading: bool,
}

pub struct Vm {
    main: Scope,
    modules: HashMap<PathBuf, Module>,
    base_dir: PathBuf,
    instruction_limit: usize,
}

impl Default for Vm {
    fn default() -> Self {
        Self {
            main: Scope::default(),
            modules: HashMap::new(),
            base_dir: PathBuf::from("."),
            instruction_limit: DEFAULT_LIMIT,
        }
    }
}

enum RangeFrame {
    Numeric { name: String, current: i64, end: i64 },
    Items { name: String, values: Arc<[Value]>, next: usize },
}

struct Handler {
    target: usize,
    binding: String,
    stack_len: usize,
    range_len: usize,
    math_len: usize,
}

struct Frame {
    module: Option<PathBuf>,
    imported_as: Option<(Option<PathBuf>, String)>,
    handlers: Vec<Handler>,
    math: Vec<MathFrame>,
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
        Self { name, code, pc: 0, line: 1, locals, stack: Vec::new(), ranges: Vec::new(), module: None, imported_as: None, handlers: Vec::new(), math: Vec::new() }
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
    pub fn set_base_dir(&mut self, path: impl AsRef<Path>) {
        self.base_dir = path.as_ref().to_owned();
    }

    fn scope(&self, module: Option<&PathBuf>) -> &Scope {
        match module { Some(path) => &self.modules[path].scope, None => &self.main }
    }

    fn scope_mut(&mut self, module: Option<&PathBuf>) -> &mut Scope {
        match module {
            Some(path) => &mut self.modules.get_mut(path).expect("active module exists").scope,
            None => &mut self.main,
        }
    }

    fn recover(&mut self, frames: &mut Vec<Frame>, message: String) -> bool {
        let Some(at) = frames.iter().rposition(|frame| !frame.handlers.is_empty()) else { return false; };
        while frames.len() > at + 1 {
            let frame = frames.pop().expect("frame exists");
            if frame.imported_as.is_some() {
                if let Some(path) = frame.module { self.modules.remove(&path); }
            }
        }
        let frame = frames.last_mut().expect("handler frame exists");
        let handler = frame.handlers.pop().expect("handler exists");
        frame.stack.truncate(handler.stack_len);
        frame.ranges.truncate(handler.range_len);
        frame.math.truncate(handler.math_len);
        frame.pc = handler.target;
        let scope = self.scope_mut(frame.module.as_ref());
        frame.bindings(&mut scope.globals).define(handler.binding, Value::Text(message));
        true
    }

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
        let result = self.run_inner(code, &mut output);
        self.modules.retain(|_, module| !module.loading);
        result
    }

    fn run_inner(&mut self, code: &[Instruction], output: &mut impl FnMut(&str) -> Result<(), String>) -> Result<(), String> {
        let mut frames = vec![Frame::new("主程序".into(), Arc::from(code), None)];
        let mut steps = 0;
        loop {
            let depth = frames.len();
            let instruction = {
                let frame = frames.last_mut().ok_or("调用栈为空")?;
                if frame.pc == frame.code.len() {
                    if frame.imported_as.is_some() {
                        if !frame.stack.is_empty() || !frame.ranges.is_empty() || !frame.handlers.is_empty() || !frame.math.is_empty() {
                            return Err(trace(&frames, "模块执行结束时栈不平衡"));
                        }
                        let frame = frames.pop().expect("import frame exists");
                        let path = frame.module.expect("module path exists");
                        let (parent, alias) = frame.imported_as.expect("import target exists");
                        self.modules.get_mut(&path).expect("loaded module exists").loading = false;
                        self.scope_mut(parent.as_ref()).aliases.insert(alias, modules::ModuleRef::File(path));
                        continue;
                    }
                    if depth != 1 {
                        return Err(trace(&frames, "函数缺少返回指令"));
                    }
                    if !frame.stack.is_empty() || !frame.ranges.is_empty() || !frame.handlers.is_empty() || !frame.math.is_empty() {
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
            let result = self.step(&mut frames, instruction, output);
            if let Err(message) = result {
                let message = trace(&frames, &message);
                if !self.recover(&mut frames, message.clone()) { return Err(message); }
            }
        }
    }

    fn step(&mut self, frames: &mut Vec<Frame>, instruction: Instruction, output: &mut impl FnMut(&str) -> Result<(), String>) -> Result<(), String> {
        let depth = frames.len();
        let frame = frames.last_mut().ok_or("调用栈为空")?;
        let module = frame.module.clone();
        match instruction {
            Instruction::Line(n) => frame.line = n,
            Instruction::Constant(v) => frame.stack.push(v),
            Instruction::BuildSet(n) => { let values = frame.take(n)?; frame.stack.push(notation_runtime::make_set(values)?); }
            Instruction::BuildList(n) => { let values = frame.take(n)?; frame.stack.push(Value::List(values.into())); }
            Instruction::BuildTuple(n) => { let values = frame.take(n)?; frame.stack.push(Value::Tuple(values.into())); }
            Instruction::BuildMap(n) => { let values = frame.take(n.checked_mul(2).ok_or("字典过大")?)?; frame.stack.push(containers::map(values)?); }
            Instruction::Index => { let key = frame.pop()?; let value = frame.pop()?; frame.stack.push(containers::index(value, key)?); }
            Instruction::Slice => { let step = frame.pop()?; let end = frame.pop()?; let start = frame.pop()?; let value = frame.pop()?; frame.stack.push(containers::slice(value, start, end, step)?); }
            Instruction::DropLoop => { frame.ranges.pop().ok_or("循环栈为空")?; }
            Instruction::Load(n) => {
                let scope = self.scope(frame.module.as_ref());
                let value = if let Some((alias, member)) = n.split_once('.') {
                    match scope.aliases.get(alias).ok_or_else(|| format!("未引入模块：{alias}"))? {
                        modules::ModuleRef::File(path) => self.scope(Some(path)).globals.get(member).cloned().ok_or_else(|| format!("未定义模块变量：{n}"))?,
                        modules::ModuleRef::Native(native) => modules::constant(native, member).ok_or_else(|| format!("模块成员不是变量：{n}"))?,
                    }
                } else {
                    if let Some(binder) = frame.math.iter().rev().find(|m| m.name == n) { binder.current() }
                    else if let Ok(value) = Environment::resolve(frame.locals.as_ref(), &scope.globals, &n) { value.clone() }
                    else { match n.as_str() { "π" => Value::Float(std::f64::consts::PI), "e" => Value::Float(std::f64::consts::E), _ => return Err(format!("未定义变量：{n}")) } }
                };
                frame.stack.push(value);
            }
            Instruction::Store(n) => {
                let value = frame.pop()?;
                frame.bindings(&mut self.scope_mut(module.as_ref()).globals).define(n, value);
            }
            Instruction::Assign(n) => {
                let value = frame.pop()?;
                frame.bindings(&mut self.scope_mut(module.as_ref()).globals).assign(&n, value)?;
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
            Instruction::CompareNext(op, target) => {
                let rhs = frame.pop()?;
                let lhs = frame.pop()?;
                if boolean(binary(op, lhs, rhs.clone())?)? { frame.stack.push(rhs); }
                else { frame.stack.push(Value::Bool(false)); frame.pc = target; }
            }
            Instruction::JumpIfTruth(expected, target) => {
                if crate::value::truth(frame.stack.last().ok_or("操作数栈为空")?) == expected { frame.pc = target; }
            }
            Instruction::FoldStart(name, product, target) => {
                let end = frame.pop()?; let start = frame.pop()?;
                match MathFrame::fold(name, start, end, product)? {
                    Ok(math) => frame.math.push(math),
                    Err(identity) => { frame.stack.push(identity); frame.pc = target; }
                }
            }
            Instruction::SampleStart(name, derivative, target) => {
                let end = frame.pop()?; let start = frame.pop()?;
                match MathFrame::sample(name, start, end, derivative)? {
                    Ok(math) => frame.math.push(math),
                    Err(identity) => { frame.stack.push(identity); frame.pc = target; }
                }
            }
            Instruction::MathNext(target) => {
                let value = frame.pop()?;
                let math = frame.math.last_mut().ok_or("数学计算栈为空")?;
                if let Some(result) = math.advance(value)? {
                    frame.math.pop(); frame.stack.push(result);
                } else { frame.pc = target; }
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
                    self.scope_mut(frame.module.as_ref()).globals.define("_".into(), value);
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
                    frame.bindings(&mut self.scope_mut(module.as_ref()).globals).define(n.clone(), Value::Int(start));
                    frame.ranges.push(RangeFrame::Numeric { name: n, current: start, end });
                }
            }
            Instruction::ForNext(target) => {
                let Some(RangeFrame::Numeric { name, current, end }) = frame.ranges.last_mut() else { return Err("数值循环栈错误".into()); };
                if *current < *end {
                    *current += 1;
                    let name = name.clone();
                    let value = Value::Int(*current);
                    frame.bindings(&mut self.scope_mut(module.as_ref()).globals).define(name, value);
                    frame.pc = target;
                } else { frame.ranges.pop(); }
            }
            Instruction::EachStart(name, target) => {
                let values = containers::iterable(frame.pop()?)?;
                if let Some(first) = values.first() {
                    frame.bindings(&mut self.scope_mut(module.as_ref()).globals).define(name.clone(), first.clone());
                    frame.ranges.push(RangeFrame::Items { name, values, next: 1 });
                } else { frame.pc = target; }
            }
            Instruction::EachNext(target) => {
                let Some(RangeFrame::Items { name, values, next }) = frame.ranges.last_mut() else { return Err("遍历循环栈错误".into()); };
                if let Some(value) = values.get(*next) {
                    *next += 1;
                    let name = name.clone();
                    let value = value.clone();
                    frame.bindings(&mut self.scope_mut(module.as_ref()).globals).define(name, value);
                    frame.pc = target;
                } else { frame.ranges.pop(); }
            }
            Instruction::SetIndex(name, count) => {
                let replacement = frame.pop()?;
                let keys = frame.take(count)?;
                let scope = self.scope_mut(module.as_ref());
                let bindings = frame.bindings(&mut scope.globals);
                let old = bindings.get(&name).cloned().ok_or_else(|| format!("未定义当前作用域变量：{name}"))?;
                let updated = containers::set_path(old, &keys, replacement)?;
                bindings.assign(&name, updated)?;
            }
            Instruction::PushHandler(target, binding) => {
                if target >= frame.code.len() { return Err("无效异常处理地址".into()); }
                frame.handlers.push(Handler { target, binding, stack_len: frame.stack.len(), range_len: frame.ranges.len(), math_len: frame.math.len() });
            }
            Instruction::PopHandler => { frame.handlers.pop().ok_or("异常处理栈为空")?; }
            Instruction::Raise => return Err(format!("抛出：{}", frame.pop()?)),
            Instruction::Import(path, alias, native) => {
                if frame.locals.is_some() { return Err("引入只能在模块顶层使用".into()); }
                if native {
                    if !modules::is_native(&path) { return Err(format!("未知标准库模块：{path}")); }
                    self.scope_mut(module.as_ref()).aliases.insert(alias, modules::ModuleRef::Native(path));
                } else {
                    let directory = module.as_deref().and_then(Path::parent).unwrap_or(&self.base_dir);
                    let path = modules::resolve(directory, &path)?;
                    if let Some(loaded) = self.modules.get(&path) {
                        if loaded.loading { return Err(format!("循环引入：{}", path.display())); }
                        self.scope_mut(module.as_ref()).aliases.insert(alias, modules::ModuleRef::File(path));
                    } else {
                        if depth >= MAX_FRAMES { return Err("模块引入深度超过上限".into()); }
                        let source = std::fs::read_to_string(&path).map_err(|e| format!("读取模块 {}：{e}", path.display()))?;
                        let code = compile(&source, false).map_err(|e| format!("模块 {}：{e}", path.display()))?;
                        self.modules.insert(path.clone(), Module { scope: Scope::default(), loading: true });
                        let mut next = Frame::new(path.display().to_string(), code.into(), None);
                        next.module = Some(path);
                        next.imported_as = Some((module, alias));
                        frames.push(next);
                        return Ok(());
                    }
                }
            }
            Instruction::Function(name, params, default_count, variadic, body) => {
                if frame.locals.is_some() { return Err("函数只能在模块顶层定义".into()); }
                if default_count > params.len() { return Err("默认参数数目无效".into()); }
                let defaults = frame.take(default_count)?;
                self.scope_mut(module.as_ref()).functions.insert(name, Function { params, defaults, variadic, code: Arc::from(body) });
            }
            Instruction::Call(name, count) => {
                let start = frame.stack.len().checked_sub(count).ok_or("操作数栈为空")?;
                let scope = self.scope(module.as_ref());
                let (target, member, qualified) = if let Some((alias, member)) = name.split_once('.') {
                    match scope.aliases.get(alias).ok_or_else(|| format!("未引入模块：{alias}"))? {
                        modules::ModuleRef::Native(native) => {
                            if !modules::exports(native, member) { return Err(format!("未定义模块函数：{name}")); }
                            let value = stdlib::call(member, &frame.stack[start..]).ok_or("标准库函数缺失")??;
                            frame.stack.truncate(start);
                            frame.stack.push(value);
                            return Ok(());
                        }
                        modules::ModuleRef::File(path) => (Some(path.clone()), member, true),
                    }
                } else { (module.clone(), name.as_str(), false) };
                let Some(function) = self.scope(target.as_ref()).functions.get(member) else {
                    if qualified { return Err(format!("未定义模块函数：{name}")); }
                    let value = if member == "print" {
                        output(&frame.stack[start..].iter().map(ToString::to_string).collect::<Vec<_>>().join(" "))?;
                        Value::Null
                    } else { stdlib::call(member, &frame.stack[start..]).ok_or_else(|| format!("未定义函数：{name}"))?? };
                    frame.stack.truncate(start);
                    frame.stack.push(value);
                    return Ok(());
                };
                if depth >= MAX_FRAMES { return Err("函数调用深度超过上限".into()); }
                let required = function.params.len() - function.defaults.len();
                if count < required || (count > function.params.len() && function.variadic.is_none()) {
                    return Err(format!("函数 {name} 参数数目不匹配（至少 {required} 个）"));
                }
                let mut args = frame.stack.split_off(start);
                let extra = if args.len() > function.params.len() { args.split_off(function.params.len()) } else { Vec::new() };
                for i in args.len()..function.params.len() { args.push(function.defaults[i-required].clone()); }
                let mut locals = Environment::from_parameters(&function.params, args);
                if let Some(rest) = &function.variadic { locals.define(rest.clone(), Value::Tuple(extra.into())); }
                let mut next = Frame::new(name, Arc::clone(&function.code), Some(locals));
                next.module = target;
                frames.push(next);
                return Ok(());
            }
            Instruction::Return => {
                if frame.locals.is_none() { return Err("主程序不能执行返回指令".into()); }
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
