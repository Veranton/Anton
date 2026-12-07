"""Measure diagnostic-pack coverage and matches on signature-verified Mach-O files in /usr/bin."""
import hashlib
import http.client
import json
import os
import pathlib
import shutil
import signal
import socket
import subprocess
import tempfile
import time

class LocalConnection(http.client.HTTPConnection):
    def __init__(self, path):
        super().__init__("localhost", timeout=20)
        self.path = path
    def connect(self):
        self.sock = socket.socket(socket.AF_UNIX)
        self.sock.settimeout(self.timeout)
        self.sock.connect(str(self.path))

with tempfile.TemporaryDirectory(dir="/tmp", prefix="anton-benign-") as tmp:
    stage = pathlib.Path(tmp)
    for name in ["anton_api", "anton_worker"]:
        shutil.copy2(pathlib.Path("target/debug")/name, stage/name)
    subprocess.run(["codesign","--force","--sign","-","--identifier","org.anton.preview.worker",
                    "--entitlements","macos/preview/worker.entitlements",stage/"anton_worker"],check=True)
    root=pathlib.Path("/usr/bin")
    env=dict(os.environ,ANTON_SCAN_ROOT=str(root),ANTON_RUNTIME_DIR=str(stage/"run"),ANTON_MONITOR="0")
    with subprocess.Popen([stage/"anton_api"],env=env) as broker:
        try:
            endpoint=stage/"run/anton.sock"
            deadline=time.monotonic()+10
            while not endpoint.exists():
                if broker.poll() is not None or time.monotonic()>deadline:
                    raise RuntimeError("broker unavailable")
                time.sleep(.05)
            complete,partial,matches,unreadable=0,0,0,0
            corpus=hashlib.sha256()
            for path in sorted(root.iterdir()):
                if path.is_symlink() or not path.is_file():
                    continue
                try:
                    opened = path.open("rb")
                except PermissionError:
                    unreadable += 1
                    continue
                with opened as file:
                    if file.read(4).hex() not in {"cffaedfe","feedfacf","cefaedfe","feedface","cafebabe","cafebabf","bebafeca","bfbafeca"}:
                        continue
                    file.seek(0)
                    digest=hashlib.file_digest(file,"sha256").digest()
                if subprocess.run(["codesign","--verify","--strict",path],capture_output=True).returncode!=0:
                    continue
                corpus.update(path.name.encode()+b"\0"+digest)
                connection=LocalConnection(endpoint)
                try:
                    connection.request("POST","/api/scan/file",json.dumps({"path":path.name}),{"Content-Type":"application/json"})
                    response=connection.getresponse()
                    result=json.load(response)
                    if response.status!=200 or not result.get("complete"):
                        partial+=1
                        print(json.dumps({"incomplete_candidate":path.name,"bytes":path.stat().st_size,"reason":result.get("reason") or result.get("error")}),flush=True)
                    else:
                        complete+=1
                    matches+=int(bool(result.get("evidence")))
                finally:
                    connection.close()
            print(json.dumps({"verified_system_files":complete+partial,"complete":complete,"incomplete":partial,"unreadable_candidates":unreadable,
                              "matching_files":matches,"corpus_sha256":corpus.hexdigest()}),flush=True)
            if not complete or matches:
                raise SystemExit(1)
        finally:
            if broker.poll() is None:
                broker.send_signal(signal.SIGINT)
