# RattleFuzz

`rf` runs unit tests and seeded property tests for [Rattle](https://github.com/anthropics/rattle). Write the properties in Rattle. The Rust CLI generates ordinary zero-argument tests and starts a fresh process for each case.

This is an experimental tool for trusted projects on Linux. Use an isolated environment. Child processes inherit the current directory and environment and can access files. A new process resets memory only. Keep child output small. Rattle itself is a research preview.

## Documentation

Start with [Getting Started](docs/src/pages/introduction/getting-started.md), [fuzz testing](docs/src/pages/testing/fuzz-testing.md) or the [CLI reference](docs/src/pages/reference/rf.md). The documentation site uses Vocs. With Node.js 24 and npm, run the following from the repository root.

```sh
cd docs
npm ci
npm run dev
```

Use `npm run build` for the production site.

## Try it with Rust

Use Rust 1.85 or newer, Bash and Linux.

```sh
cargo install --locked --path .
cargo test --locked
./demo.sh -n 256 -s 42
```

The demo compiles the Rust-compatible portion of the starter and its generated wrappers using rustc and a stand-in dispatcher. It checks malformed inputs and runs average, division and stack. This checks runner behavior only. Native compilation and Rattle proofs require the separate trial below.

## Native trial

Use the [upstream bootstrap instructions](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/README.md#building-from-source) at revision `3237c1496bb7566637d2bacf51c67d8c984d4e56`. Install Bazel 9.3.1 and Python 3 for the trial. Set RATTLE_ROOT to the directory containing antt, rattle and x86-model.

```sh
RATTLE_ROOT=/workspace/rattle ./native.sh --runs 256 --seed 42
```

The script creates a unique package under the checkout's rattle/tools directory and prints its location. It runs Bazel with proofs enabled, checks the wire protocol, runs the requested campaign, introduces a rounding error in the disposable demo, checks reduction to [1, 1], restores the source, rebuilds and replays. The directory remains for inspection. Use RF_JOBS and RF_BAZEL_CACHE to configure Bazel. A failed proof or native trial blocks adoption. Measure native throughput separately before relying on this process model.

## Start a project

Run `rf init` in a new package inside the Rattle Bazel workspace. It refuses to overwrite starter files. Edit src/properties.rt and rf.json, then run `rf generate` from the package. Run this after every schema or smoke-case edit. Rebuild whenever the sources change. For example, from the directory containing Rattle's MODULE.bazel, with rf on PATH:

```sh
mkdir -p tools/my_demo
(cd tools/my_demo && rf init)
bazel test //tools/my_demo:demo_test
cd tools/my_demo
ln -s ../../bazel-bin/tools/my_demo/demo_test_harness demo_test_harness
ln -s ../../bazel-bin/tools/my_demo/demo.tests.test-list test-list
rf
```

Alternatively set `harness` and `list` in rf.json to the compiled plain harness and its matching test list. Paths are relative to the project directory. Keep the executable unchanged during a campaign.

| Command | Behavior |
| --- | --- |
| `rf` | Unit and smoke tests, replay, scalar and vector campaigns |
| `rf test` | Ordinary plain tests and one smoke input per wrapper |
| `rf fuzz -n 10000 -s 42` | Scalar properties with 10,000 accepted cases each |
| `rf invariant` | Byte-vector properties with one fresh state per sequence |
| `rf replay --match average` | Only saved cases for matching properties |
| `rf clean --match average` | Delete saved records for matching configured properties |
| `rf generate` | Refresh src/rf_generated.rt |

`--match` uses substring matching. Use `-v` to see commands. The first failure stops the run. Exit 0 means success, 1 means a test failed, and 2 means configuration, protocol or stability trouble. Ignored and expected-panic unit tests are skipped. Wrappers with these annotations are rejected. IO harness dispatch is unsupported.

## Property contract

See [the manifest](templates/rf.json) and [properties](templates/properties.rt). Each name maps to a public helper in the test-only properties module. Return Some(true) for success, Some(false) for a counterexample and None to discard. The smoke case must pass. Check invariants after every action and create fresh state inside the property.

- Supply 1–16 scalar arguments of type u8, u16, u32 or u64 with optional inclusive min and max. Generation mixes endpoints, adjacent values and uniform samples.
- Alternatively use a single Vec<u8> with depth 1–1024. Empty sequences are valid. In the example, zero clears, 1–127 push and 128–255 pop.
- Fixtures run in order before seeded ChaCha8 generation. The defaults are 256 accepted cases, 256 permitted rejects, 256 shrink attempts, seed 42 and 5000 ms per child. Override with `--runs`, `--max-rejects`, `--shrink-limit`, `--seed` and `--timeout-ms`.

The CLI resolves the current hexadecimal test ID by qualified name. Campaign arguments are the ID, rf1 and canonical decimal values. Exactly one stdout line must say `RF1 NAME pass` or `RF1 NAME reject` with exit 50, or `RF1 NAME fail` with exit 51. A parse error, missing marker, duplicate marker or mismatched status cannot pass. Smoke tests only receive an ID.

## Failures

Inspect `.rf/failures/NAME.json`. The runner saves the original before confirmation. It reduces repeatable explicit failures by deleting action chunks and lowering values within bounds. A final replay must still fail. Signals and timeouts are retried without shrinking. Use a separate property per assertion since two explicit failures of the same property share an identity.

Records include both inputs, protocol, qualified name, seed, schema and executable SHA-256. Replay refuses incompatible schemas and warns on binary changes. A passing replay permits new cases. A reject or changed failure is an error. There is one current failure record per property. Archive records separately for persistent regressions. Coverage feedback and panic minimization are deferred.

### Diagnostics and cleanup

Protocol errors include the input, property and seed. Inspect `.rf/diagnostics/NAME.json` for the latest error. New records are owner-only. `rf init` adds `/.rf/` to the project’s `.gitignore`. For existing projects, add that rule manually and check for already tracked records. Replay displays the saved confirmation state. Passing replays retain the saved case. Run `rf clean` to delete both kinds of records for all configured properties, or narrow it with `--match`. Use `rf clean --all` to remove every regular JSON file in the two record directories, including records for retired properties.

Each harness process group has a timeout and a combined 1 MiB stdout and stderr limit. The runner forwards stderr through a bounded queue. If the reader stalls, some diagnostics may be dropped to keep timeouts and cancellation responsive. Failed smoke tests show captured stdout. Interrupting a run with Ctrl-C stops the active process group and exits with code 130. SIGTERM exits with code 143. From 0.1.1, the seed and property name jointly determine each random stream. See the [changelog](CHANGELOG.md) for compatibility details.
