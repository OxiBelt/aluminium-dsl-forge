use std::collections::BTreeMap;

use aluminium_dsl_forge::{
  CompileOptions, EvalLimits, MapRuntime, Value, compile_expression, default_registry, evaluate,
  parse_expression,
};

pub fn exercise(data: &[u8]) {
  let mut bytes = [0u8; 16];
  let length = data.len().min(bytes.len());
  bytes[..length].copy_from_slice(&data[..length]);
  let mut first = [0u8; 8];
  let mut second = [0u8; 8];
  first.copy_from_slice(&bytes[..8]);
  second.copy_from_slice(&bytes[8..]);
  let left = i64::from_le_bytes(first);
  let selected = i64::from_le_bytes(second);
  // Adjacent values around arbitrary large integers exercise float precision
  // boundaries far more often than two unrelated uniformly distributed values.
  let right = match bytes[15] % 3 {
    0 => selected,
    1 => left.saturating_add(1),
    _ => left.saturating_sub(1),
  };
  let order = left.cmp(&right);
  let runtime = MapRuntime::new(
    BTreeMap::from([
      ("left".to_string(), Value::Int(left)),
      ("right".to_string(), Value::Int(right)),
    ]),
    default_registry(),
  );
  let ast = parse_expression("[left < right, left <= right, left > right, left >= right]")
    .expect("fixed expression");
  let program =
    compile_expression(&ast, &runtime.schema(), CompileOptions::default()).expect("compile");
  assert_eq!(
    evaluate(&program, &runtime, EvalLimits::default()).expect("evaluate"),
    Value::Array(vec![
      Value::Bool(order.is_lt()),
      Value::Bool(order.is_le()),
      Value::Bool(order.is_gt()),
      Value::Bool(order.is_ge())
    ])
  );
}

#[test]
fn generated_integer_order_checks_include_precision_boundaries() {
  for left in [
    i64::MIN,
    -9_007_199_254_740_993,
    0,
    9_007_199_254_740_993,
    i64::MAX,
  ] {
    for selector in 0..3 {
      let mut data = [0; 16];
      data[..8].copy_from_slice(&left.to_le_bytes());
      data[15] = selector;
      exercise(&data);
    }
  }
}
