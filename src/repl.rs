//! Terminal presentation and input lifecycle, separate from the Wuj VM.
use std::io::{self, BufRead, Write};
use wuj::Interpreter;

const PRIMARY: &str = ">>> ";
const SECONDARY: &str = "... ";
const PASTE_START: &str = "\x1b[200~";
const PASTE_END: &str = "\x1b[201~";

fn exit_command(line: &str) -> bool {
    matches!(line.trim(), "退出" | "退出()" | "退出（）" | "exit" | "exit()" | "quit" | "quit()")
}

pub(crate) fn run(
    vm: &mut Interpreter,
    input: &mut impl BufRead,
    output: &mut impl Write,
    errors: &mut impl Write,
) -> io::Result<()> {
    let mut buffer = String::new();
    let mut pasting = false;
    loop {
        if !pasting {
            write!(output, "{}", if buffer.is_empty() { PRIMARY } else { SECONDARY })?;
            output.flush()?;
        }
        let mut line = String::new();
        match input.read_line(&mut line) {
            Ok(0) => {
                writeln!(output)?;
                if pasting {
                    writeln!(errors, "粘贴未完成")?;
                } else if !buffer.is_empty() {
                    if let Err(e) = Interpreter::compile(&buffer, true) {
                        writeln!(errors, "{e}")?;
                    }
                }
                return Ok(());
            }
            Ok(_) => {}
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {
                buffer.clear();
                pasting = false;
                writeln!(errors, "\nKeyboardInterrupt")?;
                continue;
            }
            Err(e) => return Err(e),
        }
        // A bracketed paste may span multiple canonical terminal reads.
        // Compile only once its end marker has arrived (and the terminal has
        // delivered the final line, normally on Enter).
        let mut pasted_line = pasting;
        let mut rest = line.as_str();
        while let Some(index) = rest.find(if pasting { PASTE_END } else { PASTE_START }) {
            buffer.push_str(&rest[..index]);
            rest = &rest[index + if pasting { PASTE_END.len() } else { PASTE_START.len() }..];
            pasting = !pasting;
            pasted_line = true;
        }
        if !pasted_line && buffer.is_empty() && exit_command(rest) {
            return Ok(());
        }
        buffer.push_str(rest);
        if pasting { continue; }
        match Interpreter::compile(&buffer, true) {
            Err(e) if e.incomplete => continue,
            Err(e) => writeln!(errors, "{e}")?,
            Ok(code) => {
                if let Err(e) = vm.run_compiled_with_output(&code, |text| {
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
        let mut vm = Interpreter::default();
        let mut input = Cursor::new("定义 甲 为 1\n如果 真：\n甲 = 2\n结束\n1 / 0\n甲\nexit()\n");
        let mut out = Vec::new();
        let mut err = Vec::new();
        run(&mut vm, &mut input, &mut out, &mut err).unwrap();
        assert_eq!(String::from_utf8(out).unwrap(), ">>> >>> ... ... >>> >>> 2\n>>> ");
        assert!(String::from_utf8(err).unwrap().contains("除数不能为零"));
    }

    #[test]
    fn eof_does_not_print_farewell() {
        let mut vm = Interpreter::default();
        let mut out = Vec::new();
        let mut err = Vec::new();
        run(&mut vm, &mut Cursor::new(""), &mut out, &mut err).unwrap();
        assert_eq!(out, b">>> \n");
        assert!(err.is_empty());
    }
}
