---
description: Give a coding assistant a testable property, a reproducible campaign and a clear way to verify a fix.
---

## Prompting

Start with the behavior you want to check. For example, “the midpoint rounds down for every pair of bytes” gives an assistant a rule it can test, including when both inputs are odd.

## Write a reusable prompt

Replace the bracketed fields with details from your project. Include the package path so the assistant runs `rf` beside the right `rf.json`.

```text
Work in [package] using RattleFuzz [rf --version output].
Read rf.json and [source files]. Check that [rule] holds for [input domain].
Use [independent calculation or model] to decide what should happen.
Only change [files]. Keep the generated wrappers untouched by hand.
Build with [command]. Run [rf command with filter, run count and seed].
Report what you ran, the exit code and any counterexample.
If a prerequisite is missing, name it and list the checks still outstanding.
```

## Try a prompt

### Check a rounding property

Use this in the [native starter](/introduction/getting-started). Widening before addition keeps the reference calculation valid even for two values of 255.

```text
In tools/my_demo, inspect average in src/properties.rt and midpoint in src/lib.rt.
Check that the expected value adds two u8 inputs as u16 before dividing
by two. Explain what happens for (1, 1) and (255, 255).
Leave the implementation unchanged. From the workspace root run
bazel test //tools/my_demo:demo_test. If it passes, run
rf fuzz --match average -n 1000 -s 42 from tools/my_demo.
Report any mismatch with the input, expected result and actual result.
```

### Investigate a saved failure

```text
Run rf replay --match average in tools/my_demo before editing.
If no saved case runs, stop and tell me. Otherwise, explain the failure
and propose the smallest change to midpoint. Preserve the reference
calculation and the saved record. After the fix, rebuild with Bazel,
replay the same case and repeat the original seeded campaign.
Report replay and fresh results separately.
```

Review the diff for weakened assertions, narrower input ranges or new discards. A passing run can hide a bug if the test stopped exercising the failing input.

See [Replaying failures](/testing/replay) for a worked example and [Documentation for agents](/introduction/agents) for Markdown sources to include in a prompt.
