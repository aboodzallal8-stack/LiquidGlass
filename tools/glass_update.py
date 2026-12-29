#!/usr/bin/env python3
"""Makes a LiquidGlass update file (see apps/rustcord/src/ui/glass/updates.rs).

    glass_update.py KEYFILE PROGRAM SYSTEM OUTDIR [--from OLD_PROGRAM]

KEYFILE holds the private signing key (64 hex digits): never commit it.
SYSTEM is linux-x86_64 or windows-x86_64. With --from, the file has only what
differs from OLD_PROGRAM and installs over exactly that one. The version is
read out of the source. Needs the zstd program and Python's cryptography."""
import argparse, hashlib, json, pathlib, re, subprocess
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey

a = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
for name in ("key", "program", "system", "out"):
    a.add_argument(name)
a.add_argument("--from", dest="old")
a = a.parse_args()
assert a.system in ("linux-x86_64", "windows-x86_64"), a.system

source = (pathlib.Path(__file__).parent.parent / "apps/rustcord/src/ui/glass/updates.rs").read_text()
version = re.search(r'VERSION: &str = "([^"]+)"', source)[1]
build = int(re.search(r"BUILD: u32 = ([\d_]+)", source)[1].replace("_", ""))
new = pathlib.Path(a.program).read_bytes()
assert f"LiquidGlass {version}".encode() in new or version.encode() in new, "that program isn't this version"
sha = lambda path: hashlib.sha256(pathlib.Path(path).read_bytes()).hexdigest()
old = sha(a.old) if a.old else ""
line = json.dumps({"version": version, "build": build, "system": a.system, "from": old, "sha256": sha(a.program), "size": len(new)}, separators=(",", ":")).encode()
signature = Ed25519PrivateKey.from_private_bytes(bytes.fromhex(pathlib.Path(a.key).read_text().strip())).sign(line).hex()
how = [f"--patch-from={a.old}", "--long=30"] if a.old else []
packed = subprocess.run(["zstd", "-19", "-T0", "-c", "-q", *how, a.program], check=True, capture_output=True).stdout
out = pathlib.Path(a.out) / f"LiquidGlass-{version}-{a.system}{f'-from-{old[:12]}' if old else ''}.glassupdate"
out.write_bytes(signature.encode() + b"\n" + line + b"\n" + packed)
print(out, f"{out.stat().st_size / 1e6:.1f} MB")
