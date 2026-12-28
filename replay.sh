#!/bin/bash
# Repeats the replay of #3557. Dry runs only: no test starts and nothing is built.
# replay.sh <clone> <planner of main> <planner of this PR> <out folder>
#   <planner>: `cargo build -p xtask` at the commit in README.md, then the binary target/debug/xtask.
#   <clone>:   a clean worktree of NeoTech/Camcraft that has the commits of cases.txt. It is switched to each head.
W=$1; OLD=$2; NEW=$3; R=$4; D=$(cd "$(dirname "$0")" && pwd)
mkdir -p "$R" && R=$(cd "$R" && pwd) && cd "$W" || exit 1
while read -r name head base; do
  git switch -q --detach "$head" </dev/null || { echo "$name: no commit $head"; continue; }
  for k in old new wide; do
    b=$NEW; f=; [ $k = old ] && b=$OLD; [ $k = wide ] && f=--wide
    CARGO_MANIFEST_DIR=$W/xtask "$b" gate quick $f --base "$base" --dry-run </dev/null > "$R/$name.$k" 2>&1
    echo "rc $?" >> "$R/$name.$k"
    echo "$name $k steps=$(grep -cE '^  ok +0s  .*dry run$' "$R/$name.$k")"
  done
done < "$D/cases.txt"
