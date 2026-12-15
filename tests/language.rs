use wuj::{compile_program, Vm};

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

#[test]
fn recursive_factorial() {
    assert_eq!(run("函数 阶乘（数）：\n如果 数 ≤ 1：\n返回 1\n结束\n返回 数 × 阶乘（数 - 1）\n结束\n输出 阶乘（10）"), ["3628800"]);
}
#[test]
fn function_local_bindings_and_global_reads() {
    assert_eq!(run("定义 甲 为 10\n函数 求和（乙，丙）：\n定义 局部 为 甲 + 乙\n局部 = 局部 + 丙\n返回 局部\n结束\n输出 求和（2，3）\n输出 甲"), ["15", "10"]);
    let mut vm = Vm::default();
    assert!(vm.line("定义 甲 为 1\n函数 修改（）：\n甲 = 2\n结束\n修改（）", false).is_err());
    assert_eq!(vm.line("甲", true).unwrap(), ["1"]);
}
#[test]
fn function_repl_and_null_returns() {
    let mut vm = Vm::default();
    vm.line("函数 空函数（）：\n结束", true).unwrap();
    assert!(vm.line("空函数（）", true).unwrap().is_empty());
    assert_eq!(vm.line("空函数（） == 空", true).unwrap(), ["真"]);
}
#[test]
fn function_return_inside_range_and_nested_calls() {
    assert_eq!(run("函数 首个（）：\n对于 数 从 1 到 3：\n返回 数\n结束\n结束\n函数 加（甲，乙）：\n返回 甲 + 乙\n结束\n输出 加（首个（），加（2，3））"), ["6"]);
}
#[test]
fn function_validation_and_stack_limit() {
    for s in ["返回 1", "函数 重复（甲，甲）：\n结束", "函数 错误（甲，）：\n结束", "如果 真：\n函数 内部（）：\n结束\n结束", "函数 自己（）：\n返回 自己（）\n结束\n输出 自己（）", "函数 一参（甲）：\n返回 甲\n结束\n输出 一参（）", "输出 不存在（）"] {
        assert!(Vm::default().line(s, false).is_err(), "{s}");
    }
}
#[test]
fn mutual_recursion_and_short_circuit() {
    assert_eq!(run("函数 偶数（数）：\n如果 数 == 0：\n返回 真\n结束\n返回 奇数（数 - 1）\n结束\n函数 奇数（数）：\n如果 数 == 0：\n返回 假\n结束\n返回 偶数（数 - 1）\n结束\n输出 偶数（10）\n输出 假 且 不存在（）"), ["真", "假"]);
}
