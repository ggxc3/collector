"""Check all Windows packages, tool versions and signatures before publishing."""
import os
from pathlib import Path
import re
import subprocess
import tempfile
import zipfile

from version import parse


def verify_signatures(directory, files):
    catalog = Path("src/catalog.rs").read_text(encoding="utf-8")
    keys = re.findall(r'key: Some\("([0-9a-f]{64})"\.into\(\)\)', catalog)
    if len(keys) != 1:
        raise ValueError("Chýba jednoznačný podpisový kľúč Collectora")
    with tempfile.TemporaryDirectory() as tmp:
        public = Path(tmp) / "public.der"
        public.write_bytes(bytes.fromhex("302a300506032b6570032100" + keys[0]))
        for name in sorted(files):
            digest = Path(tmp) / "digest"
            digest.write_bytes(subprocess.check_output(["shasum", "-a", "256", name], cwd=directory))
            subprocess.run(
                ["openssl", "pkeyutl", "-verify", "-rawin", "-pubin", "-keyform", "DER",
                 "-inkey", public, "-sigfile", directory / (name + ".sig"), "-in", digest],
                check=True,
            )


def check(condition, message):
    if not condition:
        raise ValueError(message)


def verify(directory, version, measure, xml):
    for value in (version, measure, xml):
        parse(value)
    setup = "Collector-Setup.exe"
    win = "Collector-Windows-x64.zip"
    update_win = f"Collector_{version}.exe"
    packages = {setup, win, update_win}
    required = packages | {name + ".sig" for name in packages}
    check({f.name for f in directory.iterdir()} == required, "Neúplné alebo neočakávané súbory")
    verify_signatures(directory, packages)
    with (directory / setup).open("rb") as installer:
        check(installer.read(2) == b"MZ", "Chýba inštalátor")
    with zipfile.ZipFile(directory / win) as archive:
        check(archive.testzip() is None, win)
        check(archive.read("Collector.exe") == (directory / update_win).read_bytes(), update_win)
        for app, filename, expected in [
            ("100mscript", "100mscript.exe", measure),
            ("xmltocsv", "xmltocsv.exe", xml),
        ]:
            base = f"Tools/{app}/"
            check(archive.read(base + "version.txt").decode().strip() == expected, app)
            check(archive.read(base + filename).startswith(b"MZ"), filename)
        for folder in ("filters", "filtre_5G"):
            check(any(n.startswith(f"Tools/100mscript/{folder}/") for n in archive.namelist()), folder)
    print(f"Overené vydanie {version}, 100mscript {measure}, XML → CSV {xml}.")


if __name__ == "__main__":
    verify(Path("target/dist"), os.environ["VERSION_OVERRIDE"],
           os.environ["MEASURE_VERSION"], os.environ["XML_VERSION"])
