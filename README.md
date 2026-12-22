# RattleFuzz

**Fuzz first. Prove second.**

Forge-inspired property testing for [Anthropic's Rattle](https://github.com/anthropics/rattle), a Rust-like language for formally verified systems software.

[![CI](https://github.com/iam-dev/rattle-fuzz/actions/workflows/ci.yml/badge.svg)](https://github.com/iam-dev/rattle-fuzz/actions/workflows/ci.yml)
![Rust 1.85+](https://img.shields.io/badge/Rust-1.85%2B-orange)
![Native target](https://img.shields.io/badge/native-Linux%20x86__64-blue)
![Experimental](https://img.shields.io/badge/status-experimental-yellow)
[![License](https://img.shields.io/badge/license-Apache%202.0-blue)](LICENSE)

Find concrete failures, reduce them to small counterexamples, and replay them after a fix — before investing in a formal proof.

> **Native stress test** — [RattleFuzz v0.1.1](https://github.com/iam-dev/rattle-fuzz/releases/tag/v0.1.1) passed **1,000,000 accepted cases with zero failures** across three starter properties. [See the results and reproduce the run](#million-case-stress-test).

> **Experimental status** — Passing cases do not establish formal correctness. This is an independent research-stage tool, not an official Anthropic or Foundry project.

[Try the demo](#quick-start) · [Getting started](docs/src/pages/introduction/getting-started.md) · [CLI reference](docs/src/pages/reference/rf.md)

![Development workflow: express an expected property, generate test inputs, shrink and replay failures, then pursue formal verification separately with Rattle.](assets/readme/workflow.svg)

## Why test formally verified software?

A proof can establish that a program meets its formal specification under stated assumptions. It cannot, on its own, tell you whether that specification captures every behaviour you intended.

RattleFuzz (`rf`) is designed to complement Rattle's proof workflow during development. Write a property expressing what your code should do, exercise it with generated inputs, and use concrete failures to refine your implementation or test assumptions. Passing a fuzz campaign is evidence from the tested cases, not a proof of correctness.

The workflow takes inspiration from Foundry's fuzz and invariant testing. RattleFuzz is its own CLI, with a different harness and configuration format.

## What you can do

| Capability | What it gives you |
| --- | --- |
| **Property-based fuzz testing** | Generate unsigned integer inputs, including boundary values. |
| **Stateful invariant testing** | Explore sequences of operations and check properties as state changes. |
| **Deterministic generation** | Reproduce generated cases with the same seed, property configuration and compatible CLI version. |
| **Automatic shrinking** | Reduce repeatable explicit failures and fingerprinted panics to smaller inputs or sequences. |
| **Failure replay** | Save a counterexample locally, then rerun it against a rebuilt harness. |
| **Unit and smoke tests** | Run ordinary tests alongside known inputs and generated campaigns. |

Saved failures are checked before fixtures, followed by new generated cases.

## Quick start

> **Only run tests in trusted checkouts.** Before testing or replaying a case, `rf` automatically executes the optional `build` command from `rf.json` with your permissions. Review the command and harness first.

**Try the portable demo without building Rattle.** You need Linux, Rust 1.85+ and Bash.

```sh
git clone https://github.com/iam-dev/rattle-fuzz.git
cd rattle-fuzz
cargo build --locked
./demo.sh -n 256 -s 42
```

The demo exercises rounding, integer division and a stack through a Rust stand-in for the Rattle test executable. It tests the generated wrapper logic and CLI, not native Rattle compilation or proofs.

To install `rf` on your PATH:

```sh
cargo install --locked --path .
```

For a native Rattle package, see the [installation guide](docs/src/pages/introduction/installation.md) and [Getting started](docs/src/pages/introduction/getting-started.md).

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

**Upgrading to v0.1.2** — Run `rf generate` and rebuild your harness and test list once. The runner compares generated source with the manifest, then asks each selected wrapper for its fingerprint. This catches a stale smoke case even when you regenerated the file but forgot to rebuild. The fingerprint covers the wrapper only. To rebuild after source or dependency edits, add an optional top-level field to a trusted `rf.json`, for example `"build": ["bazel", "test", "//tools/my_demo:demo_test"]`. The command runs once before discovery. Without it, `rf` warns that it cannot confirm source freshness. See [build configuration](docs/src/pages/reference/configuration.md#automatic-builds).

After any saved counterexample passes, RattleFuzz tries the fixtures, then generates more inputs until it has accepted 1,000 cases or encounters a failure or error.

Learn more about [fuzz testing](docs/src/pages/testing/fuzz-testing.md) and [configuring properties](docs/src/pages/reference/configuration.md).

## Find a bug. Shrink it. Replay it.

Consider a midpoint implementation that avoids overflow by dividing each byte before adding them:

```rust
pub fn midpoint(a: u8, b: u8) -> u8 {
    a / 2 + b / 2
}
```

When both operands are odd, rounding down twice loses a carry. The `average` property compares the result with a calculation using wider integers.

![Portable rounding example: the failing fixture [255, 255] is reduced to [1, 1]; the buggy result is zero, while the expected midpoint is one.](assets/readme/counterexample.svg)

Example output from the portable test harness with the rounding bug enabled:

```text
demo::rf_generated::average: Fail [255, 255], saved to .rf/failures/average.json
demo::rf_generated::average reduced to [1, 1] in 7 attempts
```

To try the same scenario in the documented, experimental native starter, introduce the bug, rebuild, and run the first fixture (from `tools/my_demo`, with no previous saved failure):

```sh
bazel test //tools/my_demo:demo_test
rf fuzz --match average -n 1 -s 42
cat .rf/failures/average.json
```

Fix the carry:

```rust
pub fn midpoint(a: u8, b: u8) -> u8 {
    a / 2 + b / 2 + (a & b & 1)
}
```

Rebuild and replay the recorded input:

```sh
bazel test //tools/my_demo:demo_test
rf replay --match average
```

A passing replay confirms the recorded case now passes; it does not prove that the implementation is correct for every input. An empty replay can also succeed, so confirm that a saved case was executed. Run another campaign afterward and keep important regression inputs as fixtures.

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

## Native validation

We ran the native harness on x86-64 Linux with Bazel 9.3.1 and [Rattle at `3237c1496`](https://github.com/anthropics/rattle/tree/3237c1496bb7566637d2bacf51c67d8c984d4e56). The compiler bootstrap produced identical stage 4 and 5 binaries. The trial runs Bazel with `--define checked=off` to check dependencies locally instead of importing release proof results.

The starter passed 10,000 accepted cases per property at seed `2026`. To check that the runner could detect a regression, we also introduced a rounding error. RattleFuzz found `[255, 255]`, reduced it to `[1, 1]` in seven attempts and replayed the smaller case successfully after the fix.

### Million-case stress test

We ran three native campaigns in parallel with seed `1000000`. Each campaign used its own property-specific input stream.

| Property | Accepted | Discarded | Failures |
| --- | ---: | ---: | ---: |
| Average | 333,333 | 0 | 0 |
| Division | 333,333 | 37,076 | 0 |
| Stack | 333,334 | 0 | 0 |
| **Total** | **1,000,000** | **37,076** | **0** |

### Reproduce the stress run

Follow the [native installation guide](docs/src/pages/introduction/installation.md), then run `./native.sh --runs 256 --seed 42` from this checkout. Change into the trial directory it prints and run these commands with the installed `rf` binary.

```sh
rf --match average  -n 333333 -s 1000000 --max-rejects 100000
rf --match division -n 333333 -s 1000000 --max-rejects 100000
rf --match stack    -n 333334 -s 1000000 --max-rejects 100000
```

The division property discards zero divisors. Discards, smoke tests and saved replays do not count toward the million accepted cases. Generated inputs can repeat. Reconstructing the v0.1.1 average stream gave 55,253 distinct pairs out of 65,536 possible byte pairs.

### Test an upstream library

[The chunks example](examples/chunks) calls Rattle's parallel `number_rows` implementation. It compares each pixel at index `i` with `i / width` for slices of 0–32 pixels and widths of 1–32. Fixtures cover empty slices, single-pixel rows and a short final row. The native Bazel test passed, followed by 10,000 accepted cases at seed `2026` with no failures or discards.

```sh
cargo build --locked --release
./examples/chunks/run.sh --runs 10000 --seed 2026
```

### Native CI

The [native workflow](.github/workflows/native.yml) runs the starter and upstream example on a dedicated, isolated x86-64 Linux runner labeled `rattle`. Provide AVX2, 32 GiB of RAM, Rustup with a default Rust toolchain, GCC, GNU tools, Python 3 and Bazel 9.3.1. The first run bootstraps the compiler. Subsequent runs reuse the compiler and Bazel cache under `~/.cache/rattle-fuzz/<revision>/`. Reserve that cache for trusted builds.

Run **Native Rattle** manually on `main`, or set the repository variable `RF_NATIVE_CI=true` to run it on relevant pushes to `main`. The supplied pull request workflow runs only the portable suite and docs build.

**Runner isolation** — A workflow condition alone cannot prevent another workflow from targeting a self-hosted runner. Before registering one, require approval for all outside contributors and restrict runner access to this trusted workflow on `main` where supported. Use disposable isolated machines without secrets or access to private networks. Never restore a cache writable by untrusted jobs. If you cannot enforce isolation, keep the runner unregistered and run `./native.sh` locally.

## Current status and limitations

RattleFuzz is an experimental tool. Use it only with trusted code and harnesses.

| Area | Status |
| --- | --- |
| Portable Rust demo and automated CLI tests | Implemented and tested by the project |
| Native Rattle integration | Starter compiled and passed on Linux x86-64 with Rattle `3237c1496` |
| Input types | `u8`, `u16`, `u32`, `u64`, bounded `Vec<u8>` |
| Fuzzing strategy | Seeded generation and fixtures; no coverage-guided fuzzing |
| Shrinking | Repeatable explicit failures and panics with matching signals and fingerprints. Bare signals and timeouts retain the original input. |
| Execution | A fresh process per input, with a timeout and combined 1 MiB output limit |

The harness inherits your environment and filesystem access; process isolation is not a security sandbox. Run trusted harnesses in an isolated environment, and keep private counterexamples and diagnostics under `.rf/` out of version control.

See the [changelog](CHANGELOG.md) for release details and seed compatibility.

## AI assistants

The agent-friendly documentation helps coding assistants select properties, generate harnesses and reproduce failures.

- [Prompting examples](docs/src/pages/introduction/prompting.md)
- [Documentation for agents](docs/src/pages/introduction/agents.md)
- [Markdown documentation index](https://iam-dev.github.io/rattle-fuzz/llms.txt)

When reporting results, distinguish the portable harness from a native Rattle build, record the command and seed, and never treat a passing campaign as a proof.

## Contributing

Feedback from developers exploring Rattle, property-based testing and formal verification is welcome. In particular, reproducible reports about native toolchain integration are useful at this stage.

Run the automated tests:

```sh
cargo test --locked
```

To preview the documentation with Node.js 24 and npm:

```sh
cd docs
npm ci
npm run dev
```

## License

RattleFuzz is licensed under the [Apache License 2.0](LICENSE).
