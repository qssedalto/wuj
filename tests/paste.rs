use std::io::Write;
use std::process::{Command, Stdio};

#[test]
fn bracketed_paste_compiles_as_a_batch() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_wuj"))
        .args(["-q", "-i"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn().unwrap();
    child.stdin.take().unwrap().write_all(
        "\x1b[200~定义 甲 为 １\n对于 数 从 １ 到 ３：\n甲 ＝ 甲 ＋ 数\n结束\n输出 甲\n\x1b[201~\n甲\nexit()\n".as_bytes()
    ).unwrap();
    let result = child.wait_with_output().unwrap();
    assert!(result.status.success());
    assert!(result.stderr.is_empty(), "{:?}", result.stderr);
    assert_eq!(String::from_utf8(result.stdout).unwrap(), ">>> 7\n>>> 7\n>>> ");
}

#[test]
fn invalid_paste_does_not_execute_earlier_lines() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_wuj"))
        .args(["-q", "-i"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn().unwrap();
    child.stdin.take().unwrap().write_all(
        "\x1b[200~输出 999\n输出 1？\x1b[201~\n输出 2\nexit()\n".as_bytes()
    ).unwrap();
    let result = child.wait_with_output().unwrap();
    assert!(result.status.success());
    assert!(!result.stderr.is_empty());
    assert_eq!(String::from_utf8(result.stdout).unwrap(), ">>> >>> 2\n>>> ");
}
