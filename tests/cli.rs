use std::io::Write;
use std::process::{Command, Output, Stdio};

fn invoke(args: &[&str], input: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_wuj"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
    child.wait_with_output().unwrap()
}

#[test]
fn piped_stdin_is_not_a_repl() {
    let out = invoke(&[], "1 + 2\n输出 4\n");
    assert!(out.status.success());
    assert_eq!(out.stdout, b"4\n");
    assert!(out.stderr.is_empty());
}

#[test]
fn command_mode_and_version() {
    let out = invoke(&["-c", "输出 2 + 3"], "");
    assert!(out.status.success());
    assert_eq!(out.stdout, b"5\n");
    let out = invoke(&["-V"], "");
    assert_eq!(String::from_utf8(out.stdout).unwrap(), format!("Wuj {}\n", env!("CARGO_PKG_VERSION")));
}

#[test]
fn explicit_interactive_mode() {
    let out = invoke(&["-q", "-i"], "1 + 2\n_ + 1\n空\nexit()\n");
    assert!(out.status.success());
    assert_eq!(out.stdout, b">>> 3\n>>> 4\n>>> >>> ");
    assert!(out.stderr.is_empty());
}

#[test]
fn prior_output_survives_runtime_error() {
    let out = invoke(&["-c", "输出 1\n输出 1 / 0"], "");
    assert!(!out.status.success());
    assert_eq!(out.stdout, b"1\n");
    assert!(String::from_utf8(out.stderr).unwrap().contains("除数不能为零"));
}

#[test]
fn syntax_error_prevents_partial_execution() {
    let out = invoke(&["-c", "输出 1\n如果 真："], "");
    assert!(!out.status.success());
    assert!(out.stdout.is_empty());
}

#[test]
fn display_differs_from_explicit_print() {
    let out = invoke(&["-q", "-i"], "\"中文\"\n输出 \"中文\"\n退出\n");
    assert!(out.status.success());
    assert_eq!(String::from_utf8(out.stdout).unwrap(), ">>> \"中文\"\n>>> 中文\n>>> ");
}
