use std::io::{self, Write};
use wuj::{compile_program, Vm};

fn main() {
    if let Err(e) = entry() {
        eprintln!("甲 & 戊错误：{e}");
        std::process::exit(1);
    }
}

fn repl(vm: &mut Vm) -> Result<(), String> {
    println!("甲 & 戊 Wuj {} · 输入退出结束", env!("CARGO_PKG_VERSION"));
    let mut buffer = String::new();
    loop {
        print!("{}", if buffer.is_empty() { "甲 & 戊 > " } else { "... > " });
        io::stdout().flush().map_err(|e| e.to_string())?;
        let mut line = String::new();
        if io::stdin().read_line(&mut line).map_err(|e| e.to_string())? == 0 {
            if !buffer.is_empty() { eprintln!("甲 & 戊错误：输入结束，未完成的语句块已丢弃"); }
            break;
        }
        if line.trim() == "退出" { break; }
        buffer.push_str(&line);
        match compile_program(&buffer, true) {
            Err(e) if e.incomplete => continue,
            Err(e) => eprintln!("甲 & 戊错误：{e}"),
            Ok(code) => match vm.run(&code) {
                Ok(out) => for x in out { println!("{x}"); },
                Err(e) => eprintln!("甲 & 戊错误：{e}"),
            }
        }
        buffer.clear();
    }
    Ok(())
}

fn entry() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut vm = Vm::default();
    match args.as_slice() {
        [] => repl(&mut vm)?,
        [flag] if flag == "--version" => println!("甲 & 戊 Wuj {}", env!("CARGO_PKG_VERSION")),
        [flag] if flag == "--help" || flag == "-h" => {
            println!("用法：wuj [--version | run 文件 | dis 文件 | check 文件]");
        }
        [cmd, path] if matches!(cmd.as_str(), "run" | "dis" | "check") => {
            let source = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
            let code = compile_program(&source, false).map_err(|e| e.to_string())?;
            match cmd.as_str() {
                "dis" => for (pc, ins) in code.iter().enumerate() { println!("{pc:04}  {ins:?}"); },
                "check" => println!("语法检查通过：{path}"),
                _ => for x in vm.run(&code)? { println!("{x}"); },
            }
        }
        _ => return Err("用法：wuj [--version | run 文件 | dis 文件 | check 文件]".into()),
    }
    Ok(())
}
