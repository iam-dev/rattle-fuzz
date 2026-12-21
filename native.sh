#!/usr/bin/env bash
# Run only with a trusted, bootstrapped Rattle checkout.
set -euo pipefail
root=$(cd "$(dirname "$0")" && pwd)
repo=$(realpath "${RATTLE_ROOT:-$root/../rattle}")
expected=3237c1496bb7566637d2bacf51c67d8c984d4e56
[[ $(git -C "$repo" rev-parse HEAD) == "$expected" ]] || { echo "Expected Rattle $expected" >&2; exit 2; }
workspace=$repo/rattle
[[ -x $workspace/build/rattle ]] || { echo "Bootstrap $workspace/build/rattle first" >&2; exit 2; }
(cd "$root" && cargo build --target-dir "$root/target" --locked --release)
rf=$root/target/release/rf
trial=$(mktemp -d "$workspace/tools/rf_trial_XXXXXXXX")
echo "Trial files and failure records remain in $trial"
package=tools/${trial##*/}
cd "$trial"
"$rf" init
build() {
    (cd "$workspace" && bazel --output_user_root="${RF_BAZEL_CACHE:-$HOME/.cache/bazel}" --batch test \
        --lockfile_mode=off --define checked=off --jobs="${RF_JOBS:-4}" \
        --test_output=all "//$package:demo_test")
}
build
ln -s "$workspace/bazel-bin/$package/demo_test_harness" demo_test_harness
ln -s "$workspace/bazel-bin/$package/demo.tests.test-list" test-list
bash "$root/tests/protocol.sh"
"$rf" "$@"

# Negative control in the disposable demo. Restore the source even on failure.
cp src/lib.rt midpoint.original
trap 'cp midpoint.original src/lib.rt' EXIT
sed -i 's/a \/ 2 + b \/ 2 + (a \& b \& 1)/a \/ 2 + b \/ 2/' src/lib.rt
build
status=0
"$rf" fuzz --match average --runs 1 || status=$?
[[ $status == 1 ]] || { echo "Expected a confirmed failure" >&2; exit 1; }
python3 - <<'PY'
import json
with open(".rf/failures/average.json") as f:
    record = json.load(f)
if record["input"] != [1,1] or record["outcome"] != "Fail":
    raise SystemExit("Incorrect reduction")
PY
cp midpoint.original src/lib.rt
trap - EXIT
build
"$rf" replay --match average
