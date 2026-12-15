//! Variable environments: local writes, local-first reads, global fallback.
use crate::value::Value;
use std::collections::HashMap;

#[derive(Debug, Default)]
pub(crate) struct Environment {
    values: HashMap<String, Value>,
}

impl Environment {
    pub(crate) fn from_parameters(params: &[String], args: Vec<Value>) -> Self {
        Self { values: params.iter().cloned().zip(args).collect() }
    }

    pub(crate) fn get(&self, name: &str) -> Option<&Value> {
        self.values.get(name)
    }

    pub(crate) fn resolve<'a>(
        local: Option<&'a Self>,
        global: &'a Self,
        name: &str,
    ) -> Result<&'a Value, String> {
        local.and_then(|scope| scope.get(name)).or_else(|| global.get(name))
            .ok_or_else(|| format!("未定义变量：{name}"))
    }

    pub(crate) fn define(&mut self, name: String, value: Value) {
        self.values.insert(name, value);
    }

    pub(crate) fn assign(&mut self, name: &str, value: Value) -> Result<(), String> {
        let slot = self.values.get_mut(name)
            .ok_or_else(|| format!("未定义当前作用域变量：{name}"))?;
        *slot = value;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_lookup_and_write_isolation() {
        let mut global = Environment::default();
        global.define("甲".into(), Value::Int(1));
        let mut local = Environment::default();
        assert_eq!(Environment::resolve(Some(&local), &global, "甲"), Ok(&Value::Int(1)));
        assert!(local.assign("甲", Value::Int(2)).is_err());
        local.define("甲".into(), Value::Int(3));
        local.assign("甲", Value::Int(4)).unwrap();
        assert_eq!(Environment::resolve(Some(&local), &global, "甲"), Ok(&Value::Int(4)));
        assert_eq!(global.get("甲"), Some(&Value::Int(1)));
    }
}
