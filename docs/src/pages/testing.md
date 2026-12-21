---
description: Add a unit test and a typed property to a Rattle project.
---

## Writing tests

A unit test checks one example. A property checks a rule over many inputs. Put both in the [starter project](/introduction/getting-started).

### Write a unit test

Add this function to the end of `src/lib.rt`. The midpoint of two ones must be one.

```rust [src/lib.rt]
#[test]
fn midpoint_of_ones() {
    assert_eq!(midpoint(1, 1), 1);
}
```

Rebuild after editing Rattle sources. From `tools/my_demo`, run the following commands.

```bash
bazel test //tools/my_demo:demo_test
rf test --match midpoint_of_ones
```

Rattle requires a test function to take no arguments. The CLI discovers ordinary tests from the plain harness list. Use the upstream launcher for IO tests, ignored tests and expected panics.

### Write a property

The starter already includes a more general check. Adding two bytes can overflow a byte, so the reference calculation widens both operands before adding them.

```rust [src/properties.rt]
pub fn average(a: u8, b: u8) -> Option<bool> {
    Some(super::midpoint(a, b) as u16 == (a as u16 + b as u16) / 2)
}
```

| Return value | Meaning |
| --- | --- |
| `Some(true)` | Accept the case |
| `Some(false)` | Save and confirm a counterexample |
| `None` | Discard the input and try another |

### Generate wrappers

Declare each property in [rf.json](/reference/configuration). The generated test reads arguments, checks bounds and calls the helper. Edit the helper and manifest directly. Regeneration replaces `src/rf_generated.rt`.

```bash
rf generate
bazel test //tools/my_demo:demo_test
rf test
rf fuzz --match average
```

:::tip
`rf test` runs your unit tests and the configured smoke inputs. Use `rf fuzz` to explore additional scalar inputs.
:::
