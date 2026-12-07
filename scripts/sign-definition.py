"""Wrap one exact UTF-8 policy or release payload with an offline RSA-PSS/SHA-256 signature."""
import argparse
import json
import pathlib
import subprocess
import sys

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("private_key", type=pathlib.Path)
parser.add_argument("payload", type=pathlib.Path)
args = parser.parse_args()
data = args.payload.read_bytes()
if len(data) > 512 * 1024:
    parser.error("payload size limit")
payload = data.decode("utf-8")
json.loads(payload)
signature = subprocess.run(["openssl", "dgst", "-sha256", "-sign", str(args.private_key),
                            "-sigopt", "rsa_padding_mode:pss", "-sigopt", "rsa_pss_saltlen:32"],
                           input=data, stdout=subprocess.PIPE, check=True).stdout
json.dump({"payload": payload, "signature": list(signature)}, sys.stdout)
