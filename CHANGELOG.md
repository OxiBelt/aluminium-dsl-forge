# Changelog

Release notes of `aluminium-dsl-forge`. A release takes the section named
after its version, `## X.Y.Z` or `## X.Y.Z-alpha.N`, `-beta.N`, or `-rc.N`,
as the notes of its GitHub release. See
[Crates.io Releases](CONTRIBUTING.md#cratesio-releases).

## Unreleased

- Preserve exact integer and mixed integer/float ordering for runtime threshold
  comparisons across the full `i64` range.

- Enforce body-access limits and phase restrictions when consuming whole body-bearing
  ancestor objects, including custom schema paths and expression-function results.

## 0.4.0

- Renamed the crate from `online-dsl-forge` to `aluminium-dsl-forge`. Replace
  the dependency, `online_dsl_forge::` paths with `aluminium_dsl_forge::`, the
  `online-dsl-forgectl` binary with `aluminium-dsl-forgectl`, and the
  `ONLINE_DSL_FORGE_*` variables of the repository scripts with
  `ALUMINIUM_DSL_FORGE_*`. The syntax, AST, canonical formatting, and runtime
  behavior are unchanged.
- Releases upload to crates.io from GitHub Actions with Trusted Publishing
  (OIDC) after a preflight that checks a signed version tag on `main`, its CI
  runs, its changelog section, and a reproducible package archive.
- The former name `online-dsl-forge` becomes a deprecated crate that only
  re-exports `aluminium-dsl-forge`; this release publishes it as
  `online-dsl-forge` `0.4.0`.
