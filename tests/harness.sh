#!/bin/bash
set -eu

case "$1" in
  0000000000000001|0000000000000004) name=average;;
  0000000000000002) name=division;;
  0000000000000003) name=stack;;
  *) exit 52;;
esac
if [[ ${2:-} == rf-check ]]; then
    pattern='println!\("(RF1 [a-z]+ [a-f0-9]{64})"'
    while read -r line; do
        if [[ $line =~ $pattern && ${BASH_REMATCH[1]} == "RF1 $name "* ]]; then
            echo "${BASH_REMATCH[1]}"
            exit 50
        fi
    done <built.rt
    exit 51
fi
echo "$*" >>calls
if [ "$#" = 1 ]; then exit 50; fi
[ "$2" = rf1 ] || exit 51
shift 2
outcome=pass
case "$(cat mode)" in
  missing) exit 50;;
  duplicate) echo "RF1 $name pass";;
  wrong) echo "RF1 other pass"; exit 50;;
  status) exit 51;;
  timeout) exec sleep 3;;
  signal) kill -TERM $$;;
  unstable) echo ok >mode; outcome=fail;;
  reject) outcome=reject;;
  buggy)
    if [[ $name == average ]] && (( $1 % 2 && $2 % 2 )); then outcome=fail; fi
    if [[ $name == stack ]]; then
      n=0
      for x; do
        if (( x == 0 && n > 0 )); then outcome=fail; break
        elif (( x > 0 && x < 128 )); then n=$((n+1))
        elif (( x >= 128 && n > 0 )); then n=$((n-1)); fi
      done
    fi;;
esac
if [[ $name == division && $2 == 0 ]]; then outcome=reject; fi
echo "RF1 $name $outcome"
if [[ $outcome == fail ]]; then exit 51; fi
exit 50
