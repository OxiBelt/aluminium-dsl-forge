use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use aluminium_dsl_forge::{ParseLimits, parse_expression, parse_expression_with_limits};

mod fuzz_parser_nesting;

#[test]
fn parser_survives_one_mib_worker_stack() {
  run_worker(1024 * 1024);
}

#[test]
fn parser_survives_sixteen_mib_worker_stack() {
  run_worker(16 * 1024 * 1024);
}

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
    .spawn(|| {
      core_cases();
      generated_cases();
    })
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

fn generated_cases() {
  check(
    include_str!("../fixtures/fuzz-regressions/dsl_expression/debug-worker-nesting.dsl"),
    None,
  );
  for depth in 0..12 {
    for family in 0..7 {
      for offset in [0, 3] {
        fuzz_parser_nesting::exercise(&[depth, family, offset]);
      }
    }
  }
  for source in [
    "['é([])', 'a\\q', '\\\\']",
    "-1--2",
    "f([true],a.m()).x",
    "true || false && !true",
  ] {
    check(source, None);
  }
  for (open, close) in [("[", "]"), ("f(", ")")] {
    let source = format!("{open}{}{close}", vec!["true"; 512].join(","));
    check(&source, None);
    for bound in [0, 511, 512, 513] {
      let parsed = parse_expression_with_limits(
        &source,
        ParseLimits {
          max_collection_items: bound,
          ..ParseLimits::default()
        },
      );
      assert_eq!(parsed.is_ok(), bound >= 512);
    }
    let malformed = format!("{open}{},)", vec!["true"; 512].join(","));
    check(&malformed, Some("expected expression"));
  }
  for depth in [1, 40, 255, 256] {
    check(
      &format!("{}'é'{}]", "(".repeat(depth), ")".repeat(depth - 1)),
      Some("expected closing parenthesis"),
    );
  }
}
