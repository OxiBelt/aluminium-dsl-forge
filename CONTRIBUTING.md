# Contributing to aluminium-dsl-forge

Thanks for helping improve `aluminium-dsl-forge`. This project parses and
evaluates untrusted DSL input, so changes to lexing, parsing, AST
canonicalization, semantic validation, security profiles, runtime schemas,
runtime values, operator dispatch, function/method calls, and evaluation limits
must be reviewed as
security-sensitive unless there is a clear reason they are not.

Use root-relative paths in root-level documentation, scripts, issues, and pull
request notes. For example, prefer `source/src/parser/parse.rs` over
`src/parser/parse.rs` unless the text explicitly says the command is being run
from a crate subdirectory.

## Repository Layout

Generated and local-only directories such as `target/`, `source/target/`,
`node_modules/`, and `tests/.tmp/` are not source contributions and should not
be committed.

| Path | Purpose | Change here when |
| --- | --- | --- |
| `source/` | Single publishable Rust crate and CLI. | You are changing parser, semantic analysis, runtime, CLI, public re-exports, compile API, or integration behavior. |
| `source/src/parser/` | Parser, AST, diagnostics, spans, and formatter modules. | You are changing lexer, parser, AST, diagnostics, spans, or canonical formatting behavior. |
| `source/src/parser/ast.rs` | Public AST model. | Syntax shape, serde AST, spans, or canonical representation changes. |
| `source/src/parser/parse.rs` and `source/src/parser/lexer.rs` | Handwritten parser pipeline. | Tokens, grammar, precedence, diagnostics, or parse recovery change. |
| `source/src/parser/format.rs` | Canonical formatting. | Normalized expression output or idempotency changes. |
| `source/src/sema/` | Semantic analysis modules. | You are changing runtime schemas, security profiles, capability metadata, regex policy, body-need inference, or verified IR. |
| `source/src/sema/analyzer.rs` | Semantic analyzer. | Validation traversal, diagnostics, phase restrictions, cost limits, regex checks, or body-access inference change. |
| `source/src/sema/schema.rs` and `source/src/sema/profile.rs` | Host schema and security profile model. | Public semantic API, capability metadata, profile defaults, or body-access types change. |
| `source/src/compile.rs` | Compatibility re-exports for semantic validation. | Public compile API exports change. |
| `source/src/runtime.rs` and `source/src/value.rs` | Evaluation and host integration. | Values, function/method/operator registry, limits, or evaluation semantics change. |
| `source/src/bin/` | CLI tooling. | `aluminium-dsl-forgectl` commands or command output changes. |
| `tests/rust/` | Rust integration tests and repository-level checks. | Behavior changes need regression coverage. |
| `tests/scripts/` | Check orchestration. | Local or CI test flows change. |
| `docs/` | Technical specifications and references. | User-visible syntax, APIs, compatibility, or behavior changes. |
| `.github/workflows/` | GitHub Actions workflows. | CI job structure or required checks change. |
| `deprecated/online-dsl-forge/` | Re-export crate under the former name, a workspace of its own. | Its pinned release version or deprecation notice change. |
| `devops/` | Release contract, crates.io index checks, and their TypeScript tests and lint plugin. | Release staging, publishing checks, or TypeScript tooling change. |
| `CHANGELOG.md` | Release notes, one section per released version. | A change should be in the next release notes, or a release is prepared. |

## Contribution Workflow

1. Identify the affected area before editing: parser, AST, formatter, semantic
   analyzer, runtime, CLI, tests, CI, or documentation.
2. Make the smallest reasonable change for the behavior being changed.
3. Add or update tests when syntax, diagnostics, canonical formatting, compile
   validation, security-profile, evaluation, CLI, or public API behavior
   changes.
4. Update documentation when behavior, syntax, commands, or public APIs change.
5. Run the relevant checks and mention any checks that could not be run.
6. Verify that generated test data and temporary files are cleaned up.

Rust development and release checks use Rust `1.100.1`, which is also the
minimum supported Rust version. When changing Rust code, prefer workspace-level
commands from the repository root:

```sh
cargo fmt --check
tests/scripts/check-tests-rustfmt.sh
tests/scripts/check-rust-module-size.sh
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-features
```

When dependency state changes, also run:

```sh
cargo audit
cargo deny check advisories
```

When changing the parser, semantic analyzer, runtime, rulepack renderer, fuzz
targets, or fuzz orchestration, also run the affected entries from the bounded
fuzz program documented in `docs/Fuzzing.md`. At minimum, install the pinned
`cargo-fuzz` version and run stable and AddressSanitizer smoke coverage for the
affected targets. Generated corpora, artifacts, and coverage output are not
source contributions. Promote only minimized, reviewed reproducers through the
explicit registry in `tests/rust/fuzz_regressions.rs`.

Release automation and its tests use Node.js `26.15.0`. Lint, type checks,
and tests use the exact pnpm version recorded in `package.json` (`12.29.0`).
Install pnpm directly, for example with `npm install --global pnpm@12.29.0`,
and ensure `pnpm --version` reports that version. The current Corepack
bootstrap is incompatible with pnpm 12's native executable; CI uses the pinned
`pnpm/setup` action. Dependency refreshes retain pnpm's 24-hour minimum
release age and upstream version constraints for indirect dependencies.

The release scripts, `devops/sources/release_contract.ts` and
`devops/sources/release_registry.ts`, import only Node.js built-in modules and
use only erasable TypeScript syntax, so the publishing job runs them with
`node` alone and installs no npm package while it can request an OIDC token.
Keep them that way.

When changing release automation, also run:

```sh
pnpm install --frozen-lockfile
pnpm run lint
pnpm run typecheck
pnpm run test
pnpm run release:check-dev
release_tmp="$(mktemp -d)"
node devops/sources/release_contract.ts package-check \
  --stage-dir "$release_tmp/stage" --target-dir "$release_tmp/target" \
  --digest-output "$release_tmp/crate.sha256"
git worktree remove --force "$release_tmp/stage"
```

## Crates.io Releases

Publishing is reserved to maintainers and needs an explicit decision to
release; permission to commit or push is not one. The published crate is
`aluminium-dsl-forge`, plus, once, the deprecated re-export crate under the
former name `online-dsl-forge` (see below). Both upload from GitHub Actions
with crates.io
[Trusted Publishing](https://crates.io/docs/trusted-publishing): crates.io
exchanges the workflow's OpenID Connect identity for a token that lasts
30 minutes, and no registry token is stored in the repository.

Git always holds the fixed development version `0.0.0-dev` and
`publish = false` in `source/Cargo.toml` and `Cargo.lock`; the release version
comes from the tag alone. The release workflows stage the tagged version in a
disposable detached worktree instead: they replace `0.0.0-dev` with the tag's
version in `source/Cargo.toml` and `Cargo.lock`, set
`publish = ["crates-io"]`, and package the crate there. The `Versioning checks`
job checks every pushed or proposed commit for that contract, and the
`Release package check` job packages and builds the crate from its archive the
way a release does.

1. Prepare a release pull request with one `## X.Y.Z` (or `## X.Y.Z-alpha.N`,
   `-beta.N`, `-rc.N`) section in [CHANGELOG.md](CHANGELOG.md), named after
   the version to release. Its text becomes the release notes.
2. Merge it and wait for successful `push` runs on its exact `main` commit of
   `Check aluminium-dsl-forge` and `CodeQL Advanced`.
3. Push a signed annotated tag named after the version, without a `v`:
   `git tag -s 0.4.0 -m 'aluminium-dsl-forge 0.4.0' && git push origin 0.4.0`.
   A tag is immutable: fix a mistake with a new version, never a retag.
4. `Prepare release draft` (`prepare-release-draft.yml`) runs the preflight
   (`release-preflight.yml`): GitHub must verify the tag's signature (any
   key GitHub verifies for the tagger counts, so the tag ruleset decides who
   may tag), the tag
   must point at a commit of `main` with the CI runs above, and the crate must
   stage, package, build from its archive, and pass its tests. It then creates
   a draft GitHub release with the changelog section; its job summary lists
   the SHA-256 digest of the crate archive.
5. Review the draft and publish it, then approve the `crates-io` deployment
   of the run that starts; together they are the approval to upload.
   `Publish crate` (`publish-crate.yml`) runs the preflight again, checks that the release is immutable and matches
   the tag and changelog, reproduces the archive and compares its digest with
   the preflight's before it asks crates.io for a token, and uploads the crate
   only if the official index does not have the version yet. It then waits
   for the index checksum to equal the staged archive's. Only this job has
   `id-token: write`, and it runs in the `crates-io` environment. Every step
   of that job could request a token, so the job runs only pinned actions,
   the pinned Rust toolchain, and the repository's dependency-free release
   scripts, and no build script.

Use **Re-run all jobs** after a transient failure: a version already in the
index with the same checksum counts as published and is skipped. Wait a few
minutes first, because the index can lag behind an upload. A version in the
index with another checksum, or yanked, fails the run and needs
investigation.

### Repository and crates.io Settings

These settings live outside the repository and are made by a maintainer.
They, not the checks in the workflows, are the security boundary: a tag-push
or release workflow runs the workflow files of the tagged commit, so whoever
can create a version tag could tag a commit with edited workflows that skip
every check above, and crates.io would still issue a token to a job named
`publish-crate.yml` in the `crates-io` environment. The workflow checks guard
against mistakes by maintainers, not against someone who can push tags.

- GitHub environment `crates-io` (Settings, Environments) whose deployment
  rule allows only tags matching `[0-9]*.[0-9]*.[0-9]*`, with maintainers as
  required reviewers and self-review allowed only if every maintainer may
  publish alone. Approve a deployment only for a run of `publish-crate.yml`
  on a published release whose preflight passed.
- Immutable releases enabled (Settings, General, Releases).
- A tag ruleset that blocks updates and deletions of version tags and
  restricts their creation to maintainers, with no bypass for other roles or
  apps.
- In the Trusted Publishing settings of the `aluminium-dsl-forge` crate on
  crates.io: GitHub owner `OxiBelt`, repository `aluminium-dsl-forge`,
  workflow filename `publish-crate.yml`, and environment `crates-io`. Then
  enable Trusted Publishing only.
- The same Trusted Publishing settings on the `online-dsl-forge` crate. It is
  already Trusted Publishing only, with a publisher that names the
  repository's former name and the removed `release.yml`; replace that
  publisher, or its uploads fail.

### First Release

crates.io does not let Trusted Publishing create a crate, so the first upload
of `aluminium-dsl-forge` uses a short-lived API token once. Push the tag and
wait for the draft as above, but do not publish the draft yet. Then, in a
clean Linux checkout of the exact tag with the canonical `origin` and a
current `origin/main`, with `version` set to the tag name:

```sh
release_tmp="$(mktemp -d)"
node devops/sources/release_contract.ts stage "$version" "$(git rev-parse HEAD)" --local \
  --stage-dir "$release_tmp/stage" --target-dir "$release_tmp/target" \
  --notes-output "$release_tmp/notes.md" --digest-output "$release_tmp/crate.sha256"
(
  cd "$release_tmp/stage" &&
  cargo publish --dry-run --package aluminium-dsl-forge --locked --allow-dirty \
    --no-verify --registry crates-io --target-dir "$release_tmp/target"
)
sha256sum "$release_tmp/target/package/aluminium-dsl-forge-$version.crate"
```

Compare both digests with the one in the draft workflow's job summary. Run the
same `cargo publish` command without `--dry-run`, with the token in
`CARGO_REGISTRY_TOKEN`, then revoke the token and remove the worktree with
`git worktree remove --force "$release_tmp/stage"`. Configure the Trusted
Publishing settings of both crates as listed above, then publish the GitHub
draft: `Publish crate` finds the version in the index, checks its checksum,
and skips its upload. If the version is that of the deprecated re-export
crate, its `deprecated` job then uploads `online-dsl-forge` through Trusted
Publishing. The next release exercises the OIDC upload of
`aluminium-dsl-forge`.

### Deprecated `online-dsl-forge` Crate

`deprecated/online-dsl-forge/` is a crate of its own, with its own
`[workspace]`, under the former name. It only re-exports
`aluminium-dsl-forge`, so that code written for the old name keeps building,
and marks itself deprecated in its description, README, and
`[badges] maintenance`. Unlike the main crate, it keeps a fixed release
version in Git and depends on `aluminium-dsl-forge` of that same version;
`release_contract.ts deprecated-check` checks that shape in CI and in the
preflight.

The release whose version equals the re-export crate's version publishes it
once: after the `publish` job of `Publish crate` has verified
`aluminium-dsl-forge` in the index, the `deprecated` job packages the
re-export crate from the clean tag checkout, checks that its archive locks
that exact release from crates.io, and only then asks crates.io for a token,
uploads it if the index does not have it yet, and checks the index checksum.
Every other release skips the job. To point the old name at a later release,
raise the version of both the crate and its dependency in a release pull
request.

## Commit Messages

Use Conventional Commits for commit messages:

```text
<type>(<scope>): <subject>
```

- `type` must be one of `feat`, `fix`, `chore`, `docs`, `ci`, `refactor`,
  `security`, `tests`, or `perf`.
- `scope` is the area touched by the code, such as `parser`, `ast`, `runtime`,
  `cli`, `workflows`, or `docs`.
- `subject` is a short imperative summary. Use a present-tense verb. Do not use
  past tense or past-perfect wording.
- In commit titles and detailed descriptions, wrap code keywords, paths,
  commands, configuration keys, function names, variable names, type names,
  module names, and literal values in Markdown inline code spans.

Valid examples:

```text
feat(parser): add `??` null-coalescing syntax
fix(runtime): reject integer division by zero
security(compile): fail closed on unknown methods
ci(workflows): run advisory checks
```

## Rust Module Organization

Do not force unrelated functionality into an existing Rust source file just
because the file already exists.

If new code belongs to a different responsibility or feature category, add a
new Rust module or source file under the most appropriate directory and wire it
through `lib.rs` or the relevant binary as needed.

Treat 750 lines as the review threshold for Rust source files under
`source/src/`. Files above that threshold should
be split into smaller responsibility-focused modules unless there is a
documented reason to keep the implementation together.

Keep module boundaries explicit:

- Lexing and tokenization should not be placed in runtime files.
- Parse-tree and public AST definitions should not be mixed with evaluation.
- Security profiles, capability metadata, regex policy, and verified IR belong
  in `source/src/sema/`, not in parser or runtime files.
- Host registry behavior should stay in runtime-focused modules.
- CLI argument handling should stay in binary or CLI support modules.
- Detailed syntax rules belong in `docs/Expression.md`, not only in comments.

## Security Requirements

Do not hard-code secrets, tokens, credentials, private URLs, cookies,
certificates, private keys, or production data in tests or examples.

Treat all DSL source strings and runtime JSON bindings as untrusted input.

When modifying parser, semantic analyzer, or runtime behavior, explicitly
consider:

- stack depth and recursive input shape
- expression step limits
- integer overflow
- division or remainder by zero
- string and array growth
- unknown variables, functions, methods, and object members
- profile phase restrictions and body-access inference
- regex admission, literal precompilation, and dynamic regex rejection paths
- malformed UTF-8 boundaries in diagnostics
- serialization compatibility
- fail-closed behavior on validation or runtime errors

For security-sensitive changes:

1. Identify attacker-controlled inputs.
2. Identify the affected trust boundary.
3. Add or update regression tests whenever practical.
4. Prefer fail-closed behavior for syntax, validation, and runtime errors.
5. Avoid `unwrap`, `expect`, `panic!`, `todo!`, or `unreachable!` on externally
   reachable input paths.
6. Run relevant tests or clearly state why they could not be run.
7. Summarize remaining risks and compatibility concerns.

## Do Not

- Do not remove tests just to make CI pass.
- Do not commit `target/`, generated build artifacts, temporary configs, logs,
  or local fixture output unless explicitly required.
- Do not silently change public syntax, canonical formatting, serialized AST,
  or runtime evaluation behavior.
- Do not add a parser generator or parser-combinator dependency without
  documenting why the handwritten parser is no longer sufficient.
- Do not add external I/O, callbacks, loops, mutation, or general-purpose
  scripting to the expression runtime without a new security design.

## Pull Request Checklist

Before opening or marking a pull request ready:

- The commit messages use the documented Conventional Commits format.
- The affected area is clear in the pull request description.
- User-visible behavior changes are covered in `README.md` or `docs/`.
- Syntax, canonical-formatting, compile, runtime, or CLI changes include
  regression tests whenever practical.
- Relevant local checks were run, or any skipped checks are explained.
- Temporary test data was removed.
- Security-sensitive changes describe attacker-controlled inputs, failure
  behavior, remaining risks, and compatibility concerns.
