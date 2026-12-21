---
description: Choose input ranges, fixtures and a seed for scalar properties.
---

## Fuzz testing

A fuzz test runs a property with many input tuples. In the native starter, check 10,000 pairs of bytes with a fixed seed.

```bash
rf fuzz --match average -n 10000 -s 42
```

The runner tries configured fixtures first. It then samples uniformly and also picks endpoints and values one step from each endpoint. Starting with 0.1.1, SHA-256 combines the seed and property name to initialize each ChaCha8 stream, so filtering other properties leaves its inputs unchanged.

### Choose fixtures

The first pair below exercises the largest byte values. The second isolates a rounding error without overflowing the sum.

```json [rf.json — property entry]
{
  "name": "average",
  "args": [{"type":"u8"}, {"type":"u8"}],
  "smoke": [2, 4],
  "fixtures": [[255, 255], [1, 1]]
}
```

Smoke inputs run without campaign arguments. Choose one that should always pass.

### Bound an input

Division by zero has no valid quotient. The starter returns `None` when the divisor is zero. To avoid generating zeros altogether, replace the division entry with this one.

```json [rf.json — property entry]
{
  "name": "division",
  "args": [{"type":"u32"}, {"type":"u32", "min":1}],
  "smoke": [42, 7],
  "fixtures": [[42, 7]]
}
```

The old fixture `[1, 0]` lies outside the new range. Remove it when changing the bound.

```bash
rf generate
bazel test //tools/my_demo:demo_test
rf fuzz --match division --max-rejects 0
```

Use bounds when valid inputs form a range. Reserve discards for conditions that depend on several arguments. A host bound cannot discharge a Rattle proof obligation.

### Inspect a run

Add `-v` to see the harness arguments. Use a small run count while debugging.

```bash
rf fuzz --match average -n 3 -s 42 -v
```

When a property fails, [replay the saved input](/testing/replay) before changing the seed.
