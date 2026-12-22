---
description: Install the Rust CLI and prepare a native Rattle checkout.
---

## Installation

### Install rf

From the RattleFuzz repository, use Linux, Bash and Rust 1.85 or newer. Make sure Cargo's bin directory is on your PATH.

```bash
cargo install --locked --path .
rf --version
cargo test --locked
```

You can now [run the portable demo](/introduction/getting-started). Native projects also need a Rattle compiler.

### Install Rattle

Use x86-64 Linux with AVX2, Rustup and Bazel 9.3.1. Allow several hours and 32 GiB of RAM for the [upstream bootstrap](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/README.md#building-from-source). Run these commands from the RattleFuzz checkout with an unused sibling directory named `rattle`.

```bash
git clone https://github.com/anthropics/rattle.git ../rattle
export RATTLE_ROOT="$(cd ../rattle && pwd)"
git -C "$RATTLE_ROOT" checkout 3237c1496bb7566637d2bacf51c67d8c984d4e56
(cd "$RATTLE_ROOT/antt" && rustup target add x86_64-unknown-linux-musl)
(cd "$RATTLE_ROOT/rattle" && ./bootstrap.sh)
```

The bootstrap compares the last two compiler builds. Wait until it reports that stages 4 and 5 are equal.

### Run the native trial

The trial requires Python 3 for checking the reduced failure record.

```bash
./native.sh --runs 256 --seed 42
```

It creates a temporary package under Rattle's `tools` directory and prints the path. It builds with proof checks, exercises malformed inputs, runs the suite and verifies that a deliberate rounding error shrinks to `[1, 1]`. It restores the source and replays the saved case. A second check injects two panic locations, verifies that shrinking preserves the first location, then restores and replays again. The trial uses the manifest build command for all rebuilds.

:::warning
Rattle is an unaudited research preview. Run trusted code in isolation. Each case starts a process with access to the working directory and environment.
:::
