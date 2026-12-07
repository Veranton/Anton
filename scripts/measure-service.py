"""Measure the real broker + worker path using 10,000 distinct 4 KiB files per pass."""
import hashlib
import http.client
import json
import os
import pathlib
import signal
import socket
import subprocess
import sys
import tempfile
import threading
import time

class LocalHTTP(http.client.HTTPConnection):
    def __init__(self, endpoint):
        super().__init__("localhost", timeout=16)
        self.endpoint = str(endpoint)

    def connect(self):
        self.sock = socket.socket(socket.AF_UNIX)
        self.sock.settimeout(self.timeout)
        self.sock.connect(self.endpoint)

def scan(endpoint, name):
    conn = LocalHTTP(endpoint)
    try:
        conn.request("POST", "/api/scan/file", json.dumps({"path": name}), {"Content-Type": "application/json"})
        response = conn.getresponse()
        result = json.load(response)
        if response.status != 200 or result["bytes_inspected"] != 4096 or not result["complete"]:
            raise RuntimeError(result)
    finally:
        conn.close()

with tempfile.TemporaryDirectory(dir="/tmp", prefix="anton-speed-") as tmp:
    base = pathlib.Path(tmp)
    root = base / "data"
    root.mkdir()
    names = [f"sample-{i:05d}" for i in range(10000)]
    for name in names:
        (root / name).write_bytes(hashlib.sha256(name.encode()).digest() * 128)
    runtime = base / "run"
    env = dict(os.environ, ANTON_SCAN_ROOT=str(root), ANTON_RUNTIME_DIR=str(runtime))
    with subprocess.Popen([pathlib.Path(sys.argv[1]).resolve(strict=True)], env=env) as proc:
        try:
            endpoint = runtime / "anton.sock"
            deadline = time.monotonic()+5
            while not endpoint.exists():
                if proc.poll() is not None or time.monotonic() > deadline:
                    raise RuntimeError("broker unavailable")
                time.sleep(.02)
            peak = []
            stopped = threading.Event()
            def sample():
                while not stopped.is_set():
                    listing = subprocess.check_output(["ps","-axo","pid=,ppid=,rss="],text=True)
                    rows = [tuple(map(int,line.split())) for line in listing.splitlines()]
                    peak.append(sum(rss for pid,parent,rss in rows if pid==proc.pid or parent==proc.pid))
                    stopped.wait(.1)
            sampler = threading.Thread(target=sample, daemon=True)
            sampler.start()
            times = []
            for label in ["first_pass", "warm"]:
                start = time.monotonic()
                for name in names:
                    scan(endpoint, name)
                times.append(time.monotonic()-start)
                print(json.dumps({"mode":label, "seconds":times[-1], "files":len(names)}), flush=True)
            # File creation warms the OS cache. A failing first pass already rules out qualification.
            stopped.set()
            sampler.join()
            if not peak:
                raise RuntimeError("no memory samples")
            print(json.dumps({"peak_combined_mib":max(peak)/1024,"samples":len(peak)}),flush=True)
            sys.exit(times[0] > 20 or times[1] > 10 or max(peak)>256*1024)
        finally:
            if proc.poll() is None:
                proc.send_signal(signal.SIGINT)
