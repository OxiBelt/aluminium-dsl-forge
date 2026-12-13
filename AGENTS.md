# AGENTS.md

## Project Overview

`aluminium-dsl-forge` is a Rust-based online, in-memory DSL expression parser,
canonical AST library, compiler, and bounded runtime/operator interface.

The main Rust implementation lives under the single publishable crate in
`source/`. Repository-level tests live under `tests/`. Technical
specifications and expression documentation live under `docs/`.

The project should stay close to the structure and contributor conventions used
by `/references/OxiBelt`, while adapting those conventions to untrusted DSL
input instead of reverse-proxy traffic.

## Repository Structure

- `source/`
  - Single publishable Rust crate for parsing, compile validation, runtime
    values, evaluator, public re-exports, and CLI.
- `source/src/`
  - Library source code for parser, semantic analysis, compiler, and runtime
    behavior.
- `source/src/parser/`
  - Syntax-only lexer, parser, span-carrying AST, diagnostics, and canonical
    formatter modules.
- `source/src/sema/`
  - Semantic analysis, runtime schemas, security profiles, capability metadata,
    and verified IR modules.
- `source/src/bin/`
  - CLI binaries.
- `tests/rust/`
  - Rust integration tests and repository-level checks.
- `tests/scripts/`
  - Test and source-layout check scripts.
- `docs/`
  - Technical specification, syntax reference, and behavior documentation.
- `deprecated/online-dsl-forge/`
  - A crate of its own under the former name, which only re-exports
    `aluminium-dsl-forge`; the source of its one `0.4.0` upload, which no
    workflow publishes again.
- `devops/`
  - Release contract and crates.io index checks, which import only Node.js
    built-in modules, and their TypeScript tests and lint plugin.
- `.github/workflows/`
  - GitHub Actions workflows, including the crates.io Trusted Publishing
    release workflows.
- `CHANGELOG.md`
  - Release notes; a release takes the section named after its version.

## Contributor Guidance

`CONTRIBUTING.md` is the source of truth for contributor workflow, security
requirements, pull request checks, and commit-message format. Use these
sections before making or reviewing changes:

- [Contribution Workflow](CONTRIBUTING.md#contribution-workflow)
- [Commit Messages](CONTRIBUTING.md#commit-messages)
- [Security Requirements](CONTRIBUTING.md#security-requirements)
- [Pull Request Checklist](CONTRIBUTING.md#pull-request-checklist)
- [Crates.io Releases](CONTRIBUTING.md#cratesio-releases)

If this file and `CONTRIBUTING.md` diverge on workflow, testing,
documentation, or Conventional Commits requirements, follow `CONTRIBUTING.md`
and update this pointer file only when agent-specific orientation changes.
