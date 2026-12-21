# Changelog

## 0.1.1

- A stalled stderr reader no longer blocks timeout handling or cancellation. The bounded writer may drop diagnostics under backpressure.
- Cleanup validates both record directories before deleting files. New projects ignore local records in Git by default.

- Ctrl-C and SIGTERM stop the active harness group. The runner streams stderr and handles descendants that keep output pipes open after the harness exits.
- Replay reports the saved confirmation state. Use `rf clean --all` to include records for retired properties.

- Each property gets a deterministic ChaCha8 stream derived from the seed and property name. Generated cases change from 0.1.0. Fixture order and replay of concrete cases stay independent of this change.
- Protocol errors include the qualified property, input and seed. Private diagnostic records live separately from counterexamples.
- Child output is capped at 1 MiB across stdout and stderr. Timeout and overflow stop the process group. Failed smoke tests show stdout.
- Saved failures track confirmation state. Replay recognizes redundant scalar maxima for new records. Existing 0.1.0 records with unchanged schemas remain readable.
- Use `rf clean` to remove saved failures and diagnostics for configured properties. Use `--match` to narrow the selection.
- Generated wrappers inherit source read and write permissions, skip redundant comparisons and reject reserved identifiers at generation time.
- The minimum Rust version is 1.85. CI runs portable tests on the minimum and stable versions and builds the documentation.
