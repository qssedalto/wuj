# 甲 & 戊 · Wuj 工程架构

## 模块职责

| 文件 | 职责 |
| --- | --- |
| main.rs | CLI、TTY 检测、脚本分派 |
| repl.rs | REPL、多行输入与粘贴 |
| lib.rs | 公共 Rust API |
| punctuation.rs | Unicode 标点别名 |
| token.rs | 词法单元、保留字 |
| lexer.rs | 源代码词法分析 |
| ast.rs | 表达式与语句 AST |
| parser.rs | 语法分析 |
| compiler.rs | AST → 字节码及跳转 |
| value.rs | 动态值、运算语义 |
| environment.rs | 全局/局部名称绑定及查询 |
| diagnostic.rs | 编译诊断和运行时调用轨迹格式化 |
| interpreter.rs | 源代码执行入口、编译/运行错误分类、流式输出 |
| vm.rs | 字节码执行、调用帧及操作数栈 |
| stdlib.rs | 内置函数及参数验证 |
| containers.rs | 容器、索引、切片与遍历 |
| math.rs | 向量和矩阵运算 |
| modules.rs | 模块路径及内置命名空间 |
| native.rs | 文件、文本、类型、系统及统计扩展 |

Cargo.toml 定义工程配置，Cargo.lock 锁定当前零依赖工程。target/ 为本地构建产物，不纳入版本控制。examples/、tests/、docs/ 分别保存示例、自动化测试及规范。

Interpreter 管理持久化 VM，CLI 和 REPL 共用此入口；不另外实现树遍历解释器。原有 Vm 与 compile_program 等公共接口仍保留。函数运行时保持独立局部作用域、读取全局回退、赋值仅当前作用域的规则。

## 后续

源码位置精细化（列号及原始字符跨度）、完整异常对象、终端行编辑。当前运行错误仍以 String 承载，尚未形成语言级异常对象。

0.7.0：notation.rs（符号词法）、notation_runtime.rs（集合、数学临时帧及数值求值）、probability.rs（分布及事件）、science.rs（分位数及线性代数）、python_compat.rs（英文内置函数）。所有语法仍共用 AST、compiler 和 WujVM。
