//! Terminal presentation and input lifecycle, separate from the Wuj VM.
use std::io::{self, BufRead, Write};
use wuj::{compile_program, Vm};

const PRIMARY: &str = ">>> ";
const SECONDARY: &str = "... ";

fn exit_command(line: &str) -> bool {
    matches!(line.trim(), "退出" | "退出()" | "退出（）" | "exit" | "exit()" | "quit" | "quit()")
}

pub(crate) fn run(
    vm: &mut Vm,
    input: &mut impl BufRead,
    output: &mut impl Write,
    errors: &mut impl Write,
) -> io::Result<()> {
    let mut buffer = String::new();
    loop {
        write!(output, "{}", if buffer.is_empty() { PRIMARY } else { SECONDARY })?;
        output.flush()?;
        let mut line = String::new();
        match input.read_line(&mut line) {
            Ok(0) => {
                writeln!(output)?;
                if !buffer.is_empty() {
                    if let Err(e) = compile_program(&buffer, true) {
                        writeln!(errors, "{e}")?;
                    }
                }
                return Ok(());
            }
            Ok(_) => {}
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {
                buffer.clear();
                writeln!(errors, "\nKeyboardInterrupt")?;
                continue;
            }
            Err(e) => return Err(e),
        }
        if buffer.is_empty() && exit_command(&line) {
            return Ok(());
        }
        buffer.push_str(&line);
        match compile_program(&buffer, true) {
            Err(e) if e.incomplete => continue,
            Err(e) => writeln!(errors, "{e}")?,
            Ok(code) => {
                if let Err(e) = vm.run_with_output(&code, |text| {
                    writeln!(output, "{text}").and_then(|()| output.flush()).map_err(|e| e.to_string())
                }) {
                    writeln!(errors, "{e}")?;
                }
            }
        }
        buffer.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn prompts_and_recovery() {
        let mut vm = Vm::default();
        let mut input = Cursor::new("定义 甲 为 1\n如果 真：\n甲 = 2\n结束\n1 / 0\n甲\nexit()\n");
        let mut out = Vec::new();
        let mut err = Vec::new();
        run(&mut vm, &mut input, &mut out, &mut err).unwrap();
        assert_eq!(String::from_utf8(out).unwrap(), ">>> >>> ... ... >>> >>> 2\n>>> ");
        assert!(String::from_utf8(err).unwrap().contains("除数不能为零"));
    }

    #[test]
    fn eof_does_not_print_farewell() {
        let mut vm = Vm::default();
        let mut out = Vec::new();
        let mut err = Vec::new();
        run(&mut vm, &mut Cursor::new(""), &mut out, &mut err).unwrap();
        assert_eq!(out, b">>> \n");
        assert!(err.is_empty());
    }
}
