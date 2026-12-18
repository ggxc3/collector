"""Set and print one tested release version across all build runners."""
import os
from pathlib import Path
import re


def parse(value):
    if not re.fullmatch(r"(?:0|[1-9][0-9]*)(?:\.(?:0|[1-9][0-9]*)){2}", value):
        raise ValueError("Očakávam verziu X.Y.Z")
    numbers = list(map(int, value.split(".")))
    if max(numbers) > 65535:
        raise ValueError("Verzia sa nezmestí do metadát Windows")
    return numbers


def bump(mode, override):
    manifest = Path("Cargo.toml")
    lock = Path("Cargo.lock")
    text = manifest.read_text(encoding="utf-8")
    before = re.search(r'^version = "([^"]+)"$', text, flags=re.M)
    old = before[1]
    numbers = parse(old)
    if override.strip():
        numbers = parse(override.strip())
    else:
        pos = ["major", "minor", "patch"].index(mode)
        numbers[pos] += 1
        numbers[pos+1:] = [0] * (2-pos)
    version = ".".join(map(str, numbers))
    if parse(version) <= parse(old):
        raise ValueError("Nová verzia musí byť vyššia ako aktuálna")
    locked = lock.read_text(encoding="utf-8")
    for package in ["collector"]:
        key = f'[[package]]\nname = "{package}"\nversion = '
        entry = key + f'"{old}"'
        if locked.count(entry) != 1:
            raise ValueError("Cargo.toml a Cargo.lock sa nezhodujú")
        locked = locked.replace(entry, key + f'"{version}"')
    manifest.write_bytes((text[:before.start(1)] + version + text[before.end(1):]).encode())
    lock.write_bytes(locked.encode())
    print(version)


if __name__ == "__main__":
    bump(os.environ.get("BUMP", "patch"), os.environ.get("VERSION_OVERRIDE", ""))
