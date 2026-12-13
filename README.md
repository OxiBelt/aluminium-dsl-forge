# aluminium-dsl-forge

Requires Rust `1.100.1` or newer.

`aluminium-dsl-forge` is a single publishable Rust crate for parsing,
canonicalizing, semantically validating, compiling, and evaluating a small
bounded DSL expression language in memory.

The project exists for host applications that need a canonical runtime and
operator interface for DSL expressions without adopting a general-purpose
scripting language. It uses a handwritten parser and exposes a stable AST,
deterministic formatter, semantic security profiles, dynamic runtime registry,
and CLI tooling.

The project was previously named `online-dsl-forge`. Depend on
`aluminium-dsl-forge` instead, and replace `online_dsl_forge::` paths with
`aluminium_dsl_forge::`, the `online-dsl-forgectl` binary with
`aluminium-dsl-forgectl`, and the `ONLINE_DSL_FORGE_*` environment variables
of the repository scripts with `ALUMINIUM_DSL_FORGE_*`. The syntax, AST,
canonical formatting, and runtime behavior are unchanged by the rename.

## Capabilities

String literals preserve unknown backslash escapes while retaining existing
escape meanings. See [TOML and regex escaping](docs/Expression.md#regex-patterns-embedded-in-toml)
for examples and compatibility details.

- Single publishable `aluminium-dsl-forge` crate containing the parser, semantic
  analyzer, runtime, and CLI.
- Handwritten lexer, recursive-descent expression parser, AST, diagnostics,
  spans, and formatter with secure default resource limits and configurable
  fallible entry points.
- Runtime schemas, security profiles, capability metadata, body-need inference,
  regex admission, and verified IR.
- In-memory rulepack manifest rendering with bounded, single-pass typed
  placeholders and resolver-backed referenced file expansion for host-provided
  local, remote, or blob-backed bundles.
- Stable span-carrying AST with `serde` serialization.
- Deterministic canonical expression formatter.
- Compile-time validation against host-provided runtime schemas and security
  profiles.
- Non-WAF `GenericSafe` and `GenericTransform` profiles with opt-in stricter
  regex and body-access admission controls.
- Bounded in-memory evaluation with value-graph and cumulative byte metering,
  plus a dynamic variable, function, method, and operator registry that
  evaluates verified programs.
- `aluminium-dsl-forgectl` commands for `check`, `ast`, `fmt`, and `eval`.

The language intentionally excludes loops, assignment, imports, callbacks,
external I/O, mutation, async execution, and general-purpose scripting.

## Quick Start

From the repository root:

```sh
cargo test --all-features
```

Format an expression:

```sh
cargo run --manifest-path source/Cargo.toml --bin aluminium-dsl-forgectl -- \
  fmt "Request.Path.starts_with('/admin') && user_score >= 10"
```

Evaluate an expression against JSON bindings:

```sh
cargo run --manifest-path source/Cargo.toml --bin aluminium-dsl-forgectl -- \
  eval "score + 1 >= 10 && name.starts_with('pi')" \
  --bindings '{"score":9,"name":"piquark"}'
```

## Documentation

- [Technical specification](docs/Specification.md)
- [Expression reference](docs/Expression.md)
- [Fuzz testing](docs/Fuzzing.md)
- [Contributing guide](CONTRIBUTING.md)

## Project Layout

```text
source/                       Single publishable Rust library and CLI crate
source/src/parser/            Parser, AST, diagnostics, spans, and formatter modules
source/src/rulepack_render/   In-memory rulepack manifest rendering and file resolution APIs
source/src/sema/              Runtime schemas, analyzer, profile model, and verified IR
source/src/                   Runtime, values, re-exports, compile API, and CLI
fuzz/                         Bounded cargo-fuzz targets, seeds, dictionaries, and catalog
deprecated/online-dsl-forge/  Source of the re-export crate published once under the former name
tests/rust/                   Repository-level Rust integration tests
tests/scripts/                Local and CI check scripts
docs/                         Specification and expression reference
devops/                       Release contract, crates.io index checks, and their tests
.github/workflows/            GitHub Actions workflows, including crates.io releases
CHANGELOG.md                  Release notes, one section per released version
```

Root-level documentation uses root-relative paths. If a command must run from
`source/`, the command block says so explicitly.
