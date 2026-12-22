---
description: All rf commands, flags, defaults and exit codes.
---

## rf

Run tests and properties from the current directory.

```text
rf [OPTIONS] [COMMAND]
```

Without a command, `rf` runs unit and smoke tests, saved cases, then fresh campaigns in manifest order. The first failure stops the run.

### Commands

| Command | Behavior |
| --- | --- |
| `rf init` | Create rf.json, BUILD.bazel, example properties and wrappers in the current directory. Existing starter files are protected. The command adds `/.rf/` to the local `.gitignore` and preserves existing rules. |
| `rf generate` | Validate the manifest and refresh src/rf_generated.rt. Rebuild with Bazel after generation. |
| `rf test` | Run plain unit tests and smoke cases once. |
| `rf fuzz` | Replay saved scalar failures and generate integer tuples. |
| `rf invariant` | Replay saved vector failures and generate byte sequences. |
| `rf replay` | Run saved cases only. An empty replay prints `no saved cases for selected properties` and starts no harness processes. A configured build still runs. |
| `rf clean` | Delete saved failures and diagnostics for configured properties. Use `--match` to narrow the selection. |
| `rf clean --all` | Delete all regular JSON files in both record directories, including records for removed properties. Cannot be combined with `--match`. |

### Options

| Flag | Default | Description |
| --- | --- | --- |
| `-n, --runs` | 256 | Positive number of accepted cases per property |
| `-s, --seed` | 42 | Unsigned 64-bit seed |
| `--match` | All | Case-sensitive substring of a property name or qualified unit test name |
| `--max-rejects` | Larger of 256 and `--runs` | Allowed discards per property before the next discard stops the run |
| `--shrink-limit` | 256 | Maximum reduction attempts. Set to zero to keep the original input. |
| `--timeout-ms` | 5000 | Positive child timeout in milliseconds |
| `-v, --verbose` | Off | Show test invocations and non-protocol stdout on stderr |
| `-h, --help` | | Show help |
| `-V, --version` | | Print the CLI version |

### Examples

```bash [Repeat a scalar campaign]
rf fuzz --match average -n 10000 -s 42
```

```bash [Trace one sequence]
rf invariant --match stack -n 1 -v
```

```bash [Verify a fix]
rf replay --match division
```

### Exit codes

| Code | Meaning |
| --- | --- |
| 0 | All selected checks passed or replay found no saved cases |
| 1 | A test failed, timed out or terminated by signal |
| 2 | Invalid configuration, build failure, discovery or protocol error, exhausted reject budget or inconsistent replay |
| 129 | Runner received SIGHUP |
| 130 | Runner interrupted by Ctrl-C (SIGINT) |
| 143 | Runner stopped by SIGTERM |

See [harness protocol](/reference/protocol) for the child process exit codes.
