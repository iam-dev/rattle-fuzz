---
description: Reproduce a rounding bug, inspect the saved input and verify a fix.
---

## Replaying failures

A concrete input lets you check a fix even when the compiler assigns different test IDs. Try this in a disposable [native starter](/introduction/getting-started).

::::steps

### Introduce a rounding bug

Replace the midpoint function in `src/lib.rt`. Leave the widened reference calculation unchanged.

```rust [src/lib.rt]
pub fn midpoint(a: u8, b: u8) -> u8 {
    a / 2 + b / 2
}
```

### Run the first fixture

```bash
bazel test //tools/my_demo:demo_test
rf fuzz --match average -n 1
cat .rf/failures/average.json
```

The first fixture is `[255, 255]`. Both divisions round down. The smaller input `[1, 1]` exposes the same error because the buggy function returns zero while the reference returns one.

### Fix the carry

```rust [src/lib.rt]
pub fn midpoint(a: u8, b: u8) -> u8 {
    a / 2 + b / 2 + (a & b & 1)
}
```

### Replay the saved input

```bash
bazel test //tools/my_demo:demo_test
rf replay --match average
```

::::

A changed binary produces a warning with both digests. The runner resolves the new ID and checks the stored tuple. An incompatible schema or a newly discarded case stops replay.

### What gets saved

Each property has one file under `.rf/failures/`. It includes the original and reduced inputs, seed, outcome, attempts, protocol, qualified name and SHA-256 digests of the schema and binary.

The runner saves before confirming. Repeatable explicit failures and identifiable panics can shrink. Timeouts and signals without a reliable panic fingerprint keep the original input. The reducer tries the minimum and its neighbor, then bisects the remaining range. This works best for threshold failures. It does not guarantee a global minimum.

Each smaller failure must repeat before the runner saves it. The runner skips candidates that fail to reproduce and reports how many it skipped. A protocol error or an exhausted shrink limit stops reduction with exit 1. The summary explains why it stopped and shows the last confirmed input kept on disk. The shrink limit counts candidate attempts, excluding confirmation runs.

:::tip
Use separate properties for independent assertions. The reducer recognizes the property and its explicit failure response. It cannot identify which assertion failed.
:::

A successful replay allows fresh cases on the next campaign. Add important regressions to the manifest as fixtures before a later failure replaces the record.

### Panic fingerprints

For a process terminated by a signal, the runner looks for one native panic header on stderr. A smaller input must reproduce the same signal and `file:line:column`. When the hook prints only `panicked: message`, the runner replaces each run of ASCII digits with a single marker and hashes the result. Numeric-only, very short, generic boxed payloads and ambiguous headers do not qualify. The shared 1 MiB output limit still applies.

A fingerprint is a heuristic. Different failures can share a location or normalized message. When the signal matches but the panic location changes, replay prints both locations and exits 2. Check whether an edit moved the original panic or the input reached another site. Older signal-only records replay using their original signal.

### Inspect and clean records

New records have a `state` field. A case starts as `pending`, becomes `confirmed` on reproduction and is marked `unstable` if initial confirmation disagrees. Replay prints the saved state alongside the new outcome. It labels older records without a state as `legacy`.

Protocol errors write a separate private file under `.rf/diagnostics/`. Check its input and error before rerunning. Passing replays retain regression inputs. To delete both kinds of records for configured properties whose names contain `average`, run the following command.

```bash
rf clean --match average
```

Omitting the filter deletes both kinds of records for every property in the manifest.

### Remove retired records

After renaming or deleting properties, use `rf clean --all` to include their records. This deletes every regular file ending in `.json` directly inside `.rf/failures/` and `.rf/diagnostics/`. Archive any records you want to keep first. The command skips subdirectories and symbolic links and cannot be combined with `--match`.

Both cleanup modes check the failure and diagnostic directories and enumerate their targets before removing any files. If either directory is a symbolic link, cleanup stops before deletion. An error during deletion itself can still leave some files in place.

### Keep records out of Git

New projects ignore `/.rf/` by default. In an older project, add `/.rf/` to the package’s `.gitignore`. Run `git ls-files -- .rf` to check for already tracked files. Ignore rules only apply to untracked files.
