use std::io::{self, Write};
use tianshu::{compile, Vm};

fn main() {
    if let Err(e) = entry() {
        eprintln!("天枢错误：{e}");
        std::process::exit(1);
    }
}
fn entry() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut vm = Vm::default();
    match args.as_slice() {
        [] => {
            println!("天枢 Tianshu {} · 输入退出结束", env!("CARGO_PKG_VERSION"));
            loop {
                print!("天枢 > ");
                io::stdout().flush().map_err(|e| e.to_string())?;
                let mut line = String::new();
                if io::stdin().read_line(&mut line).map_err(|e| e.to_string())? == 0 || line.trim() == "退出" { break; }
                match vm.line(&line, true) {
                    Ok(out) => for x in out { println!("{x}"); },
                    Err(e) => eprintln!("天枢错误：{e}"),
                }
            }
        }
        [flag] if flag == "--version" => println!("天枢 Tianshu {}", env!("CARGO_PKG_VERSION")),
        [cmd, path] if cmd == "run" || cmd == "dis" => {
            let source = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
            for (i, line) in source.lines().enumerate() {
                let code = compile(line, false).map_err(|e| format!("第 {} 行：{e}", i + 1))?;
                if cmd == "dis" {
                    for ins in code { println!("{ins:?}"); }
                } else {
                    for x in vm.run(&code).map_err(|e| format!("第 {} 行：{e}", i + 1))? { println!("{x}"); }
                }
            }
        }
        _ => return Err("用法：tianshu [--version | run 文件 | dis 文件]".into()),
    }
    Ok(())
}
