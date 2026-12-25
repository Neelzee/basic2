#!/usr/bin/env bash

set -u
shopt -s nullglob
cd "$(dirname "$0")/.." || { echo "Failed  to cd to .."; exit 1; }


declare -A results
declare -a order
fail=0
for f in ../assets/{basic-examples,valid-examples,traits-and-generics,imports/modules,imports/programs,imports/failing}/*.b2; do
  order+=("$f")
  if  out=$(tree-sitter parse -q "$f" 2>&1); then
    results["$f"]="PASSED"
  else
    results["$f"]="$out"
    fail=$((fail + 1))
  fi
done
# Source - https://stackoverflow.com/a/3113285
# Posted by Dennis Williamson
# Retrieved 2026-12-09, License - CC BY-SA 2.5

for f in "${order[@]}"
do
  if [ "${results[$f]}" = "PASSED" ]; then
    echo "file    : $f"
    echo "results : OK"
  else
    echo "file    : $f"
    printf "results :\n%s\n" "${results[$f]}"
  fi
done

echo "${#order[@]} files, $fail failed"
[ "${#order[@]}" -gt 0 ] || { echo "no .b2 files found (wrong path?)" >&2; exit 2; }
[ "$fail" -eq 0 ]
