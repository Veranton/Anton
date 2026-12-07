"""Native macOS end-to-end qualification. Write five inert files/s for ten minutes and time persisted findings."""
import http.client
import json
import math
import os
import pathlib
import signal
import socket
import subprocess
import sys
import tempfile
import time

def get(endpoint, path):
    with socket.socket(socket.AF_UNIX) as stream:
        stream.settimeout(10)
        stream.connect(str(endpoint))
        stream.sendall(f"GET {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n".encode())
        response = http.client.HTTPResponse(stream)
        response.begin()
        if response.status != 200:
            raise RuntimeError(response.status)
        return json.load(response)

with tempfile.TemporaryDirectory(dir="/tmp", prefix="anton-watch-") as tmp:
    base = pathlib.Path(tmp)
    root, runtime = base/"data", base/"run"
    root.mkdir()
    endpoint = runtime/"anton.sock"
    env = dict(os.environ, ANTON_RUNTIME_DIR=str(runtime), ANTON_SCAN_ROOT=str(root), ANTON_MONITOR="1")
    with subprocess.Popen([pathlib.Path(sys.argv[1]).resolve(strict=True)], env=env) as proc:
        try:
            deadline = time.monotonic()+10
            while not endpoint.exists() or get(endpoint,"/api/status")["monitoring_health"] != "ready":
                if proc.poll() is not None or time.monotonic() > deadline:
                    raise RuntimeError("native monitoring unavailable")
                time.sleep(.05)
            started = time.monotonic()
            written, observed = {}, {}
            def collect():
                for row in get(endpoint,"/api/detections")["detections"]:
                    name = row["path"]
                    if name in written:
                        t = row["timestamp_ms"]/1000
                        observed[name] = min(t,observed.get(name,t))
            for index in range(3000):
                name = f"fixture-{index:04d}"
                when = started + index/5
                time.sleep(max(0,when-time.monotonic()))
                (root/name).write_bytes(b"ANTON::INERT-DIAGNOSTIC-MARKER::1"+bytes(4096))
                written[name]=time.time()
                if index%5==4:
                    collect()
            deadline = time.monotonic()+10
            while len(observed)<len(written) and time.monotonic()<deadline:
                time.sleep(.1)
                collect()
            delays=sorted(max(0,t-written[name]) for name,t in observed.items())
            p95=delays[math.ceil(.95*len(delays))-1] if delays else None
            health=get(endpoint,"/api/status")
            print(json.dumps({"written":len(written),"detected":len(observed),"p95_s":p95,
                              "dropped_events":health["dropped_events"],"health":health["monitoring_health"]}),flush=True)
            if len(delays)!=3000 or p95>2 or health["monitoring_health"]!="ready":
                raise SystemExit(1)
        finally:
            if proc.poll() is None:
                proc.send_signal(signal.SIGINT)
