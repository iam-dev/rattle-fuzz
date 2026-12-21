#!/usr/bin/env bash
# Compile the Rust-compatible subset of the generated demo with a stand-in dispatcher.
set -euo pipefail
root=$(cd "$(dirname "$0")" && pwd)
if [[ -z ${RF:-} ]]; then
    (cd "$root" && cargo build --target-dir "$root/target" --locked)
    RF="$root/target/debug/rf"
fi
RF=$(realpath "$RF")
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
cd "$tmp"
"$RF" init
cat >test-list <<'LIST'
0000000000000001 demo::rf_generated::average
0000000000000002 demo::rf_generated::division
0000000000000003 demo::rf_generated::stack
LIST
{
    sed '/^#\!\[dialect/d; /^#\[cfg/d; /^mod /d' src/lib.rt
    echo 'mod properties {'
    cat src/properties.rt
    echo '} mod rf_generated {'
    sed 's/^#\[test\]$/pub/' src/rf_generated.rt
    cat <<'RS'
}
fn main() {
    let code = match std::env::args().nth(1).as_deref() {
        Some("0000000000000001") => rf_generated::average(),
        Some("0000000000000002") => rf_generated::division(),
        Some("0000000000000003") => rf_generated::stack(),
        _ => std::process::exit(52),
    };
    std::process::exit(if code == 0 {50} else {51})
}
RS
} >host.rs
rustc --edition 2024 -A unused_comparisons host.rs -o demo_test_harness
bash "$root/tests/protocol.sh"
"$RF" "$@"
