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
ulimit -c 0
python3 - "${RF_BAZEL_CACHE:-$HOME/.cache/bazel}" "${RF_JOBS:-4}" "$package" <<'PYTHON'
import json, sys
from pathlib import Path
cache, jobs, package = sys.argv[1:]
path = Path("rf.json")
config = json.loads(path.read_text())
config["build"] = ["bazel", "--output_user_root=" + cache, "--batch", "test",
                   "--lockfile_mode=off", "--define", "checked=off", "--jobs=" + jobs,
                   "--test_output=all", "//" + package + ":demo_test"]
path.write_text(json.dumps(config, indent=2))
PYTHON
ln -s "$workspace/bazel-bin/$package/demo_test_harness" demo_test_harness
ln -s "$workspace/bazel-bin/$package/demo.tests.test-list" test-list
"$rf" "$@"
bash "$root/tests/protocol.sh"

# Negative control in the disposable demo. Restore the source even on failure.
cp src/lib.rt midpoint.original
trap 'cp midpoint.original src/lib.rt' EXIT
sed -i 's/a \/ 2 + b \/ 2 + (a \& b \& 1)/a \/ 2 + b \/ 2/' src/lib.rt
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
"$rf" replay --match average
# The two sites raise the same signal. Only the original site may shrink.
cp src/properties.rt properties.original
trap 'cp properties.original src/properties.rt' EXIT
"$rf" clean --match average
sed -i '/pub fn average/a\    if a >= 100 { panic!("large value"); }\n    if a >= 50 { panic!("other value"); }' src/properties.rt
status=0
"$rf" fuzz --match average --runs 1 || status=$?
[[ $status == 1 ]] || { echo "Expected a confirmed panic" >&2; exit 1; }
python3 - <<'PYTHON'
import json
with open(".rf/failures/average.json") as f:
    record = json.load(f)
panic = record["outcome"]["Panic"]
with open("src/properties.rt") as source:
    [site] = [i for i, line in enumerate(source, 1) if 'panic!("large value")' in line]
if (record["input"] != [100, 0] or panic["signal"] != 4 or
        f"properties.rt:{site}:" not in panic["fingerprint"] or record["state"] != "confirmed"):
    raise SystemExit("Incorrect panic reduction")
PYTHON
cp properties.original src/properties.rt
trap - EXIT
"$rf" replay --match average
