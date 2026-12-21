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
| `harness` | Path to the executable plain harness |
| `list` | Path to the matching compiler-generated test list |
| `properties` | Nonempty list of properties with distinct names |

Relative paths resolve from your working directory. Unknown fields are rejected.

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
