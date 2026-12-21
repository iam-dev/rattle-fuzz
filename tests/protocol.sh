#!/usr/bin/env bash
# Shared by the portable demo and the native trial.
set -euo pipefail
id() { awk -v name="demo::rf_generated::$1" '$2 == name {print $1}' test-list; }
check() {
    local expected=$1 reply=$2 name=$3 status=0 actual
    shift 3
    actual=$(./demo_test_harness "$(id "$name")" "$@") || status=$?
    if [[ $status != "$expected" || $actual != "$reply" ]]; then
        echo "$name: unexpected status $status or reply '$actual'" >&2
        exit 1
    fi
}
check 50 $'\nRF1 division reject' division rf1 7 0
check 50 $'\nRF1 stack pass' stack rf1
check 51 '' average RF1 1 1
check 51 '' average rf1 1
check 51 '' average rf1 1 2 3
check 51 '' average rf1 256 0
check 51 '' average rf1 xyz 1
check 51 '' stack rf1 {1..33}
