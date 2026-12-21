---
description: Run the RattleFuzz starter suite and create a Rattle project with rf.
---

## Getting Started

RattleFuzz tests Rattle programs with inputs you choose and inputs it generates. After [installing RattleFuzz](/introduction/installation), use `rf` to run the whole suite or select one kind of test.

| Command | Purpose | Guide |
| --- | --- | --- |
| `rf test` | Run unit tests and one known example per property | [Writing tests](/testing) |
| `rf fuzz` | Try many combinations of unsigned integers | [Fuzz testing](/testing/fuzz-testing) |
| `rf invariant` | Check state after each action in a sequence | [Invariant testing](/testing/invariant-testing) |
| `rf replay` | Run saved counterexamples against a new build | [Replaying failures](/testing/replay) |

:::tip
Run `rf fuzz --help` to see available flags. The [CLI reference](/reference/rf) lists every command and default.
:::

## Quick start with the portable demo

From the RattleFuzz checkout, try the example suite with Rust and Bash on Linux.

::::steps

### Build the CLI

```bash
cargo build --locked
```

### Run the three examples

```bash
./demo.sh -n 256 -s 42
```

### Focus on one property

:::terminal
```bash
./demo.sh test --match average
```

```ansi
Created rf.json, BUILD.bazel and src/. Build the harness before running rf.
average smoke: Pass
```
:::

::::

The starter checks rounding, integer division and a stack. Division discards zero divisors. A discard consumes a rejection allowance, so you still get 256 accepted cases.

:::note
The demo uses a temporary directory and a Rust dispatcher. It checks the generated logic and the CLI. Use the native workflow below to compile Rattle and check proofs.
:::

## Create a native project

Start at the directory containing `MODULE.bazel` in a [bootstrapped Rattle checkout](/introduction/installation).

::::steps

### Create the package

```bash
mkdir -p tools/my_demo
(cd tools/my_demo && rf init)
```

### Build and test the package

```bash
bazel test //tools/my_demo:demo_test
```

### Connect the harness

```bash
cd tools/my_demo
ln -s ../../bazel-bin/tools/my_demo/demo_test_harness demo_test_harness
ln -s ../../bazel-bin/tools/my_demo/demo.tests.test-list test-list
```

### Run your first campaign

```bash
rf
rf fuzz --match average -n 1000 -s 42
```

::::

Keep running `rf` from the package directory. Next, [write a test](/testing) or [introduce a rounding bug](/testing/replay) to see how shrinking works.
