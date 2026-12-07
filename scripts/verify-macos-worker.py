"""Exercise the installed worker under its actual entitlements on macOS."""
import pathlib
import socket
import subprocess
import sys
import tempfile

worker = pathlib.Path(sys.argv[1]).resolve(strict=True)
with tempfile.TemporaryDirectory() as tmp, socket.socket() as listener:
    fixture = pathlib.Path(tmp) / "broker-private"
    fixture.write_bytes(b"non-sensitive sandbox probe")
    listener.bind(("127.0.0.1", 0))
    listener.listen(1)
    endpoint = f"127.0.0.1:{listener.getsockname()[1]}"
    subprocess.run([worker, "--verify-sandbox", fixture, fixture, endpoint], check=True, timeout=10)

# Exercise the same signed binary that passed the denial probes.
import io
import json
import zipfile
with io.BytesIO() as buffer:
    with zipfile.ZipFile(buffer, "w", zipfile.ZIP_DEFLATED) as archive:
        archive.writestr("nested/file", b"Anton harmless diagnostic fixture v1\n")
    output = subprocess.run([worker, "--test-diagnostics"], input=buffer.getvalue(), capture_output=True, check=True, timeout=10)
    result = json.loads(output.stdout)
    assert result["complete"] and result["evidence"] == ["anton.diagnostic.sha256.v1"], result

with pathlib.Path("/usr/bin/true").open("rb") as executable:
    output = subprocess.run([worker, "--test-diagnostics"], stdin=executable, capture_output=True, check=True, timeout=10)
    assert json.loads(output.stdout)["complete"]
output = subprocess.run([worker, "--test-diagnostics"], input=bytes.fromhex("cffaedfe"), capture_output=True, check=True, timeout=10)
assert json.loads(output.stdout)["reason"] == "macho_invalid"

# Verify the installed sandbox accepts broker-provided handles across successive scans.
import array
import struct
left,right=socket.socketpair()
with left,right:
    process = subprocess.Popen([worker, "--test-diagnostics", "--session"], stdin=right,
                               stdout=subprocess.DEVNULL)
    right.close()
    try:
        left.settimeout(10)
        with left.makefile("rb") as stream:
            for data in (b"ordinary", b"Anton harmless diagnostic fixture v1\n"):
                with tempfile.TemporaryFile() as fixture:
                    fixture.write(data)
                    fixture.seek(0)
                    left.sendmsg([b"F"], [(socket.SOL_SOCKET, socket.SCM_RIGHTS, array.array("i", [fixture.fileno()]))])
                    length = struct.unpack(">I", stream.read(4))[0]
                    assert length <= 32768
                    finding = json.loads(stream.read(length))
                    assert finding["bytes_inspected"] == len(data)
                    assert bool(finding["evidence"]) == (data != b"ordinary")
    finally:
        left.close()
        process.wait(timeout=10)
        assert process.returncode == 0
