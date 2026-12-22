# Changelog

## 0.1.2 (unreleased)

- An optional `build` argument array in `rf.json` runs once before discovery. Build logs go to stderr. Build failures stop the run. Without a command, rf warns about source freshness.
- Shrink a repeatable panic only when its signal and fingerprint match. Retain the original for timeouts and unrecognized signals. Replay shows both locations when a panic moves. Legacy signal records still replay.
- Skip unstable shrink candidates and report the last confirmed input when reduction stops early.

- **Upgrade** — Run `rf generate` and rebuild the harness and test list. Old wrappers lack the new `rf-check` probe. Existing seeds and compatible saved cases still work.
- The default discard allowance is now the larger of 256 and the requested runs per property. Explicit limits including zero still win.
- Scalar reduction tries boundary values and bisects the remaining interval. Each improvement is confirmed before it replaces the saved input. A protocol error during reduction leaves the confirmed failure visible and exits 1.
- Verbose campaigns show property stdout. A partial print no longer merges with the RF1 line. Empty replay reports that no saved cases were found.
- SIGHUP stops the harness group and exits 129. A closed stdout pipe no longer panics.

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
