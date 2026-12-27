use aluminium_dsl_forge::{ParseLimits, parse_expression, parse_expression_with_limits};

const DEPTHS: [usize; 12] = [0, 1, 40, 41, 42, 62, 63, 254, 255, 256, 257, 300];

/// The first three bytes choose depth, wrapper family, and mixed-family offset.
/// Existing fuzz payloads remain unchanged. Generated text stays below 2 KiB.
pub fn exercise(data: &[u8]) {
  let byte = |index| data.get(index).copied().unwrap_or(0);
  let depth = DEPTHS[usize::from(byte(0)) % DEPTHS.len()];
  let family = usize::from(byte(1) % 7);
  let mut source = String::new();
  let mut closes = Vec::new();
  let mut ast_depth = 2;
  for level in 0..depth {
    let kind = if family == 6 {
      (level + usize::from(byte(2))) % 6
    } else {
      family
    };
    let (open, close, cost) = match kind {
      0 => ("(", ")", 0),
      1 => ("[", "]", 3),
      2 => ("f(", ")", 3),
      3 => ("a.f(", ")", 3),
      4 => ("!", "", 2),
      _ => ("-", "", 2),
    };
    source.push_str(open);
    closes.push(close);
    ast_depth += cost;
  }
  source.push_str("true");
  for close in closes.into_iter().rev() {
    source.push_str(close);
  }
  assert!(source.len() < 2048);
  let first = parse_expression(&source);
  let second = parse_expression_with_limits(&source, ParseLimits::default());
  assert_eq!(
    first, second,
    "default and explicit parser limits must agree"
  );
  if depth > 256 || ast_depth > 127 {
    let error = first.expect_err("generated expression exceeds a known depth budget");
    let expected = if depth > 256 {
      "parse recursion depth limit exceeded"
    } else {
      "AST depth limit exceeded"
    };
    assert_eq!(error.diagnostics[0].message, expected);
    for diagnostic in error.diagnostics {
      assert!(diagnostic.span.start <= diagnostic.span.end);
      assert!(diagnostic.span.end <= source.len());
    }
  } else {
    let ast = first.expect("generated expression is within both depth budgets");
    let encoded = serde_json::to_vec(&ast).unwrap();
    let decoded = serde_json::from_slice(&encoded).unwrap();
    assert_eq!(ast, decoded);
  }
  let error = parse_expression_with_limits(
    &source,
    ParseLimits {
      max_source_bytes: source.len() - 1,
      ..ParseLimits::default()
    },
  )
  .expect_err("source admission must still precede parsing");
  assert_eq!(error.diagnostics[0].message, "source byte limit exceeded");
}
