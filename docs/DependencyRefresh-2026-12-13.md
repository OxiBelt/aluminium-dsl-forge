# Dependency refresh qualification: 2026-12-13

Baseline: `55a62d23defeaf226fc9713c104bb63d3b6e0864`. This refresh covers the
single Cargo workspace (library and fuzz crate), both pnpm lockfile documents,
toolchains, Cargo-installed tools, and every GitHub Action reference.

It was prompted by `cargo audit` failing on `main` and on every open pull
request: three RustSec advisories published on 2026-12-06 affect
`serde_json 1.0.154`, and `serde`, `serde_core`, and `serde_derive 1.0.229`
were yanked.

| Advisory | Crate | Title | Fixed in |
| --- | --- | --- | --- |
| `RUSTSEC-2026-0650` | `serde_json` | Parsing `Value` from untrusted input can overflow stack | `>=1.0.157` |
| `RUSTSEC-2026-0649` | `serde_json` | Deserializing `RawValue` from `Map` skips JSON validation | `>=1.0.157` |
| `RUSTSEC-2026-0659` | `serde_json` | Deserialization of `bool` in a map key can produce non-UTF-8 error message | `>=1.0.156` |

The library parses untrusted JSON bindings with `serde_json`, so the manifests
now require `serde_json >= 1.0.157` rather than relying on the lockfile alone.

## Compatibility and policy

- Minimum supported Rust version: `1.99.1` → `1.100.1`; stable CI: `1.99.1` → `1.100.1`.
- ASan nightly: `nightly-2026-11-10` → `nightly-2026-12-12`, including LLVM tools.
- Node.js LTS: `26.13.0` → `26.15.0`; pnpm: `12.18.0` → `12.29.0`, still pinned
  by SHA-512 in `packageManager`.
- Cargo package versions remain `0.0.0`; release rewriting stays confined to release checkouts.
- pnpm keeps its 1,440-minute minimum release age, build allowlist, and upstream transitive constraints.
- JSON keeps `arbitrary_precision` and `float_roundtrip`; YAML keeps default features disabled and only `deserialize` enabled.
- Production Rust source and golden fixtures are unchanged. No DSL/API migration is required beyond the compiler minimum.
- The CI job `Test with rust-1.99.1` is now `Test with rust-1.100.1`; a branch
  protection rule that requires it by name must be updated.

## Cargo inventory

| Package | Before | After |
| --- | --- | --- |
| `annotate-snippets` | `0.12.17` | `0.12.18` |
| `anstyle` | `1.0.14` | `1.0.15` |
| `cc` | `1.11.1` | `1.14.0` |
| `find-msvc-tools` | `0.1.15` | `0.1.18` |
| `getrandom` | `0.4.3` | `0.4.4` |
| `granit-parser` | `2.1.0` | `3.1.0` |
| `hashbrown` | `0.17.1` | `0.17.2` |
| `indexmap` | `2.14.2` | `2.15.0` |
| `memchr` | `2.8.3` | `2.8.4` |
| `r-efi` | `6.0.0` | `7.2.0` |
| `regex` | `1.13.1` | `1.13.2` |
| `regex-automata` | `0.4.18` | `0.4.19` |
| `regex-syntax` | `0.8.11` | `0.8.12` |
| `serde` | `1.0.229` (yanked) | `1.0.230` |
| `serde-saphyr` | `2.1.1` | `3.0.0` |
| `serde_core` | `1.0.229` (yanked) | `1.0.230` |
| `serde_derive` | `1.0.229` (yanked) | `1.0.230` |
| `serde_json` | `1.0.154` | `1.0.157` |
| `smallvec` | `1.16.5` | `1.16.6` |
| `toml` | `1.2.1+spec-1.1.0` | `1.2.3+spec-1.1.0` |
| `toml_parser` | `1.1.5+spec-1.1.0` | `1.1.7+spec-1.1.0` |

Every other resolved package is already at its newest release, and
`cargo update --verbose` reports no package held back. The `r-efi ^6`
constraint from the previous refresh is gone: `getrandom 0.4.4` accepts
`r-efi 7`.

`serde-saphyr 3.0.0` is a major release; its breaking changes concern native
diagnostic rendering and the opt-in `null_as_string` option. The repository
uses it only as a test dependency, through `serde_saphyr::from_str` in
`tests/rust/fuzz_program_contract.rs`, which needs no change.

## pnpm inventory

| Package | Before | After |
| --- | --- | --- |
| `@types/node` | `26.6.6` | `26.6.12` |
| `es-toolkit` | `1.53.2` | `1.54.0` |
| `oxlint` | `1.93.0` | `1.97.0` |
| `oxlint-tsgolint` | `7.0.2006` | `7.0.2009` |
| `pnpm` | `12.18.0` | `12.29.0` |

Platform packages track their parent releases: `@oxlint/*` → `1.97.0`,
`@oxlint-tsgolint/*` → `7.0.2009`, and `@pnpm/exe.*` → `12.29.0`, which adds
the `linux-loong64` and `netbsd-x64` executables. These optional targets were
inventoried; execution qualification is Linux x86_64.

Held back:

- `tsx 4.23.16` was published 2026-12-12T22:22Z, within pnpm's 24-hour minimum
  release age, so `tsx` stays at `4.23.15`.
- `undici-types` stays at `8.9.0` below upstream `8.14.1` because
  `@types/node 26.6.12` requires `~8.9.0`.
- `esbuild 0.28.2` is the newest release.

## CI and installed tools

| Component | Before | After |
| --- | --- | --- |
| `cargo-audit` | `0.23.0` | unchanged |
| `cargo-deny` | `0.20.2` | `0.22.3` |
| `cargo-fuzz` | `0.13.2` | unchanged |
| `actions/checkout` | `7.0.1` | unchanged |
| `actions/cache` | `6.1.0` | unchanged |
| `actions/setup-node` | `7.1.0` | `7.2.0` |
| `pnpm/setup` | `3.1.2` | `3.2.0` |
| `actions/upload-artifact` | `7.0.2` | unchanged |
| `actions/download-artifact` | `8.0.2` | unchanged |
| `github/codeql-action` | `4.39.3` | `4.39.6` |
| `rust-lang/crates-io-auth-action` | `1.0.6` | unchanged |

Action release tags were resolved to commit SHAs; annotated tags were peeled.
The CodeQL Action release was distinguished from its bundle releases. The new
`actions/setup-node` and `pnpm/setup` releases still accept every input the
workflows pass, and both run on Node 24 internally.

## Qualification

- Rust formatting, test formatting, module-size checks, Clippy with warnings
  denied, and locked full-workspace compilation, including the fuzz crate,
  passed on Rust `1.100.1`.
- Rust tests: 192 passed; pnpm tests: 11 passed.
- Frozen pnpm install, lint, typecheck, tests, the version-placeholder check,
  and `pnpm audit` passed on Node.js `26.15.0`; the audit reported zero
  vulnerabilities and `pnpm outdated` reported nothing.
- `cargo audit 0.23.0` and `cargo deny 0.22.3 check advisories` passed against
  current RustSec data (1,641 advisories, 52 crate dependencies).
- All four workflows passed `actionlint 1.7.12` with ShellCheck.
- All six stable/ASan smoke combinations passed (256 runs per combination).
- Release rewriting and the locked `cargo publish --dry-run` passed in a
  disposable copy; no upload occurred.

No sustained fuzzing campaign was run for this refresh; the scheduled
`fuzz-sustained` workflow covers it after delivery.

## Resolved graph checksums

SHA-256 of the qualified committed lockfile contents:

| File | SHA-256 |
| --- | --- |
| `Cargo.lock` | `ee45b06ea09f3e912b2bc90700b9080795077520f442e5ed32ef1598d4c37c75` |
| `pnpm-lock.yaml` | `236992584125b2b5eca189d2f366cc59c1cfcb980a03d6bde40992af76da4289` |

## GitHub reconciliation and limits

Open dependency pull requests at the time of this refresh, all covered here:

- Cargo: #56 (`regex`), #62 (`toml`), #65 (`serde-saphyr`), and #66 (`serde_json`).
- npm: #63 (`@types/node`) and #64 (`oxlint-tsgolint`).
- GitHub Actions: #57 (`pnpm/setup`) and #59 (`github/codeql-action`).

They were not closed from this change; Dependabot closes a proposal once the
default branch satisfies it.

Hosted Actions execution after delivery is not part of this local
qualification. Generated corpora, coverage, logs, and temporary copies are
excluded from commits.
