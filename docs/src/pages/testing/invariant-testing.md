---
description: Test a stack across sequences of pushes, pops and clears.
---

## Invariant testing

An invariant is a condition that must hold after every operation. The starter compares a stack's length with an independent counter. It also checks whether popping returned a value.

```bash
rf invariant --match stack -n 256 -s 42
```

### Encode actions

Use a single `Vec<u8>` argument. The helper interprets each byte as an action.

| Byte | Action | Expected size |
| --- | --- | --- |
| 0 | Clear | 0 |
| 1–127 | Push the byte | Previous size plus one |
| 128–255 | Pop | Previous size minus one, stopping at zero |

```json [rf.json — property entry]
{
  "name": "stack",
  "args": [{"type":"Vec<u8>", "depth":32}],
  "smoke": [],
  "fixtures": [[200, 19, 7, 0, 139], []]
}
```

The first fixture pops an empty stack, pushes twice, clears and pops again. The empty fixture checks the initial state. Each sequence runs in a new process. Operations within a sequence share the same stack.

### Find a broken clear

In a disposable copy of the starter, remove `values.clear();` from `src/properties.rt`. Keep `size = 0;` in the model. Rebuild and run the first fixture.

```bash
bazel test //tools/my_demo:demo_test
rf invariant --match stack -n 1
```

The failure needs just a push and a clear. The reducer tries deleting chunks before lowering individual bytes. The expected reduced sequence is `[1, 0]`.

Restore the clear, rebuild and [replay](/testing/replay). A length check cannot detect incorrect ordering. To test that behavior, track the expected values too.
