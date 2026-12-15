# 天枢 · Tianshu

天枢是一门以中文为原生语法的实验性编程语言，使用 Rust 实现，零第三方依赖，不转译为 Python。

## 当前版本

0.2.0 开发版，已提交 AST、内存字节码编译器、栈式虚拟机和 REPL 源码；尚待编译及运行验证。

## 构建与运行

```sh
cargo test
cargo build --release
./target/release/tianshu --version
./target/release/tianshu
./target/release/tianshu run examples/你好世界.tsu
./target/release/tianshu dis examples/你好世界.tsu
```

## 示例

```text
定义 甲 为 100
输出 甲 + 200
输出 （2 + 3）× 4
```

交互式解释器会保留变量，输入 `退出` 结束。

## 架构

源代码 → Lexer → Parser → AST → Bytecode → VM

详见 [语言规范](docs/spec.md)。

## 后续路线

- 完善错误定位及模块化内核。
- 增加浮点数、布尔值、条件和循环。
- 实现函数、局部变量与调用栈。
- 扩展容器、模块系统及数学统计标准库。
- 实现持久化字节码和跨平台发行。

暂未指定开源许可证；公开仓库不等同于授予开源许可。
