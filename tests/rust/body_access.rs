use aluminium_dsl_forge::{
  Analyzer, BodyAccess, BodyNeedSummary, BodyTarget, ExpressionFunctionMode, Phase, RuntimeSchema,
  SecurityProfile, parse_expression,
};

fn schema() -> RuntimeSchema {
  let mut schema = RuntimeSchema::waf();
  schema
    .add_variable("Context")
    .add_function("inspect", 1)
    .add_method("inspect", 0)
    .add_body_path(
      ["Context", "Body", "Text"],
      BodyTarget::Request,
      BodyAccess::PrefixBytes,
    );
  for (name, body) in [
    ("identity", "value"),
    ("forward", "identity(value)"),
    ("path", "forward(value).Http.Path"),
    ("whole", "[forward(value)]"),
  ] {
    schema.add_expression_function(name, ["value"], parse_expression(body).expect("function"));
  }
  schema
}

#[test]
fn ancestors_require_body_access_at_every_consumption_boundary() {
  let schema = schema();
  for value in [
    "Request",
    "Request.Http",
    "Response",
    "Response.Http",
    "Stream",
    "Context",
    "Context.Body",
  ] {
    for expression in [
      value.to_string(),
      format!("[{value}]"),
      format!("{value} == {value}"),
      format!("inspect({value})"),
      format!("{value}.inspect()"),
      format!("!{value}"),
      format!("forward({value})"),
      format!("whole({value})"),
    ] {
      for mode in [
        ExpressionFunctionMode::Inline,
        ExpressionFunctionMode::CallFrame,
      ] {
        let error = Analyzer::new(SecurityProfile::generic_safe().deny_body_access())
          .with_expression_function_mode(mode)
          .analyze(&parse_expression(&expression).expect("expression"), &schema)
          .expect_err(&expression);
        assert!(
          error.to_string().contains("body access limit exceeded"),
          "{expression}: {error}"
        );
      }
    }
  }
}

#[test]
fn allowed_ancestors_report_all_descendant_needs() {
  let mut schema = schema();
  schema
    .add_body_path(
      ["Context", "Body", "Size"],
      BodyTarget::Request,
      BodyAccess::SizeOnly,
    )
    .add_body_path(
      ["Context", "Reply"],
      BodyTarget::Response,
      BodyAccess::PrefixBytes,
    )
    .add_body_path(
      ["Context", "Frames"],
      BodyTarget::Stream,
      BodyAccess::SizeOnly,
    );
  let expected = BodyNeedSummary {
    request: BodyAccess::PrefixBytes,
    response: BodyAccess::PrefixBytes,
    stream: BodyAccess::SizeOnly,
  };
  for mode in [
    ExpressionFunctionMode::Inline,
    ExpressionFunctionMode::CallFrame,
  ] {
    for source in [
      "Context",
      "forward(Context)",
      "[Context]",
      "inspect(Context)",
      "Context == Context",
    ] {
      let program = Analyzer::new(SecurityProfile::generic_safe())
        .with_expression_function_mode(mode)
        .analyze(&parse_expression(source).expect("expression"), &schema)
        .expect(source);
      assert_eq!(program.body_need(), expected, "{source}");
    }
  }
  // The public exact-path query keeps its existing contract.
  assert_eq!(schema.body_access_for_path(&["Context".to_string()]), None);
}

#[test]
fn built_in_origins_cover_ancestors_without_registered_body_paths() {
  let mut schema = RuntimeSchema::new();
  schema
    .add_variable("Request")
    .add_variable("Response")
    .add_variable("Stream");
  for (source, target) in [
    ("Request", BodyTarget::Request),
    ("Request.Http", BodyTarget::Request),
    ("Response", BodyTarget::Response),
    ("Response.Http", BodyTarget::Response),
    ("Stream", BodyTarget::Stream),
  ] {
    let profile = if source == "Stream" {
      SecurityProfile::waf_stream()
    } else {
      SecurityProfile::generic_safe()
    };
    let program = Analyzer::new(profile)
      .analyze(&parse_expression(source).expect("expression"), &schema)
      .expect(source);
    let mut expected = BodyNeedSummary::none();
    expected.merge_target(target, BodyAccess::PrefixBytes);
    assert_eq!(program.body_need(), expected, "{source}");
  }
}

#[test]
fn selecting_safe_fields_through_expression_functions_stays_allowed() {
  let schema = schema();
  for mode in [
    ExpressionFunctionMode::Inline,
    ExpressionFunctionMode::CallFrame,
  ] {
    for profile in [
      SecurityProfile::generic_safe().deny_body_access(),
      SecurityProfile::waf_stream(),
      SecurityProfile::mitigation_field(Phase::Request),
    ] {
      for source in [
        "Request.Http.Path",
        "identity(Request).Http.Path",
        "forward(Request).Http.Path",
        "path(Request)",
        "forward(Context).Label",
      ] {
        let program = Analyzer::new(profile.clone())
          .with_expression_function_mode(mode)
          .analyze(&parse_expression(source).expect("expression"), &schema)
          .expect(source);
        assert_eq!(program.body_need(), BodyNeedSummary::none(), "{source}");
      }
    }
    let profile = SecurityProfile::generic_safe()
      .with_body_access_limit(Some(BodyNeedSummary::all(BodyAccess::SizeOnly)));
    for source in [
      "Request.Body.Size",
      "forward(Request).Body.Size",
      "forward(Request.Body).Size",
    ] {
      let program = Analyzer::new(profile.clone())
        .with_expression_function_mode(mode)
        .analyze(&parse_expression(source).expect("expression"), &schema)
        .expect(source);
      assert_eq!(
        program.body_need().request,
        BodyAccess::SizeOnly,
        "{source}"
      );
    }
  }
}

#[test]
fn ancestor_consumption_obeys_phase_and_mitigation_restrictions() {
  let schema = schema();
  for mode in [
    ExpressionFunctionMode::Inline,
    ExpressionFunctionMode::CallFrame,
  ] {
    for profile in [
      SecurityProfile::waf_stream(),
      SecurityProfile::mitigation_field(Phase::Request),
    ] {
      for source in [
        "Request",
        "Request.Http",
        "[Request]",
        "inspect(Request)",
        "Request == Request",
        "forward(Request)",
        "whole(Request)",
        "Context",
        "forward(Context).Body",
      ] {
        assert!(
          Analyzer::new(profile.clone())
            .with_expression_function_mode(mode)
            .analyze(&parse_expression(source).expect("expression"), &schema)
            .is_err(),
          "{mode:?}: {source}"
        );
      }
    }
  }
  for (target, profile) in [
    (BodyTarget::Response, SecurityProfile::waf_request()),
    (BodyTarget::Response, SecurityProfile::waf_stream()),
    (BodyTarget::Stream, SecurityProfile::waf_response()),
  ] {
    let mut custom = RuntimeSchema::new();
    custom.add_variable("Context").add_body_path(
      ["Context", "Data"],
      target,
      BodyAccess::PrefixBytes,
    );
    assert!(
      Analyzer::new(profile)
        .analyze(&parse_expression("Context").expect("expression"), &custom)
        .is_err()
    );
  }
}

#[test]
fn size_only_custom_subtrees_merge_by_target_without_payload_access() {
  let mut schema = RuntimeSchema::new();
  schema
    .add_variable("Stats")
    .add_body_path(
      ["Stats", "RequestSize"],
      BodyTarget::Request,
      BodyAccess::SizeOnly,
    )
    .add_body_path(
      ["Stats", "ResponseSize"],
      BodyTarget::Response,
      BodyAccess::SizeOnly,
    );
  let expected = BodyNeedSummary {
    request: BodyAccess::SizeOnly,
    response: BodyAccess::SizeOnly,
    stream: BodyAccess::None,
  };
  let program = Analyzer::new(SecurityProfile::mitigation_field(Phase::Response))
    .analyze(&parse_expression("Stats").expect("expression"), &schema)
    .expect("size-only subtree");
  assert_eq!(program.body_need(), expected);
}

#[test]
fn size_only_limit_rejects_payload_bearing_ancestors() {
  for source in [
    "Request",
    "Response.Http",
    "Context.Body",
    "forward(Request)",
  ] {
    let profile = SecurityProfile::generic_safe()
      .with_body_access_limit(Some(BodyNeedSummary::all(BodyAccess::SizeOnly)));
    assert!(
      Analyzer::new(profile)
        .analyze(&parse_expression(source).expect("expression"), &schema())
        .is_err(),
      "{source}"
    );
  }
}

#[test]
fn allowed_whole_values_and_safe_fields_evaluate_in_both_function_modes() {
  use aluminium_dsl_forge::{EvalLimits, MapRuntime, Value, evaluate_verified};
  let request = serde_json::json!({"Http": {"Path": "/example"}, "Body": {"Text": "test-payload"}});
  let runtime = MapRuntime::from_json_bindings(serde_json::json!({"Request": request.clone()}))
    .expect("bindings");
  for mode in [
    ExpressionFunctionMode::Inline,
    ExpressionFunctionMode::CallFrame,
  ] {
    let whole = Analyzer::new(SecurityProfile::generic_safe())
      .with_expression_function_mode(mode)
      .analyze(
        &parse_expression("forward(Request)").expect("expression"),
        &schema(),
      )
      .expect("allowed whole value");
    assert_eq!(whole.body_need().request, BodyAccess::PrefixBytes);
    assert_eq!(
      evaluate_verified(&whole, &runtime, EvalLimits::default())
        .expect("evaluation")
        .try_into_json()
        .expect("JSON"),
      request
    );
    let safe = Analyzer::new(SecurityProfile::generic_safe().deny_body_access())
      .with_expression_function_mode(mode)
      .analyze(
        &parse_expression("path(Request)").expect("expression"),
        &schema(),
      )
      .expect("safe field");
    assert_eq!(
      evaluate_verified(&safe, &runtime, EvalLimits::default()).expect("evaluation"),
      Value::String("/example".to_string())
    );
  }
}
