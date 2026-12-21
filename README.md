# RattleFuzz

[![CI](https://github.com/iam-dev/rattle-fuzz/actions/workflows/ci.yml/badge.svg)](https://github.com/iam-dev/rattle-fuzz/actions/workflows/ci.yml)
![Rust 1.85+](https://img.shields.io/badge/Rust-1.85%2B-orange)
![Native target](https://img.shields.io/badge/native-Linux%20x86__64-blue)
![Experimental](https://img.shields.io/badge/status-experimental-yellow)

**Find bugs in Rattle programs with reproducible property tests and small counterexamples.**

RattleFuzz (`rf`) is a property-based testing tool for [Rattle](https://github.com/anthropics/rattle), a Rust-inspired language for writing and formally verifying systems software. Describe what your code should do, and RattleFuzz checks that behavior across many generated inputs.

When a property returns `Some(false)`, `rf` saves the input and reruns it. If the failure repeats, `rf` tries smaller inputs. Replay the saved counterexample after fixing the bug.

> **Experimental status.** Tested with the portable Rust demo and automated tests. Native Rattle compilation and proof validation are still unverified.

[Getting started](docs/src/pages/introduction/getting-started.md) · [CLI reference](docs/src/pages/reference/rf.md)

## Why RattleFuzz?

- **Fuzz testing** — exercise a function with many combinations of unsigned integers, including boundary values.
- **Invariant testing** — check that your data structure maintains its expected behavior across a sequence of operations.
- **Reproducible runs** — use a fixed seed to generate the same cases for each property. Saved failures replay first, followed by fixtures and then generated inputs.
- **Shrinking** — reduce a repeatable explicit property failure to a small input that helps you understand the bug.
- **Replay** — run a saved counterexample against a rebuilt program to verify a fix.
- **Unit tests** — run ordinary Rattle tests alongside your properties.

## Try it

Try the portable demo from the RattleFuzz checkout on Linux with Rust 1.85 or newer and Bash installed.

```sh
git clone https://github.com/iam-dev/rattle-fuzz.git
cd rattle-fuzz
cargo install --locked --path .
./demo.sh -n 256 -s 42
```

The demo tests integer rounding, division and a stack using a Rust stand-in for the Rattle test executable.

For your own Rattle package, follow the [installation guide](docs/src/pages/introduction/installation.md) to prepare the Rattle toolchain, then [Getting started](docs/src/pages/introduction/getting-started.md) to set up the starter project.

## Write a property

Suppose you want to test a function that calculates the midpoint of two bytes. A property compares its result with a reference calculation using wider integers to avoid overflow.

Write the property in `src/properties.rt`.

```rust
pub fn average(a: u8, b: u8) -> Option<bool> {
    Some(super::midpoint(a, b) as u16 == (a as u16 + b as u16) / 2)
}
```

A property returns one of three values.

| Return value | Meaning |
| --- | --- |
| `Some(true)` | The property holds for this input. |
| `Some(false)` | The input exposes a failure. |
| `None` | Discard an invalid input, such as a divisor of zero in a division property. |

Add or update the corresponding entry in the `properties` array of `rf.json`.

```json
{
  "name": "average",
  "args": [{"type": "u8"}, {"type": "u8"}],
  "smoke": [2, 4],
  "fixtures": [[255, 255], [1, 1]]
}
```

The name matches your Rattle function, `args` defines its input types, `smoke` is an example expected to pass, and `fixtures` are concrete cases that run before random inputs.

`rf generate` creates a small test function (a wrapper) for each property. You build these functions into the Rattle test executable (the harness), which `rf` starts once per input.

Run these commands from `tools/my_demo` after connecting the harness and test list as shown in [Getting started](docs/src/pages/introduction/getting-started.md#connect-the-harness). For another package, adjust the Bazel target and the `harness` and `list` paths in `rf.json`.

```sh
rf generate
bazel test //tools/my_demo:demo_test
rf fuzz --match average -n 1000 -s 42
```

After any saved counterexample passes, RattleFuzz tries the fixtures, then generates more inputs until it has accepted 1,000 cases or encounters a failure or error.

Learn more about [fuzz testing](docs/src/pages/testing/fuzz-testing.md) and [configuring properties](docs/src/pages/reference/configuration.md).

## Find and fix a bug

Imagine the midpoint implementation divides each number by two before adding them.

```rust
pub fn midpoint(a: u8, b: u8) -> u8 {
    a / 2 + b / 2
}
```

In a fresh starter with no saved failures, rebuild the buggy harness and run the first fixture.

```sh
bazel test //tools/my_demo:demo_test
rf fuzz --match average -n 1 -s 42
```

Example output from the portable test harness with the rounding bug enabled.

```text
demo::rf_generated::average: Fail [255, 255], saved to .rf/failures/average.json
demo::rf_generated::average reduced to [1, 1] in 7 attempts
```

The first fixture, `[255, 255]`, exposes a rounding error. RattleFuzz saves the failure and reduces it to `[1, 1]`. For that input the buggy function returns zero, but the expected midpoint is one.

Inspect the saved input.

```sh
cat .rf/failures/average.json
```

After correcting the implementation and rebuilding your harness, replay the failure.

```sh
rf replay --match average
```

If replay passes, run the fuzz campaign again. The starter already includes `[1, 1]` as a fixture, so future runs check it even after cleanup.

See the [replay guide](docs/src/pages/testing/replay.md) for confirmation states, diagnostics and record cleanup.

## Test stateful behavior

Use invariant testing for structures such as stacks, queues and counters. Write a property that takes a `Vec<u8>` and interprets each byte as an operation. Create fresh state for each sequence and check your invariant after every operation.

For example, the starter stack property treats zero as a clear, bytes 1–127 as pushes, and bytes 128–255 as pops.

```sh
rf invariant --match stack -n 256 -s 42
```

RattleFuzz generates sequences up to your configured depth. When an explicit failure reproduces, it tries removing operations and lowering values to find a simpler sequence.

See [invariant testing](docs/src/pages/testing/invariant-testing.md).

## Commands at a glance

| Command | What it does |
| --- | --- |
| `rf` | Run unit and smoke tests, replay saved failures, then generate new cases. |
| `rf init` | Create an example Rattle test package. |
| `rf generate` | Refresh generated wrappers after editing `rf.json`. |
| `rf test` | Run unit tests and one smoke input per property. |
| `rf fuzz` | Test scalar properties. |
| `rf invariant` | Test properties using byte sequences. |
| `rf replay` | Run saved counterexamples. |
| `rf clean` | Delete saved failures and diagnostics for configured properties. |
| `rf clean --all` | Delete all regular JSON files in both record directories, including records for retired properties. |

Use `--match` to select tests, `-n` to set the number of accepted cases per property, and `-s` to choose a seed. See the [complete CLI reference](docs/src/pages/reference/rf.md) for all options.

## Current status

RattleFuzz is an experimental Linux tool. Only run it on code you trust. It supports unsigned integer inputs (`u8`, `u16`, `u32`, `u64`) and bounded byte sequences (`Vec<u8>`). It runs each case in a fresh process with a timeout and a combined 1 MiB output limit. The process inherits your environment and filesystem access, so use an isolated environment.

Property tests complement Rattle's proofs. They test examples and generated inputs, while proofs establish properties under their formal assumptions. Coverage-guided fuzzing and shrinking of signal-only failures are not yet supported.

See the [changelog](CHANGELOG.md) for release details and seed compatibility.

## AI assistants

See [Prompting](docs/src/pages/introduction/prompting.md) for example testing tasks and [Documentation for agents](docs/src/pages/introduction/agents.md) for Markdown guides and indexes.

## Contributing to the docs

Run `cargo test --locked` from the checkout to check the portable examples. To preview the documentation with Node.js 24 and npm, run the following commands.

```sh
cd docs
npm ci
npm run dev
```

## License

RattleFuzz is licensed under the [Apache License 2.0](LICENSE).
