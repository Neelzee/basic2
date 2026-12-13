#!/usr/bin/env bash
set -u
shopt -s nullglob
cd "$(dirname "$0")/.." || { echo "Failed  to cd to .."; exit 1; }
grep -rhoE 'pub const [A-Z_]+_KW: &'\''static str = "([^"\\]|\\.)*"' ../common/src/consts | sed -E 's/pub const (.*): &'\''static str = "(.*)"/export const \1 = "\2";/' > keywords.js
