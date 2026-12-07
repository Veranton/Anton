"""Compare two compiled regression-test binaries on this host with the same 10k-file fixture."""
import json
import platform
import re
import statistics
import subprocess
import sys

baseline, candidate = sys.argv[1:]
times = {baseline: [], candidate: []}
for round_number in range(7):
    for binary in ([baseline, candidate] if round_number % 2 == 0 else [candidate, baseline]):
        run = subprocess.run([binary, "--ignored", "--exact", "scan_ten_thousand_files", "--nocapture"],
                             capture_output=True, text=True, check=True)
        match = re.search(r"scan: files=10000 elapsed_ms=(\d+)", run.stdout)
        if match is None:
            raise RuntimeError("workload did not scan 10,000 files")
        times[binary].append(int(match[1]))
ratio = statistics.median(times[candidate]) / statistics.median(times[baseline])
print(json.dumps({"host": platform.platform(), "baseline_ms": times[baseline],
                  "candidate_ms": times[candidate], "ratio": ratio, "limit": 1.2}))
sys.exit(ratio > 1.2)
