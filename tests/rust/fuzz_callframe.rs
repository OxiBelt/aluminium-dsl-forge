use std::collections::BTreeMap;

use aluminium_dsl_forge::{
  Analyzer, EvalLimits, ExpressionFunctionMode, MapRuntime, RuntimeSchema, SecurityProfile, Value,
  default_registry, evaluate_verified, parse_expression,
};

/// Generate at most seven functions, with at most five nested calls and one
/// boolean parameter per function. No input text becomes a function body.
pub fn exercise_variable_isolation(selectors: &[u8]) {
  let global = ["role", "flag", "enabled"][usize::from(selectors[0] % 3)];
  let host_value = selectors[1] & 1 != 0;
  let caller_value = selectors[2] & 1 != 0;
  let negate = selectors[4] & 2 != 0;
  let expected_global = host_value ^ negate;
  let runtime = MapRuntime::new(
    BTreeMap::from([(global.to_string(), Value::Bool(host_value))]),
    default_registry(),
  );

  // Change caller values and rename colliding parameters without changing the
  // callee's global reference. Only the explicitly forwarded result may vary.
  for (caller, rename) in [
    (caller_value, false),
    (!caller_value, false),
    (caller_value, true),
  ] {
    let mut schema = runtime.schema();
    let call = add_scope_chain(&mut schema, global, caller, rename, selectors);
    schema.add_expression_function("identity", [global], parse_expression(global).unwrap());
    schema.add_expression_function(
      "forward",
      ["forwarded"],
      parse_expression("identity(forwarded)").unwrap(),
    );
    let source = format!("[{call}, forward({caller}), {call}, {global}]");
    let ast = parse_expression(&source).expect("bounded generated expression must parse");
    let expected = Value::Array(vec![
      Value::Bool(expected_global),
      Value::Bool(caller),
      Value::Bool(expected_global),
      Value::Bool(host_value),
    ]);

    // This differential check is restricted to total, pure boolean expressions
    // with ample budgets. General Inline/CallFrame evaluation is not equivalent.
    for mode in [
      ExpressionFunctionMode::Inline,
      ExpressionFunctionMode::CallFrame,
    ] {
      let verified = Analyzer::new(SecurityProfile::generic_safe())
        .with_expression_function_mode(mode)
        .analyze(&ast, &schema)
        .expect("bounded generated functions must analyze");
      let value = evaluate_verified(&verified, &runtime, EvalLimits::default())
        .expect("bounded generated functions must evaluate");
      assert_eq!(
        value, expected,
        "{mode:?}: caller parameters must not change globals; selectors={selectors:?}, rename={rename}"
      );
    }
  }
}

fn add_scope_chain(
  schema: &mut RuntimeSchema,
  global: &str,
  caller: bool,
  rename: bool,
  selectors: &[u8],
) -> String {
  let body = if selectors[4] & 2 == 0 {
    global.to_string()
  } else {
    format!("!{global}")
  };
  let leaf_has_parameter = selectors[4] & 1 != 0;
  let leaf_parameters = if leaf_has_parameter {
    vec!["ignored"]
  } else {
    vec![]
  };
  schema.add_expression_function(
    "read_global",
    leaf_parameters,
    parse_expression(&body).unwrap(),
  );
  let mut call = if leaf_has_parameter {
    "read_global(false)".to_string()
  } else {
    "read_global()".to_string()
  };

  let depth = usize::from(selectors[3] % 4) + 1;
  for level in 0..depth {
    let outermost = level + 1 == depth;
    let empty = !outermost && selectors[5] & (1 << level) != 0;
    let collision = outermost || selectors[6] & (1 << level) == 0;
    let parameter = match (collision, rename) {
      (true, false) => global,
      (true, true) => "renamed_value",
      (false, _) => "scope_value",
    };
    let parameters = if empty { vec![] } else { vec![parameter] };
    let name = format!("layer{level}");
    let body = parse_expression(&call).unwrap();
    if outermost {
      schema.add_local_expression_function(&name, parameters, body);
    } else {
      schema.add_expression_function(&name, parameters, body);
    }
    call = if empty {
      format!("{name}()")
    } else {
      format!("{name}({caller})")
    };
  }
  call
}
