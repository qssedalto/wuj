use std::{fs, path::PathBuf, sync::atomic::{AtomicUsize, Ordering}};
use wuj::{Vm, compile_program};

fn run(s: &str) -> Vec<String> { Vm::default().line(s, false).unwrap() }
static NEXT: AtomicUsize = AtomicUsize::new(0);
struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("wuj-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
    fn write(&self, name: &str, source: &str) { fs::write(self.0.join(name), source).unwrap(); }
}
impl Drop for Temp { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }

#[test]
fn default_and_variadic_arguments() {
    assert_eq!(run("定义 基数 为 2\n函数 加（甲、戊=基数、＊其余）：\n返回 甲 + 戊 + 求和（其余）\n结束\n基数 = 9\n输出 加（3）\n输出 加（3、4、5、6）"), ["5", "18"]);
    for s in ["函数 错（甲=1、戊）：\n结束", "函数 错（甲、＊甲）：\n结束", "函数 错（＊甲、戊）：\n结束", "函数 错（甲=1）：\n结束\n错（1、2）"] { assert!(Vm::default().line(s,false).is_err(), "{s}"); }
}

#[test]
fn source_modules_are_isolated_cached_and_relative() {
    let dir = Temp::new();
    fs::create_dir(dir.0.join("子")).unwrap();
    dir.write("子/辅助.wuj", "定义 基数 为 3\n函数 倍（数）：\n返回 数 × 基数\n结束");
    dir.write("子/主.wuj", "引入 「辅助」 为 助\n输出 「初始化」\n定义 基数 为 10\n函数 算（数=2）：\n返回 助.倍（数） + 基数\n结束");
    let mut vm = Vm::default();
    vm.set_base_dir(&dir.0);
    assert_eq!(vm.line("定义 基数 为 100\n引入 「子/主.wuj」 为 甲\n引入 「子/./主.wuj」 为 戊\n输出 甲.算（）\n输出 戊.基数\n输出 基数", false).unwrap(), ["初始化","16","10","100"]);
    assert_eq!(vm.line("输出 甲.算（5）", false).unwrap(), ["25"]);
    assert!(vm.line("输出 基数.算（）", false).is_err());
}

#[test]
fn failed_and_cyclic_imports_can_retry() {
    let dir = Temp::new();
    dir.write("a.wuj", "引入 「b」 为 b");
    dir.write("b.wuj", "引入 「a」 为 a");
    let mut vm = Vm::default();
    vm.set_base_dir(&dir.0);
    assert!(vm.line("引入 「a」 为 a", false).unwrap_err().contains("循环引入"));
    dir.write("b.wuj", "定义 数 为 2");
    assert!(vm.line("引入 「a」 为 a", false).is_ok());
    dir.write("bad.wuj", "输出 1 / 0");
    assert!(vm.line("引入 「bad」 为 坏", false).is_err());
    dir.write("bad.wuj", "定义 数 为 7");
    assert_eq!(vm.line("引入 「bad」 为 好\n输出 好.数", false).unwrap(), ["7"]);
}

#[test]
fn native_namespaces_are_checked() {
    assert_eq!(run("引入 数学 为 数\n引入 统计\n输出 数.平方根（9）\n输出 统计.均值（[1,2,3]）"), ["3.0","2.0"]);
    assert!(Vm::default().line("引入 数学\n数学.读取文本（「a」）", false).is_err());
    assert!(Vm::default().line("引入 未知", false).is_err());
}
#[test]
fn exceptions_unwind_calls_and_operands() {
    assert_eq!(run("函数 坏（）：\n返回 1 / 0\n结束\n尝试：\n输出 2 + 坏（）\n捕获 错误：\n输出 包含（错误、「除数不能为零」）\n输出 包含（错误、「坏」）\n结束\n输出 7"), ["真","真","7"]);
}
#[test]
fn exception_handler_scope_and_nested_rethrow() {
    assert_eq!(run("尝试：\n尝试：\n抛出 「甲」\n捕获 内部：\n抛出 「戊」\n结束\n捕获 外部：\n输出 包含（外部、「戊」）\n结束\n尝试：\n输出 1\n捕获 错误：\n输出 99\n结束"), ["真","1"]);
    assert!(compile_program("尝试：\n输出 1", true).unwrap_err().incomplete);
    assert!(Vm::default().line("抛出 「未捕获」",false).is_err());
}
#[test]
fn exception_handlers_and_loop_control_balance() {
    assert_eq!(run("对于 数 从 1 到 4：\n尝试：\n如果 数 == 1：\n继续\n结束\n如果 数 == 3：\n跳出\n结束\n输出 数\n捕获 错误：\n输出 99\n结束\n结束\n尝试：\n对于 数 在 [1,2]：\n抛出 「失败」\n结束\n捕获 错误：\n输出 8\n结束\n输出 9"), ["2","8","9"]);
    assert!(Vm::default().line("对于 数 从 1 到 2：\n尝试：\n跳出\n捕获 错误：\n输出 99\n结束\n结束\n输出 1 / 0",false).is_err());
}
#[test]
fn exception_return_and_budget() {
    assert_eq!(run("函数 算（）：\n尝试：\n返回 3\n捕获 错误：\n返回 4\n结束\n结束\n输出 算（）"), ["3"]);
    let mut vm = Vm::with_instruction_limit(100);
    assert!(vm.line("尝试：\n当 真：\n结束\n捕获 错误：\n输出 99\n结束",false).unwrap_err().contains("步数上限"));
}
#[test]
fn persistent_nested_index_assignment() {
    assert_eq!(run("定义 甲 为 [[1,2],{「数」:3}]\n定义 戊 为 甲\n甲[0][-1] = 7\n甲[1][「新增」] = 8\n输出 甲[0]\n输出 甲[1][「新增」]\n输出 戊[0]\n输出 包含（戊[1]、「新增」）"), ["[1, 7]","8","[1, 2]","假"]);
    let mut vm=Vm::default();
    vm.line("定义 甲 为 [[1]]",false).unwrap();
    assert!(vm.line("甲[0][3] = 9",false).is_err());
    assert_eq!(vm.line("甲",true).unwrap(),["[[1]]"]);
    assert!(vm.line("定义 戊 为 (1,2)\n戊[0] = 9",false).is_err());
}
#[test]
fn conversion_text_and_regression() {
    assert_eq!(run("输出 整数（「 42 」）\n输出 整数（-2.9）\n输出 浮点数（「1.5」）\n输出 布尔值（[]）\n输出 连接（分割（「甲、戊」、「、」）、「-」）\n定义 回归 为 线性回归（[1,2,3]、[3,5,7]）\n输出 回归[「斜率」]\n输出 回归[「截距」]\n输出 协方差（[1,2,3]、[3,5,7]）\n输出 绝对值（相关系数（[1,2,3]、[3,5,7]） - 1.0） < 1e-12"), ["42","-2","1.5","假","甲-戊","2.0","1.0","2.0","真"]);
    for s in ["整数（1e30）","浮点数（「NaN」）","相关系数（[1,1]、[1,2]）","线性回归（[1]、[2]）"] { assert!(Vm::default().line(s,false).is_err(),"{s}"); }
}
#[test]
fn files_roundtrip() {
    let dir=Temp::new();
    let path=dir.0.join("甲.txt");
    let path=path.to_str().unwrap();
    let s=format!("引入 文件\n文件.写入文本（{path:?}、「甲」）\n文件.追加文本（{path:?}、「戊」）\n输出 文件.读取文本（{path:?}）\n输出 文件.存在（{path:?}）");
    assert_eq!(run(&s),["甲戊","真"]);
}
