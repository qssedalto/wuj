mod repl;

use std::io::{self, IsTerminal, Read, Write};
use std::process::ExitCode;
use wuj::Interpreter;

const HELP: &str = "用法：wuj [-q] [-i] [文件 | - | -c 代码]\n       wuj run 文件 | dis 文件 | check 文件\n       wuj -V | --version | -h | --help";

fn main() -> ExitCode {
    match entry() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

fn version() -> String {
    format!("Wuj {}", env!("CARGO_PKG_VERSION"))
}

fn execute(vm: &mut Interpreter, source: &str, filename: &str) -> Result<(), String> {
    if !matches!(filename, "<stdin>" | "<command>") {
        let path = std::path::Path::new(filename).canonicalize().map_err(|e| e.to_string())?;
        if let Some(parent) = path.parent() { vm.set_base_dir(parent); }
    }
    let code = Interpreter::compile(source, false).map_err(|e| format!("{filename}: {e}"))?;
    let mut out = io::stdout().lock();
    vm.run_compiled_with_output(&code, |text| {
        writeln!(out, "{text}").and_then(|()| out.flush()).map_err(|e| e.to_string())
    })
    .map_err(|e| format!("{filename}: {e}"))
}

fn read_stdin() -> Result<String, String> {
    let mut source = String::new();
    io::stdin().read_to_string(&mut source).map_err(|e| e.to_string())?;
    Ok(source)
}

fn read_file(path: &str) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))
}

fn console(vm: &mut Interpreter, banner: bool) -> Result<(), String> {
    let stdin = io::stdin();
    let mut input = stdin.lock();
    let mut output = io::stdout().lock();
    let mut errors = io::stderr().lock();
    if banner {
        writeln!(errors, "甲 & 戊 {}", version()).map_err(|e| e.to_string())?;
        errors.flush().map_err(|e| e.to_string())?;
    }
    let bracketed = stdin.is_terminal() && io::stdout().is_terminal();
    if bracketed {
        write!(output, "\x1b[?2004h").and_then(|()| output.flush()).map_err(|e| e.to_string())?;
    }
    let result = repl::run(vm, &mut input, &mut output, &mut errors);
    if bracketed {
        write!(output, "\x1b[?2004l").and_then(|()| output.flush()).map_err(|e| e.to_string())?;
    }
    result.map_err(|e| e.to_string())
}

fn entry() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut vm = Interpreter::default();
    let mut quiet = false;
    let mut inspect = false;
    let mut rest = args.as_slice();
    while let Some(flag) = rest.first() {
        match flag.as_str() {
            "-q" => quiet = true,
            "-i" => inspect = true,
            "-V" | "--version" => { println!("{}", version()); return Ok(()); }
            "-h" | "--help" => { println!("{HELP}"); return Ok(()); }
            "--" => { rest = &rest[1..]; break; }
            _ => break,
        }
        rest = &rest[1..];
    }
    let result = match rest {
        [] if inspect || io::stdin().is_terminal() => return console(&mut vm, !quiet),
        [] => execute(&mut vm, &read_stdin()?, "<stdin>"),
        [dash] if dash == "-" => execute(&mut vm, &read_stdin()?, "<stdin>"),
        [flag, source] if flag == "-c" => execute(&mut vm, source, "<command>"),
        [cmd, path] if cmd == "run" => execute(&mut vm, &read_file(path)?, path),
        [cmd, path] if matches!(cmd.as_str(), "dis" | "check") => {
            let source = read_file(path)?;
            let code = Interpreter::compile(&source, false).map_err(|e| format!("{path}: {e}"))?;
            if cmd == "dis" {
                for (pc, instruction) in code.iter().enumerate() {
                    println!("{pc:04}  {instruction:?}");
                }
            }
            return Ok(());
        }
        [path] if !path.starts_with('-') => execute(&mut vm, &read_file(path)?, path),
        _ => return Err(format!("无效的命令行参数\n{HELP}")),
    };
    if inspect {
        if let Err(e) = result { eprintln!("{e}"); }
        console(&mut vm, false)
    } else {
        result
    }
}
