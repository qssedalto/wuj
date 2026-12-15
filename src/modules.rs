//! Native namespaces and canonical source-module paths.
use std::path::{Path, PathBuf};

#[derive(Clone)]
pub(crate) enum ModuleRef {
    Native(String),
    File(PathBuf),
}

const NATIVE: &[(&str, &[&str])] = &[
    ("数学", &["绝对值", "平方根", "正弦", "余弦", "自然对数", "指数", "圆周率", "正切", "向下取整", "向上取整", "四舍五入"]),
    ("统计", &["求和", "均值", "方差", "样本方差", "标准差", "样本标准差", "中位数", "最小值", "最大值", "排序", "协方差", "相关系数", "线性回归"]),
    ("矩阵", &["点积", "转置", "矩阵乘法"]),
    ("文件", &["读取文本", "写入文本", "追加文本", "存在", "列出目录"]),
    ("系统", &["当前目录", "环境变量", "系统名称", "处理器架构"]),
    ("时间", &["时间戳"]),
    ("文本", &["文本", "长度", "包含", "分割", "连接", "替换", "去除空白"]),
    ("类型", &["类型", "整数", "浮点数", "布尔值", "文本"]),
];

pub(crate) fn is_native(name: &str) -> bool {
    NATIVE.iter().any(|(module, _)| *module == name)
}
pub(crate) fn exports(name: &str, member: &str) -> bool {
    NATIVE.iter().any(|(module, names)| *module == name && names.contains(&member))
}
pub(crate) fn resolve(base: &Path, name: &str) -> Result<PathBuf, String> {
    let path = base.join(name);
    let path = if path.extension().is_none() { path.with_extension("wuj") } else { path };
    if path.extension().and_then(|s| s.to_str()) != Some("wuj") { return Err("源模块必须使用 .wuj 扩展名".into()); }
    let path = path.canonicalize().map_err(|e| format!("无法定位模块 {}：{e}", path.display()))?;
    if !path.is_file() { return Err(format!("模块不是文件：{}", path.display())); }
    Ok(path)
}
