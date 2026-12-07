#!/bin/sh
set -eu
stage=$(mktemp -d)
echo "Benchmark artifacts: $stage"
# Build the checked-in predecessor from Git, without switching the user's checkout.
git archive HEAD | tar -x -C "$stage"
build_test() {
  cargo test --offline --locked --no-default-features --release --manifest-path "$1/Cargo.toml" \
    --target-dir "$stage/target" --test regressions --no-run --message-format=json > "$2.json"
  python3 - "$2.json" "$2" <<'PY'
import json, shutil, sys
for line in open(sys.argv[1]):
    record = json.loads(line)
    if record.get("executable") and record["target"]["name"] == "regressions":
        shutil.copy2(record["executable"],sys.argv[2])
        break
else:
    raise RuntimeError("missing regression binary")
PY
}
build_test "$stage" "$stage/baseline"
build_test "$PWD" "$stage/candidate"
python3 scripts/benchmark-tree.py "$stage/baseline" "$stage/candidate"
