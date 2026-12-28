# Contributing

Ferrux is young: the core works, and the renderers have still to prove themselves on a phone.
Right now a bug seen on a real device, or a good argument against a
[decision](../docs/decisions/README.md), is worth more than a feature.

## Before writing code

- **A new component?** Open a "New component" issue first. It has to exist on
  at least one system. Look in the [catalogue](../docs/catalog/README.md) for its place.
- **A colour, a size, a bit of space?** Read
  [decision 2](../docs/decisions/0002-no-graphic-parameters.md). The answer is no, but the need behind the
  question is interesting.
- **A change to the protocol?** Change [the specification](../docs/spec/protocol.md) in the same
  pull request.
- **A decision that is hard to undo?** Write a record, including what would change your mind.

## The code

```sh
tools/check   # formatting, lints, tests, documentation: the same as CI
```

- One idea per file, and the shortest code that is still clear.
- No dependencies, unless the pull request says what they save and what they cost.
- No `unsafe` outside `crates/ffi`.
- Only the system's own components. Nothing is drawn to look like one.
- Comments say why. The code says what.
- A test describes a behaviour in its name, and fails without the change it came with.
- A performance claim comes with the measurement and the way to repeat it.

## Where things are

| Path | Holds |
| --- | --- |
| `crates/protocol` | What crosses the boundary. Depends on nothing |
| `crates/core` | Signals and effects. Depends on nothing |
| `crates/ui` | The components, what an app imports as `ferrux`. Depends on the two above |
| `crates/headless` | The reference renderer. Knows only the protocol |
| `crates/ffi` | The C boundary, and the macro that declares a custom component. The only `unsafe` code |
| `crates/chart` | The line chart, made as any custom component |
| `platforms` | The native renderers |
| `examples` | Small apps, run without a screen |
| `tools/figures` | Draws every figure in the documentation from the real code: `cargo run -p figures` |
| `tools/bindings` | Writes the Swift and Kotlin sides of custom components: `cargo run -p ferrux-bindings` |
| `tools/catalog` | Checks that no native component is missing from the catalogue. Needs Xcode |
| `docs` | Specification, decisions, roadmap |

## Commits and pull requests

Work on a branch and open a pull request. Commits follow
[Conventional Commits](https://www.conventionalcommits.org/): `feat(ui): add Sheet`.

`main` takes only pull requests, up to date with it and green. They are merged with a merge
commit, so each commit should stand on its own. A new dependency must also pass
[`deny.toml`](../deny.toml): its licence, its source, and no known hole.

By contributing you agree to the [license terms](../README.md#license).
