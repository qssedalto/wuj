# Wuj CLI 与 REPL 设计

## CPython 参考

- [Modules/main.c](https://github.com/python/cpython/blob/main/Modules/main.c)：命令行入口、TTY 判定、REPL 与脚本分派。
- [Python/pythonrun.c](https://github.com/python/cpython/blob/main/Python/pythonrun.c)：基本交互循环、主次提示符、错误恢复。
- [Lib/_pyrepl/simple_interact.py](https://github.com/python/cpython/blob/main/Lib/_pyrepl/simple_interact.py)：现代交互输入、历史、异常处理。
- [命令行文档](https://docs.python.org/3.14/using/cmdline.html)：脚本、stdin、-c、-q、-i。
- [sys.displayhook](https://docs.python.org/3.14/library/sys.html#sys.displayhook)：交互式结果与显式打印的区分。

Wuj 采用上述行为设计，不复制 CPython 实现，不依赖 Python。Wuj 采用显式“结束”而非 Python 缩进块。

## 入口契约

- 无参数且 stdin 为 TTY：一行版本横幅（stderr），随后 >>>；未完成块用 ...。
- -q：隐藏交互横幅；-V / --version：仅输出版本；-h / --help：命令说明。
- 文件名、run 文件、-c 代码、- 或非 TTY stdin：批处理，先编译再执行，无提示符；失败返回非零退出状态。
- -i：显式进入交互模式，亦可在代码执行后检查同一 VM 状态；执行错误会先显示。
- check 文件：仅语法检查，成功时安静退出；dis 文件：字节码列表。
- EOF 正常退出；顶层 exit、quit、退出及其空括号形式也可结束会话。未完成块中不识别退出命令。

## 显示与诊断

- 表达式结果使用 Display 指令；空不自动显示，文本使用带引号的调试表示，最后一个非空结果保存在 _。
- 输出语句使用 Print 指令；所有值均可显式输出。
- CLI 通过 run_with_output 流式写出结果；运行时错误发生之前的输出仍保留。
- 交互语法或运行错误显示到 stderr，返回主提示符，保留全局状态。

## 尚未实现

目前为基础 REPL，不具备 PyREPL 的历史、自动缩进、补全、多行行编辑、完整 Ctrl-C 信号接管和运行中断。只有输入层返回 Interrupted 时才清除输入缓冲；操作系统默认 SIGINT 仍可能结束进程。未实现 Python 的 -m、sys.argv、启动文件、可配置 displayhook 或完整异常体系。暂不引入第三方依赖。

## 0.4.2 多行粘贴

TTY 输入和输出时启用 bracketed paste 模式（CSI ?2004h），识别 CSI 200~ / CSI 201~ 边界，收集整段代码再编译；正常退出关闭该模式。输入层仍是系统 canonical line discipline，通常需要 Enter 提交最后一行，不提供 Bash Readline 的完整光标编辑、历史和屏幕重绘。普通多行输入和括号续行也可使用。无 bracketed paste 支持的终端仍逐个完整语句执行。
