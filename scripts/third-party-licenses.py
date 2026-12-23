#!/usr/bin/env python3
"""Writes the license texts of everything built into the app to target/THIRD-PARTY.txt."""
import json
import re
import shutil
import subprocess
from pathlib import Path

root = Path(__file__).resolve().parent.parent
desktop = root / "apps/desktop"
C_SOURCES = {"openssl-src": "openssl", "sqlcipher-src": "sqlcipher"}
LICENSE = re.compile(r"(licen[sc]e|copying|notice|copyright)", re.I)


def output(*command, cwd=root):
    # On Windows npm is a script that only its full name starts.
    command = [shutil.which(command[0]), *command[1:]]
    return subprocess.run(command, cwd=cwd, check=True, capture_output=True, encoding="utf-8").stdout


def license_files(folder):
    return [f for f in sorted(folder.iterdir()) if f.is_file() and LICENSE.match(f.name) and f.suffix != ".rs"]


host = re.search(r"^host: (.+)$", output("rustc", "-vV"), re.M)[1]
metadata = json.loads(output("cargo", "metadata", "--format-version=1", "--locked", f"--filter-platform={host}"))
parts = []
for p in metadata["packages"]:
    if p["source"] is None:
        continue
    folder = Path(p["manifest_path"]).parent
    files = license_files(folder)
    # C libraries that these crates compile in.
    if p["name"] in C_SOURCES:
        files += license_files(folder / C_SOURCES[p["name"]])
    parts.append((f"{p['name']} {p['version']}", p["license"], files))
for folder in output("npm", "ls", "--omit=dev", "--all", "--parseable", cwd=desktop).splitlines()[1:]:
    package = json.loads((Path(folder) / "package.json").read_text(encoding="utf-8"))
    parts.append((f"{package['name']} {package['version']}", package.get("license"), license_files(Path(folder))))

target = root / "target/THIRD-PARTY.txt"
target.parent.mkdir(exist_ok=True)
with target.open("w", encoding="utf-8") as out:
    for name, license, files in sorted(parts):
        out.write(f"{'=' * 78}\n{name}\nLicense: {license or 'see below'}\n\n")
        for f in files:
            out.write(f.read_text(encoding="utf-8", errors="replace").strip() + "\n\n")
print(f"{target}: {len(parts)} packages, {sum(not f for _, _, f in parts)} without their own text")
