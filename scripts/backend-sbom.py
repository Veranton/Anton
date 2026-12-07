"""Produce a CycloneDX inventory of normal and build dependencies for this native backend build."""
import datetime
import json
import subprocess
import uuid

host = next(line.split(": ", 1)[1] for line in subprocess.check_output(["rustc", "-vV"], text=True).splitlines()
            if line.startswith("host: "))
meta = json.loads(subprocess.check_output(["cargo", "metadata", "--locked", "--format-version", "1",
                                          "--filter-platform", host, "--no-default-features", "--features", "sandboxed-archives"]))
packages = {p["id"]: p for p in meta["packages"]}
nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
root = meta["resolve"]["root"]
pending = [root]
components = {}
edges = []
while pending:
    current = pending.pop()
    if current in components:
        continue
    p = packages[current]
    ref = f'{p["name"]}@{p["version"]}'
    component = {"type": "application" if current == root else "library", "name": p["name"],
                 "version": p["version"], "bom-ref": ref}
    if p["source"] and p["source"].startswith("registry+"):
        component["purl"] = f'pkg:cargo/{p["name"]}@{p["version"]}'
    if p["license"]:
        component["licenses"] = [{"expression": p["license"]}]
    components[current] = component
    children = [d["pkg"] for d in nodes[current]["deps"] if any(k["kind"] != "dev" for k in d["dep_kinds"])]
    edges.append({"ref": ref, "dependsOn": sorted({packages[c]["name"] + "@" + packages[c]["version"] for c in children})})
    pending.extend(children)
print(json.dumps({"bomFormat": "CycloneDX", "specVersion": "1.5", "version": 1,
                  "serialNumber": "urn:uuid:" + str(uuid.uuid4()),
                  "metadata": {"timestamp": datetime.datetime.now(datetime.timezone.utc).isoformat(),
                               "component": components.pop(root)},
                  "components": sorted(components.values(), key=lambda c: c["bom-ref"]),
                  "dependencies": edges}, indent=2))
