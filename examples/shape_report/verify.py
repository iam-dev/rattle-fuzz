"""Run from the trial directory printed by run.sh."""
from decimal import Decimal, getcontext
from pathlib import Path
import subprocess

getcontext().prec = 70
name = "demo::rf_generated::positive_area"
test_id, = [line.split()[0] for line in Path("test-list").read_text().splitlines()
            if line.split()[1] == name]
for k in range(61):
    side = Decimal(2) ** k
    # Bisect the unit base and compute the altitude by Pythagoras.
    reference = (side * side - Decimal("0.25")).sqrt() / 2
    run = subprocess.run(["./demo_test_harness", test_id, "rf1", str(k)],
                         capture_output=True, text=True)
    expected = ("pass", 50) if k < 52 else ("fail", 51)
    if (run.stdout.strip(), run.returncode) != ("RF1 positive_area " + expected[0], expected[1]):
        raise SystemExit(f"Unexpected result at k={k}: {run}")
    if k in (51, 52, 60):
        print(f"k={k}: {run.stdout.strip()}, reference area {reference}")
print("All 61 cases checked. First failure at k=52.")
