#!/bin/bash
# Uses the panel at random with several seeds at once: tools/monkey.sh first last times
cd "$(dirname "$0")/../crates/prodigee" || exit 1
OUT=$(mktemp -d)
X=../../$(cargo test -p prodigee --test panel --no-run 2>&1 | grep -oE "target/[^)]*" | tail -1)
for i in $(seq "$1" "$2"); do
  (PRODIGEE_SEED=$i PRODIGEE_CHANCE=${3:-1} timeout 100 "$X" --exact whatever_is_touched_the_panel_goes_on > "$OUT/$i.txt" 2>&1 || echo "seed $i fails: $OUT/$i.txt") &
done
wait
echo "done"
