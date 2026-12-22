---
description: Configure test discovery, numeric ranges, fixtures and action depth in rf.json.
---

## rf.json

Place `rf.json` in the directory where you run `rf`. Run `rf init` to create the full starter or use this minimal example with the average helper.

```json [rf.json]
{
  "crate_name": "demo",
  "harness": "demo_test_harness",
  "list": "test-list",
  "properties": [
    {
      "name": "average",
      "args": [{"type":"u8"}, {"type":"u8"}],
      "smoke": [2, 4],
      "fixtures": [[255, 255], [1, 1]]
    }
  ]
}
```

### Project fields

| Field | Meaning |
| --- | --- |
| `crate_name` | Crate prefix used in the test list |
| `build` | Optional nonempty array of strings naming the build program and its arguments |
| `harness` | Path to the executable plain harness |
| `list` | Path to the matching compiler-generated test list |
| `properties` | Nonempty list of properties with distinct names |

Relative paths resolve from your working directory. Unknown fields are rejected.

### Automatic builds

Add a top-level field like this one to the starter manifest, adjusting the Bazel target to your package.

```json
"build": ["bazel", "test", "//tools/my_demo:demo_test"]
```

> **Only run tests in trusted checkouts.** Testing and replay automatically execute the `build` command from `rf.json` in the package directory with your environment and filesystem permissions.

The runner invokes the program directly. Each array entry is one argument. Shell expansion and quoting are unnecessary. Both build output streams go to stderr so you can pipe test results separately on stdout. The harness output limit and `--timeout-ms` apply only to harness processes.

The default suite, `test`, `fuzz`, `invariant` and `replay` build once before reading the test list. A missing program or unsuccessful build stops the run with exit 2. `init`, `generate` and `clean` skip the command. Regenerate wrappers separately when changing a property's name, smoke case or arguments.

Without `build`, the runner warns and uses your existing harness. The wrapper fingerprint cannot detect edits in application code. Choose a build command that updates both the harness and test list and tracks the relevant dependencies.

### Property fields

- `name` names a helper in `src/properties.rt`. Use an ASCII identifier starting with a letter. Avoid language keywords.
- `args` declares the helper's parameters in order.
- `smoke` is one complete, passing input.
- `fixtures` is an optional array of complete inputs. The runner tries these in order, counting accepted fixtures toward `--runs`.

### Scalar arguments

Declare 1 to 16 arguments. Optional `min` and `max` are inclusive and default to zero and the type's maximum.

| Type | Maximum |
| --- | --- |
| `u8` | 255 |
| `u16` | 65,535 |
| `u32` | 4,294,967,295 |
| `u64` | 18,446,744,073,709,551,615 |

### Byte sequences

Use a single `Vec<u8>` argument with a required `depth` from 1 to 1024. The value is a flat array of bytes. Its length can be zero through the configured depth.

```json
{"name":"stack","args":[{"type":"Vec<u8>","depth":32}],"smoke":[],"fixtures":[[1,0]]}
```

After editing, run `rf generate`, rebuild the package and run `rf test`. An argument change can make [saved cases](/testing/replay) incompatible.
