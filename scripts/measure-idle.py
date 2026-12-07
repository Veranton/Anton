"""Measure steady-state CPU and combined RSS of a warmed broker and its resident worker on macOS."""
import json
import os
import pathlib
import signal
import subprocess
import sys
import tempfile
import time

def snapshot(pid):
    rows = subprocess.check_output(["ps", "-axo", "pid=,ppid=,rss=,time="], text=True)
    processes = {}
    for line in rows.splitlines():
        ident, parent, kib, seconds = line.split()
        elapsed = 0.0
        for part in seconds.split(":"):
            elapsed = elapsed * 60 + float(part)
        processes[int(ident)] = (int(parent), int(kib), elapsed)
    child = [n for n, info in processes.items() if info[0] == pid]
    if len(child) != 1:
        raise RuntimeError("expected one idle worker")
    return tuple(sum(processes[n][k] for n in [pid, *child]) for k in [1, 2])

binary = pathlib.Path(sys.argv[1]).resolve(strict=True)
with tempfile.TemporaryDirectory(dir="/tmp", prefix="anton-idle-") as tmp:
    env = dict(os.environ, ANTON_RUNTIME_DIR=tmp, ANTON_SCAN_ROOT=tmp)
    (pathlib.Path(tmp)/"ordinary").write_text("warm-up", encoding="utf-8")
    with subprocess.Popen([binary], env=env) as proc:
        try:
            deadline = time.monotonic() + 10
            while not (pathlib.Path(tmp)/"anton.sock").exists():
                if proc.poll() is not None or time.monotonic() > deadline:
                    raise RuntimeError("broker failed to become ready")
                time.sleep(.05)
            subprocess.run([binary.with_name("anton"), "scan", "ordinary"], env=env, check=True,
                           stdout=subprocess.DEVNULL)
            start = time.monotonic()
            peak_kib, cpu = snapshot(proc.pid)
            while time.monotonic() - start < 600:
                kib, end_cpu = snapshot(proc.pid)
                peak_kib = max(peak_kib, kib)
                time.sleep(5)
            _, end_cpu = snapshot(proc.pid)
            percent = 100 * (end_cpu - cpu) / (time.monotonic() - start)
            print(json.dumps({"interval_s":time.monotonic()-start, "idle_cpu_percent":percent,
                              "peak_idle_mib":peak_kib/1024}), flush=True)
            if percent > .5 or peak_kib > 100*1024:
                raise SystemExit(1)
        finally:
            if proc.poll() is None:
                proc.send_signal(signal.SIGINT)
