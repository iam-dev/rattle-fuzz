# A positive triangle area rounds to zero

This is a numerical accuracy regression test for [Triangle::area in shape_report](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/first_programs/shape_report/src/main.rt#L62-L69). The upstream program has fixed demonstration inputs. This test exercises its implementation with other valid triangles by copying the original file from Git and appending only two test module declarations. The upstream checkout's tracked sources stay unchanged.

## Reproduce

Use x86-64 Linux, Bazel 9.3.1, a [bootstrapped Rattle checkout](../../docs/src/pages/introduction/installation.md) at the linked revision and RattleFuzz 0.1.1 on PATH. From the RattleFuzz root run

```bash
export RATTLE_ROOT=/absolute/path/to/rattle
example="$PWD/examples/shape_report"
"$example/run.sh"
```

The expected exit code is 1. Check that the Bazel build passed and rf reported a confirmed property failure. Change to the printed trial directory and run

```bash
rf replay --match positive_area
python3 "$example/verify.py"
```

Replay should exit 1. The Python check should exit 0 when it reproduces the observed boundary. It checks all 61 native harness results and computes reference areas using 70 decimal digits.

## Evidence

With seed 2026 the input shrank from 59 to 52. For k from 0 through 60, the sides are (2^k, 2^k, 1). The test returns failure only for an area equal to zero. A negative result or NaN would produce a distinct rejection that the boundary check treats as unexpected.

For k = 52 the exact perimeter is 2^53 + 1. Binary64 rounds it to 2^53, making the semiperimeter equal to both long sides. Two factors in Heron's formula become zero. Bisecting the unit base gives an independent area of sqrt(2^104 − 1/4) / 2, approximately 2^51.

This is a loss of precision in the example's formula. Its built-in 3–4–5 triangle is unaffected. The [first-programs verdict](https://github.com/anthropics/rattle/tree/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/first_programs) makes no numerical accuracy guarantee. The underlying cancellation problem is well known. Whether this particular instance is new to the authors is unknown.
