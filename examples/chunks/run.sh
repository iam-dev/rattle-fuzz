#!/usr/bin/env bash
set -euo pipefail
example=$(cd "$(dirname "$0")" && pwd)
root=$(realpath "$example/../..")
workspace=$(realpath "${RATTLE_ROOT:-$root/../rattle}/rattle")
[[ $(git -C "$workspace" rev-parse HEAD) == 3237c1496bb7566637d2bacf51c67d8c984d4e56 ]] || { echo "Expected Rattle 3237c1496" >&2; exit 2; }
cd "$workspace"
trial=$(mktemp -d tools/rf_rows_XXXXXXXX)
echo "Trial files remain in $workspace/$trial"
rf=$root/target/release/rf
(
    cd "$trial"
    "$rf" init
    cp "$example/rf.json" .
    cp "$example/properties.rt" src/
    cp -R "$example/proofs" .
    sed -i 's|"//library/std"|"//library/std", "//examples/chunks"|' BUILD.bazel
    "$rf" generate
)
bazel --output_user_root="${RF_BAZEL_CACHE:-$HOME/.cache/bazel}" --batch test \
    --lockfile_mode=off --define checked=off --jobs="${RF_JOBS:-4}" \
    --test_output=errors "//$trial:demo_test"
cd "$trial"
ln -s "$workspace/bazel-bin/$trial/demo_test_harness" demo_test_harness
ln -s "$workspace/bazel-bin/$trial/demo.tests.test-list" test-list
"$rf" fuzz --match rows "$@"
