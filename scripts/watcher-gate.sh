#!/bin/sh
# Run from the repository root on the native host. Each invocation starts a new gate.
set -eu
log=$(mktemp -d "${TMPDIR:-/tmp}/anton-gate.XXXXXXXX")
echo "Watcher qualification evidence: $log"
if [ -n "${GITHUB_OUTPUT:-}" ]; then
  echo "evidence=$log" >> "$GITHUB_OUTPUT"
fi
git rev-parse HEAD > "$log/revision"
git diff --binary HEAD > "$log/worktree.patch"
uname -a > "$log/host"
cargo test --locked --no-default-features --no-run --lib --test regressions --message-format=json > "$log/build.json"
binary() {
  python3 -c 'import json,sys
for line in open(sys.argv[1]):
    item=json.loads(line)
    if item.get("executable") and sys.argv[2] in item["target"]["kind"]:
        print(item["executable"])
        break' "$log/build.json" "$1"
}
library=$(binary lib)
integration=$(binary test)
shasum -a 256 "$library" "$integration" > "$log/binaries"
check() {
  # GitHub Actions rejects colons in artifact filenames.
  filename=$(printf '%s' "$2" | tr ':' '_')
  test_log="$log/$round-$filename"
  "$1" "$2" --exact > "$test_log" 2>&1
  grep -q '1 passed; 0 failed' "$test_log"
}
for round in $(seq 1 100); do
  check "$library" demo::tests::repeated_demo_cycles_stop_children_and_restore_nested_files
  check "$integration" watcher_obeys_monitoring_pause_retains_canaries_without_ai_and_stops
  check "$integration" diagnostic_owns_its_watcher_and_preserves_parent_files
  echo "Passed round $round" >> "$log/rounds"
done
