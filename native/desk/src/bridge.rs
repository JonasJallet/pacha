use serde_json::Value;

pub trait Host {
    fn call(&mut self, operation: &str, args: &[Value]) -> Result<Value, String>;
}
