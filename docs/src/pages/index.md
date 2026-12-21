---
description: Write and run reproducible property tests for Rattle.
---

## RattleFuzz

Test Rattle programs with generated inputs. When a property fails, `rf` saves the case, tries smaller inputs and lets you replay the result after a fix.

```bash
./demo.sh -n 256 -s 42
```

[Get started](/introduction/getting-started) with the portable demo or [install the native toolchain](/introduction/installation).

## Choose a test

| I want to… | Start here |
| --- | --- |
| Check a known example | [Writing tests](/testing) |
| Find rounding errors across integer inputs | [Fuzz testing](/testing/fuzz-testing) |
| Check a stack after every action | [Invariant testing](/testing/invariant-testing) |
| Reproduce a failure after rebuilding | [Replaying failures](/testing/replay) |

## Reference

- [Commands and flags](/reference/rf)
- [Project configuration](/reference/configuration)
- [Harness protocol](/reference/protocol)
- [Prompting](/introduction/prompting)
- [Documentation for agents](/introduction/agents)
