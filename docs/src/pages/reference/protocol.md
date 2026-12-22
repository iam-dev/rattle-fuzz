---
description: Match Rattle test IDs, command arguments, RF1 replies and process statuses.
---

## Harness protocol

RattleFuzz uses the plain Rattle test harness. The compiler emits a list containing a 16-digit lowercase hexadecimal ID and a qualified test name. IDs may change after a rebuild.

```text [Illustrative test list]
0000000000000001 demo::rf_generated::average
0000000000000002 demo::rf_generated::division
0000000000000003 demo::rf_generated::stack
```

### Check the build

After upgrading to v0.1.2, run `rf generate` and rebuild with Bazel. The runner checks `src/rf_generated.rt` against the manifest. Before running a selected property it invokes `./demo_test_harness ID rf-check`. This probe returns exit 50 and one line containing `RF1 NAME HASH`, where HASH is the lowercase SHA-256 digest of the wrapper template before fingerprint substitution. It does not execute the property. An empty replay skips the probe.

Smoke values, input bounds and argument types affect generated code. Fixtures are runner inputs and do not require a rebuild. The probe checks only the generated wrapper. Configure [automatic builds](/reference/configuration#automatic-builds) or rebuild manually after editing application code.

### Inputs

Smoke tests receive the ID alone. Campaigns add the case-sensitive marker `rf1` followed by canonical unsigned decimal values. An empty vector still needs the marker.

```bash
./demo_test_harness 0000000000000001
./demo_test_harness 0000000000000001 rf1 255 255
./demo_test_harness 0000000000000003 rf1
./demo_test_harness 0000000000000003 rf1 1 0
```

### Outputs

Campaign stdout must contain exactly one matching line beginning with `RF1 ` and ending with a newline. The generated wrapper starts the reply on a fresh line even after a partial print. Use `-v` to see non-protocol stdout after the case exits. Use stderr for live diagnostics.

| Line | Harness exit | Result |
| --- | --- | --- |
| `RF1 average pass` | 50 | Accept |
| `RF1 average reject` | 50 | Discard |
| `RF1 average fail` | 51 | Confirm and reduce |
| Missing or inconsistent | Any normal exit | Protocol error |

Smoke mode uses exits 50 and 51 directly. Exit 52 means the harness lacks the ID. Check that the executable and list came from the same build. Signals and timeouts bypass line parsing.

### Troubleshooting

- **Missing wrapper** — Check `crate_name`, regenerate wrappers and rebuild.
- **Missing acknowledgment** — Check marker, arity, decimal syntax, bounds and depth. Generated wrappers reject invalid arguments before calling a property.
- **Duplicate acknowledgment** — Reserve lines beginning with `RF1 ` for the wrapper.
- **Unknown test ID** — Rebuild and refresh both paths in [rf.json](/reference/configuration). The runner supports plain tests only.

### Resource limits

The runner drains both output streams while the harness runs. The combined limit is 1 MiB. Exceeding it stops the process group with a runner error. A timeout also stops the group. Failed smoke tests print captured stdout. Use `-v` to see stdout from passing smoke tests.

The runner forwards stderr through a separate writer with a bounded queue. If the reader stalls, the runner can drop messages when the queue fills or when the process exits. The 1 MiB output limit still counts all captured bytes. When the harness exits, the runner stops remaining processes in its group and drains buffered output. A descendant holding a pipe open cannot turn an otherwise successful exit into a timeout. Ctrl-C and SIGTERM cancel the active group without recording a property failure.
