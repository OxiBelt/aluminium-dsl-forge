use aluminium_dsl_forge::{
  Analyzer, BodyAccess, BodyNeedSummary, BodyTarget, ExpressionFunctionMode, RuntimeSchema,
  SecurityProfile, parse_expression,
};

// Fixed-size programs keep the policy oracle independent of arbitrary source
// parsing and of the analyzer's descendant-inference implementation.
pub fn exercise(selectors: &[u8]) {
  let byte = |index: usize| selectors.get(index).copied().unwrap_or(0);
  let mode = if byte(0) & 1 == 0 {
    ExpressionFunctionMode::Inline
  } else {
    ExpressionFunctionMode::CallFrame
  };
  let (root, target) = match byte(1) % 5 {
    0 => ("Request", BodyTarget::Request),
    1 => ("Request.Http", BodyTarget::Request),
    2 => ("Response", BodyTarget::Response),
    3 => ("Stream", BodyTarget::Stream),
    _ => ("Context", BodyTarget::Request),
  };
  let mut schema = RuntimeSchema::waf();
  schema
    .add_variable("Context")
    .add_body_path(
      ["Context", "Body", "Text"],
      BodyTarget::Request,
      BodyAccess::PrefixBytes,
    )
    .add_function("inspect", 1)
    .add_method("inspect", 0)
    .add_expression_function(
      "identity",
      ["value"],
      parse_expression("value").expect("function"),
    )
    .add_expression_function(
      "forward",
      ["value"],
      parse_expression("identity(value)").expect("function"),
    );
  let value = if byte(2) & 1 == 0 {
    root.to_string()
  } else {
    format!("forward({root})")
  };
  let expression = match byte(3) % 6 {
    0 => value.clone(),
    1 => format!("[{value}]"),
    2 => format!("{value} == {value}"),
    3 => format!("inspect({value})"),
    4 => format!("{value}.inspect()"),
    _ => format!("!{value}"),
  };
  let ast = parse_expression(&expression).expect("bounded generated expression");
  assert!(
    Analyzer::new(SecurityProfile::generic_safe().deny_body_access())
      .with_expression_function_mode(mode)
      .analyze(&ast, &schema)
      .is_err(),
    "{expression}"
  );
  let profile = if root == "Stream" {
    SecurityProfile::waf_stream()
  } else {
    SecurityProfile::generic_safe()
  };
  let program = Analyzer::new(profile.clone())
    .with_expression_function_mode(mode)
    .analyze(&ast, &schema)
    .expect("body-permitted profile");
  let mut expected = BodyNeedSummary::none();
  expected.merge_target(target, BodyAccess::PrefixBytes);
  assert_eq!(program.body_need(), expected, "{expression}");
  let safe = parse_expression(&format!("{value}.Label")).expect("safe selection");
  let safe_program = Analyzer::new(profile.deny_body_access())
    .with_expression_function_mode(mode)
    .analyze(&safe, &schema)
    .expect("safe member");
  assert_eq!(safe_program.body_need(), BodyNeedSummary::none());
}

#[test]
fn generated_body_policy_cases_cover_modes_roots_and_consumers() {
  for mode in 0..2 {
    for root in 0..5 {
      for forwarded in 0..2 {
        for consumer in 0..6 {
          exercise(&[mode, root, forwarded, consumer]);
        }
      }
    }
  }
}
