#!/usr/bin/env bash
set -euo pipefail
example=$(cd "$(dirname "$0")" && pwd)
repo=$(realpath "${RATTLE_ROOT:-$example/../../../rattle}")
cd "$repo/rattle"
test "$(git rev-parse HEAD)" = 3237c1496bb7566637d2bacf51c67d8c984d4e56
workspace=$PWD
trial=$(mktemp -d tools/rf_triangle_XXXXXXXX)
echo "Trial: $workspace/$trial"
(
    cd "$trial"
    rf init
    cp "$example/rf.json" .
    cp "$example/properties.rt" src/
    git show HEAD:rattle/tests/first_programs/shape_report/src/main.rt >src/lib.rt
    printf '\n#[cfg(test)]\nmod properties;\n#[cfg(test)]\nmod rf_generated;\n' >>src/lib.rt
    rf generate
)
bazel --output_user_root="${RF_BAZEL_CACHE:-$HOME/.cache/bazel}" --batch test \
    --lockfile_mode=off --define checked=off --jobs=4 --test_output=errors "//$trial:demo_test"
cd "$trial"
ln -s "$workspace/bazel-bin/$trial/demo_test_harness" demo_test_harness
ln -s "$workspace/bazel-bin/$trial/demo.tests.test-list" test-list
rf fuzz -s 2026 -n 100
