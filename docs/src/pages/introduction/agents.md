---
description: Retrieve RattleFuzz guides as Markdown and select the right reference for a testing task.
---

## Documentation for agents

If you have a RattleFuzz checkout, read the files under `docs/src/pages/` at the revision you are testing. The published guides track `main` and may describe a newer CLI. Check `rf --version` and the relevant command’s `--help` before running examples.

## Choose a source

| Need | Source |
| --- | --- |
| Find a guide by title and description | [Compact index](https://iam-dev.github.io/rattle-fuzz/llms.txt) |
| Look up a single command | [CLI reference in Markdown](https://iam-dev.github.io/rattle-fuzz/reference/rf.md) |
| Read across guides offline | [Full documentation](https://iam-dev.github.io/rattle-fuzz/llms-full.txt) |

For a single page, remove the trailing slash from its URL and append `.md`. Use `index.md` for the home page.

```bash
base=https://iam-dev.github.io/rattle-fuzz
curl -fsSL "$base/llms.txt"
curl -fsSL "$base/testing/replay.md"
```

## Find the right guide

Use these paths relative to `$base/` or the local `docs/src/pages/` directory.

| Task | Markdown path |
| --- | --- |
| Build the starter and connect the harness | `introduction/getting-started.md` |
| Write a unit test or register a property | `testing.md` |
| Choose integer bounds and handle discards | `testing/fuzz-testing.md` |
| Model a sequence of state changes | `testing/invariant-testing.md` |
| Reproduce a counterexample after a rebuild | `testing/replay.md` |
| Validate rf.json | `reference/configuration.md` |
| Diagnose an RF1 acknowledgment error | `reference/protocol.md` |

## Verify a result

For a report such as “average passes after my fix,” read the replay guide and check the package’s manifest. Run only trusted harnesses. Rebuild after source changes and run `rf replay --match average` from the package directory.

Check that replay actually ran a saved case. An empty replay also exits successfully. Record the CLI version, command, seed, exit code and whether you used the portable demo or a native build. The portable demo does not verify Rattle proofs.

Keep saved inputs and diagnostics in `.rf/` private unless the project owner approves sharing them. See [Prompting](/introduction/prompting) for example tasks.
