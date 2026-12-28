use std::cmp::Ordering;

use crate::parser::{BinaryOp, SourceSpan, UnaryOp};
use crate::value::Value;

use super::EvalError;

pub(super) fn expect_bool(value: Value, span: SourceSpan) -> Result<bool, EvalError> {
  match value {
    Value::Bool(value) => Ok(value),
    other => Err(EvalError::new(
      format!("expected bool, got {}", other.type_name()),
      span,
    )),
  }
}

pub(super) fn add_values(
  left: Value,
  right: Value,
  span: SourceSpan,
  max_string_bytes: usize,
) -> Result<Value, EvalError> {
  match (left, right) {
    (Value::Int(left), Value::Int(right)) => left
      .checked_add(right)
      .map(Value::Int)
      .ok_or_else(|| EvalError::new("integer addition overflowed", span)),
    (left, right) if left.is_number() && right.is_number() => finite_float(
      number_as_f64(&left) + number_as_f64(&right),
      "floating-point addition produced a non-finite result",
      span,
    ),
    (Value::String(mut left), Value::String(right)) => {
      let output_bytes = left
        .len()
        .checked_add(right.len())
        .ok_or_else(|| EvalError::new("string byte counter overflowed", span))?;
      if output_bytes > max_string_bytes {
        return Err(EvalError::new("string byte limit exceeded", span));
      }
      left
        .try_reserve(right.len())
        .map_err(|_| EvalError::new("runtime string allocation failed", span))?;
      left.push_str(&right);
      Ok(Value::String(left))
    }
    (left, right) => Err(type_error("+", &left, &right, span)),
  }
}

pub(super) fn numeric_arithmetic(
  left: Value,
  op: BinaryOp,
  right: Value,
  span: SourceSpan,
) -> Result<Value, EvalError> {
  match (left, right) {
    (Value::Int(left), Value::Int(right)) => int_arithmetic(left, op, right, span),
    (left, right) if left.is_number() && right.is_number() => {
      let left = number_as_f64(&left);
      let right = number_as_f64(&right);
      if matches!(op, BinaryOp::Div | BinaryOp::Rem) && right == 0.0 {
        return Err(EvalError::new("division by zero", span));
      }
      let result = match op {
        BinaryOp::Sub => left - right,
        BinaryOp::Mul => left * right,
        BinaryOp::Div => left / right,
        BinaryOp::Rem => left % right,
        _ => return Err(EvalError::new("internal arithmetic dispatch error", span)),
      };
      finite_float(
        result,
        "floating-point arithmetic produced a non-finite result",
        span,
      )
    }
    (left, right) => Err(type_error(op.as_str(), &left, &right, span)),
  }
}

pub(super) fn compare_values(
  left: Value,
  op: BinaryOp,
  right: Value,
  span: SourceSpan,
) -> Result<Value, EvalError> {
  let order = match (&left, &right) {
    (Value::Int(left), Value::Int(right)) => Some(left.cmp(right)),
    (Value::Int(left), Value::Float(right)) => compare_int_float(*left, *right),
    (Value::Float(left), Value::Int(right)) => {
      compare_int_float(*right, *left).map(Ordering::reverse)
    }
    (Value::Float(left), Value::Float(right)) => left.partial_cmp(right),
    (Value::String(left), Value::String(right)) => Some(left.cmp(right)),
    _ => return Err(type_error(op.as_str(), &left, &right, span)),
  }
  .ok_or_else(|| EvalError::new("numeric comparison requires finite values", span))?;
  Ok(Value::Bool(match op {
    BinaryOp::Lt => order.is_lt(),
    BinaryOp::Le => order.is_le(),
    BinaryOp::Gt => order.is_gt(),
    BinaryOp::Ge => order.is_ge(),
    _ => false,
  }))
}

pub(super) fn type_error(op: &str, left: &Value, right: &Value, span: SourceSpan) -> EvalError {
  EvalError::new(
    format!(
      "operator {op} does not accept {} and {}",
      left.type_name(),
      right.type_name()
    ),
    span,
  )
}

pub(super) fn unary_op_from_name(name: &str) -> Option<UnaryOp> {
  match name {
    "!" => Some(UnaryOp::Not),
    "-" => Some(UnaryOp::Neg),
    _ => None,
  }
}

pub(super) fn binary_op_from_name(name: &str) -> Option<BinaryOp> {
  match name {
    "||" => Some(BinaryOp::Or),
    "&&" => Some(BinaryOp::And),
    "==" => Some(BinaryOp::Eq),
    "!=" => Some(BinaryOp::Ne),
    "<" => Some(BinaryOp::Lt),
    "<=" => Some(BinaryOp::Le),
    ">" => Some(BinaryOp::Gt),
    ">=" => Some(BinaryOp::Ge),
    "+" => Some(BinaryOp::Add),
    "-" => Some(BinaryOp::Sub),
    "*" => Some(BinaryOp::Mul),
    "/" => Some(BinaryOp::Div),
    "%" => Some(BinaryOp::Rem),
    _ => None,
  }
}

fn int_arithmetic(
  left: i64,
  op: BinaryOp,
  right: i64,
  span: SourceSpan,
) -> Result<Value, EvalError> {
  if matches!(op, BinaryOp::Div | BinaryOp::Rem) && right == 0 {
    return Err(EvalError::new("division by zero", span));
  }
  let value = match op {
    BinaryOp::Sub => left.checked_sub(right),
    BinaryOp::Mul => left.checked_mul(right),
    BinaryOp::Div => left.checked_div(right),
    BinaryOp::Rem => left.checked_rem(right),
    _ => None,
  };
  value
    .map(Value::Int)
    .ok_or_else(|| EvalError::new("integer arithmetic overflowed", span))
}

fn compare_int_float(integer: i64, float: f64) -> Option<Ordering> {
  if !float.is_finite() {
    return None;
  }
  // 2^63 is exact in f64; i64::MAX rounds up to this exclusive bound.
  // Guard the range before converting, so a saturating cast cannot hide it.
  const I64_UPPER_EXCLUSIVE: f64 = 9_223_372_036_854_775_808.0;
  if float >= I64_UPPER_EXCLUSIVE {
    return Some(Ordering::Less);
  }
  if float < -I64_UPPER_EXCLUSIVE {
    return Some(Ordering::Greater);
  }
  let truncated = float.trunc();
  let order = integer.cmp(&(truncated as i64));
  if order != Ordering::Equal {
    return Some(order);
  }
  // The integer equals the exact integral part; only the fraction can differ.
  truncated.partial_cmp(&float)
}

fn number_as_f64(value: &Value) -> f64 {
  match value {
    Value::Int(value) => *value as f64,
    Value::Float(value) => *value,
    _ => 0.0,
  }
}

fn finite_float(value: f64, message: &str, span: SourceSpan) -> Result<Value, EvalError> {
  if value.is_finite() {
    Ok(Value::Float(value))
  } else {
    Err(EvalError::new(message, span))
  }
}
