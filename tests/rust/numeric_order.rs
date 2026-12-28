use std::cmp::Ordering;
use std::collections::BTreeMap;

use aluminium_dsl_forge::{
  BinaryOp, CompileOptions, EvalLimits, MapRuntime, Value, compile_expression, default_registry,
  evaluate, parse_expression,
};

fn eval_pair(left: Value, operator: &str, right: Value) -> Value {
  let runtime = MapRuntime::new(
    BTreeMap::from([("left".to_string(), left), ("right".to_string(), right)]),
    default_registry(),
  );
  let ast = parse_expression(&format!("left {operator} right")).expect("expression");
  let program =
    compile_expression(&ast, &runtime.schema(), CompileOptions::default()).expect("compile");
  evaluate(&program, &runtime, EvalLimits::default()).expect("evaluate")
}

fn assert_order(left: Value, right: Value, order: Ordering) {
  for (operator, expected) in [
    ("<", order.is_lt()),
    ("<=", order.is_le()),
    (">", order.is_gt()),
    (">=", order.is_ge()),
  ] {
    assert_eq!(
      eval_pair(left.clone(), operator, right.clone()),
      Value::Bool(expected),
      "{left:?} {operator} {right:?}"
    );
  }
}

#[test]
fn integer_order_matches_native_order_at_precision_and_range_boundaries() {
  let values = [
    i64::MIN,
    i64::MIN + 1,
    -9_007_199_254_740_993,
    -9_007_199_254_740_992,
    -9_007_199_254_740_991,
    -1,
    0,
    1,
    9_007_199_254_740_991,
    9_007_199_254_740_992,
    9_007_199_254_740_993,
    i64::MAX - 1,
    i64::MAX,
  ];
  for left in values {
    for right in values {
      assert_order(Value::Int(left), Value::Int(right), left.cmp(&right));
    }
  }
}

#[test]
fn mixed_numeric_order_uses_stored_values_without_rounding_integers() {
  use Ordering::{Equal, Greater, Less};
  for (integer, float, order) in [
    (i64::MIN, -9_223_372_036_854_775_808.0, Equal),
    (i64::MIN + 1, -9_223_372_036_854_775_808.0, Greater),
    (i64::MAX, 9_223_372_036_854_775_808.0, Less),
    (i64::MAX, 9_223_372_036_854_774_784.0, Greater),
    (i64::MIN, -9_223_372_036_854_777_856.0, Greater),
    (i64::MIN, -9_223_372_036_854_774_784.0, Less),
    (9_007_199_254_740_993, 9_007_199_254_740_992.0, Greater),
    (-9_007_199_254_740_993, -9_007_199_254_740_992.0, Less),
    (1, 1.5, Less),
    (-1, -1.5, Greater),
    (0, -0.5, Greater),
    (0, 0.5, Less),
    (0, 0.0, Equal),
    (0, -0.0, Equal),
    (0, f64::from_bits(1), Less),
    (0, -f64::from_bits(1), Greater),
    (i64::MAX, f64::MAX, Less),
    (i64::MIN, -f64::MAX, Greater),
    (42, 42.0, Equal),
  ] {
    assert_order(Value::Int(integer), Value::Float(float), order);
    assert_order(Value::Float(float), Value::Int(integer), order.reverse());
  }
}

#[test]
fn json_integer_threshold_remains_exact() {
  let runtime =
    MapRuntime::from_json_bindings(serde_json::json!({"amount": 9_007_199_254_740_993_i64}))
      .expect("bindings");
  let ast = parse_expression("amount <= 9007199254740992").expect("expression");
  let program =
    compile_expression(&ast, &runtime.schema(), CompileOptions::default()).expect("compile");
  assert_eq!(
    evaluate(&program, &runtime, EvalLimits::default()).expect("evaluate"),
    Value::Bool(false)
  );
}

#[test]
fn float_string_equality_and_custom_dispatch_contracts_are_preserved() {
  assert_order(Value::Float(-1.5), Value::Float(0.5), Ordering::Less);
  assert_order(Value::Float(-0.0), Value::Float(0.0), Ordering::Equal);
  assert_order(
    Value::String("a".to_string()),
    Value::String("z".to_string()),
    Ordering::Less,
  );
  assert_eq!(
    eval_pair(Value::Int(1), "==", Value::Float(1.0)),
    Value::Bool(false)
  );
  assert_eq!(
    eval_pair(Value::Int(1), "!=", Value::Float(1.0)),
    Value::Bool(true)
  );
  let mut registry = default_registry();
  registry.register_binary_operator(BinaryOp::Lt, |_, _| Ok(Value::Bool(false)));
  let runtime = MapRuntime::new(BTreeMap::new(), registry);
  let ast = parse_expression("1 < 2").expect("expression");
  let program =
    compile_expression(&ast, &runtime.schema(), CompileOptions::default()).expect("compile");
  assert_eq!(
    evaluate(&program, &runtime, EvalLimits::default()).expect("evaluate"),
    Value::Bool(false)
  );
}
