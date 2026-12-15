use tianshu::{compile_program, Vm};

fn run(source: &str) -> Vec<String> {
    Vm::default().line(source, false).unwrap()
}

#[test]
fn old_syntax_and_precedence() {
    assert_eq!(run("定义 甲 为 100\n输出 甲 + 200\n输出 2 + 3 × 4\n输出 （2 + 3）× 4\n输出 -2 * 3\n输出 “你好” + “世界”"), ["300", "14", "20", "-6", "你好世界"]);
}
#[test]
fn float_and_integer_division() {
    assert_eq!(run("输出 5 / 2\n输出 5.0 / 2\n输出 1.25e2 + 0.5\n输出 -0.5"), ["2", "2.5", "125.5", "-0.5"]);
}
#[test]
fn logical_short_circuit() {
    assert_eq!(run("输出 假 且 (1 / 0 == 1)\n输出 真 或 未定义\n输出 非 假\n输出 2 ≤ 3 且 4 ≠ 5"), ["假", "真", "真", "真"]);
}
#[test]
fn nested_control_flow() {
    assert_eq!(run("定义 总和 为 0\n对于 数字 从 1 到 100：\n 如果 数字 % 2 == 0：\n 总和 = 总和 + 数字\n 否则：\n 总和 = 总和 + 0\n 结束\n结束\n输出 总和"), ["2550"]);
}
#[test]
fn while_and_assignment() {
    assert_eq!(run("定义 数 为 3\n当 数 > 0：\n 输出 数\n 数 = 数 - 1\n结束\n输出 数"), ["3", "2", "1", "0"]);
}
#[test]
fn nested_ranges_and_empty_range() {
    assert_eq!(run("对于 甲 从 1 到 2：\n 对于 乙 从 1 到 2：\n 输出 甲 × 10 + 乙\n 结束\n结束\n对于 丙 从 2 到 1：\n 输出 丙\n结束"), ["11", "12", "21", "22"]);
}
#[test]
fn maximum_range_boundary() {
    assert_eq!(run("对于 数 从 9223372036854775807 到 9223372036854775807：\n 输出 数\n结束"), ["9223372036854775807"]);
}
#[test]
fn repl_persists_state() {
    let mut vm = Vm::default();
    vm.line("定义 甲 为 100", true).unwrap();
    assert_eq!(vm.line("甲 + 200", true).unwrap(), ["300"]);
    vm.line("如果 真：\n甲 = 20\n结束", true).unwrap();
    assert_eq!(vm.line("甲", true).unwrap(), ["20"]);
}
#[test]
fn incomplete_and_invalid_blocks() {
    assert!(compile_program("如果 真：", false).unwrap_err().incomplete);
    assert!(!compile_program("结束", false).unwrap_err().incomplete);
    assert!(!compile_program("如果 真", false).unwrap_err().incomplete);
    assert!(!compile_program("当 真：\n否则：", false).unwrap_err().incomplete);
}
#[test]
fn runtime_errors_and_line_numbers() {
    for source in ["1 / 0", "未知", "1 +", "(1", "9223372036854775807 + 1", "1e999", "真 且 1", "如果 1：\n结束", "未定义 = 3", "对于 甲 从 1.0 到 2：\n结束"] {
        assert!(Vm::default().line(source, true).is_err(), "{source}");
    }
    let e = Vm::default().line("# 注释\n输出 1 / 0", false).unwrap_err();
    assert!(e.contains("第 2 行"), "{e}");
}
#[test]
fn instruction_budget() {
    let e = Vm::with_instruction_limit(100).line("当 真：\n结束", false).unwrap_err();
    assert!(e.contains("步数上限"), "{e}");
}
#[test]
fn whole_program_compiles_before_execution() {
    let mut vm = Vm::default();
    assert!(vm.line("定义 甲 为 1\n如果 真：", false).is_err());
    assert!(vm.line("甲", true).is_err());
}
