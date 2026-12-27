use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use aluminium_dsl_forge::{ParseLimits, parse_expression, parse_expression_with_limits};

#[test]
fn parser_survives_explicit_worker_stack() {
  run_worker(2 * 1024 * 1024);
}

fn run_worker(stack: usize) {
  let mut child = Command::new(std::env::current_exe().unwrap())
    .args(["--exact", "parser_stack_worker", "--ignored"])
    .env_remove("RUST_MIN_STACK")
    .env("ALUMINIUM_PARSER_TEST_STACK", stack.to_string())
    .stdout(Stdio::null())
    .stderr(Stdio::null())
    .spawn()
    .expect("worker process should start");
  let deadline = Instant::now() + Duration::from_secs(20);
  loop {
    if let Some(status) = child.try_wait().unwrap() {
      assert!(
        status.success(),
        "parser worker failed on {stack} bytes: {status}"
      );
      break;
    }
    if Instant::now() >= deadline {
      let _ = child.kill();
      let _ = child.wait();
      panic!("parser worker timed out on {stack} bytes");
    }
    std::thread::sleep(Duration::from_millis(10));
  }
}

#[test]
#[ignore = "subprocess entry point; run through parser_survives_explicit_worker_stack"]
fn parser_stack_worker() {
  let stack: usize = std::env::var("ALUMINIUM_PARSER_TEST_STACK")
    .unwrap()
    .parse()
    .unwrap();
  assert!([1024 * 1024, 2 * 1024 * 1024, 16 * 1024 * 1024].contains(&stack));
  std::thread::Builder::new()
    .stack_size(stack)
    .spawn(core_cases)
    .unwrap()
    .join()
    .unwrap();
}

fn check(source: &str, error: Option<&str>) {
  for result in [
    parse_expression(source),
    parse_expression_with_limits(source, ParseLimits::default()),
  ] {
    match error {
      Some(message) => {
        let report = result.expect_err("input must be rejected");
        assert_eq!(report.diagnostics[0].message, message);
        for diagnostic in report.diagnostics {
          assert!(diagnostic.span.start <= diagnostic.span.end);
          assert!(diagnostic.span.end <= source.len());
          assert!(source.is_char_boundary(diagnostic.span.start));
          assert!(source.is_char_boundary(diagnostic.span.end));
        }
      }
      None => {
        let ast = result.expect("input must parse");
        let encoded = serde_json::to_vec(&ast).unwrap();
        let decoded = serde_json::from_slice(&encoded).unwrap();
        assert_eq!(ast, decoded);
        // Both ASTs and every error are dropped on the explicitly sized worker.
      }
    }
  }
}

fn core_cases() {
  for depth in [10, 255, 256, 257, 300] {
    let input = format!("{}true{}", "(".repeat(depth), ")".repeat(depth));
    check(
      &input,
      (depth > 256).then_some("parse recursion depth limit exceeded"),
    );
  }
  for (open, close, accepted) in [
    ("!", "", 62),
    ("[", "]", 41),
    ("f(", ")", 41),
    ("a.f(", ")", 41),
  ] {
    for depth in [accepted, accepted + 1, 256, 300] {
      let input = format!("{}true{}", open.repeat(depth), close.repeat(depth));
      let expected = if depth > 256 {
        Some("parse recursion depth limit exceeded")
      } else if depth > accepted {
        Some("AST depth limit exceeded")
      } else {
        None
      };
      check(&input, expected);
    }
  }
  check(
    &format!("{}true{}", "(".repeat(256), ")".repeat(255)),
    Some("expected closing parenthesis"),
  );
  check(
    &format!("{}true]", "(".repeat(256)),
    Some("expected closing parenthesis"),
  );
  check(&"(".repeat(256), Some("expected expression"));
  check(
    &format!("{}true,]", "[".repeat(256)),
    Some("expected expression"),
  );
}
