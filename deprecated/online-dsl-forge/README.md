# online-dsl-forge (deprecated)

`online-dsl-forge` has been renamed to
[`aluminium-dsl-forge`](https://crates.io/crates/aluminium-dsl-forge). This
crate receives no further changes. It only re-exports `aluminium-dsl-forge`,
so that code written for the old name keeps building.

Replace the dependency:

```toml
[dependencies]
aluminium-dsl-forge = "0.4.0"
```

Then replace `online_dsl_forge::` with `aluminium_dsl_forge::` in paths. The
command-line tool is now `aluminium-dsl-forgectl`, installed with
`cargo install aluminium-dsl-forge`; this crate does not ship a binary. The
syntax, AST, canonical formatting, and runtime behavior are unchanged.

The source is at <https://github.com/OxiBelt/aluminium-dsl-forge>.
