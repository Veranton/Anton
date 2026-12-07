"""Compile a worker pinned to an ephemeral root and exercise the real signed-pack descriptor path."""
import json
import os
import pathlib
import subprocess
import tempfile
import time

def command(args, **kwargs):
    return subprocess.run(args, check=True, **kwargs)

def make_key(dir_, name):
    key = dir_ / f"{name}.pem"
    command(["openssl", "genpkey", "-algorithm", "RSA", "-pkeyopt", "rsa_keygen_bits:2048", "-out", key],
            stderr=subprocess.DEVNULL)
    public = command(["openssl", "pkey", "-in", key, "-pubout"], capture_output=True).stdout.decode()
    return key, public

def envelope(dir_, key, data):
    payload = dir_ / "payload.json"
    payload.write_text(json.dumps(data), encoding="utf-8")
    return json.loads(command(["python3", "scripts/sign-definition.py", key, payload], capture_output=True).stdout)

with tempfile.TemporaryDirectory() as tmp:
    stage = pathlib.Path(tmp)
    root, pin = make_key(stage, "root")
    release, release_pub = make_key(stage, "release")
    expires = int(time.time()) + 3600
    policy = envelope(stage, root, {"schema":1,"epoch":1,"expires":expires,"min_release":1,"release_keys":[release_pub]})
    rules = {"schema":1,"version":"inert-release-2","rules":[{"id":"test.signed","pattern_hex":"74657374207061636b"}]}
    bundle = envelope(stage, release, {"schema":1,"epoch":1,"sequence":2,"expires":expires,"rules":json.dumps(rules)})
    state = stage / "active.json"
    state.write_text(json.dumps({"high_water":2,"update":{"policy":policy,"release":bundle}}))
    command(["cargo", "build", "--locked", "--no-default-features", "--bin", "anton_worker",
             "--target-dir", stage / "target"], env=dict(os.environ,ANTON_DEFINITION_ROOT_PEM=pin))
    def inspect():
        with state.open("rb") as handle:
            os.dup2(handle.fileno(),3)
            return subprocess.run([stage / "target/debug/anton_worker","--definitions-fd"],
                                  input=b"inert test pack", capture_output=True, pass_fds=(3,))
    good = inspect()
    good.check_returncode()
    finding = json.loads(good.stdout)
    assert finding["evidence"] == ["test.signed"] and finding["definition_version"] == "inert-release-2"
    damaged = json.loads(state.read_text())
    damaged["update"]["release"]["signature"][0] ^= 1
    state.write_text(json.dumps(damaged))
    assert inspect().returncode != 0
