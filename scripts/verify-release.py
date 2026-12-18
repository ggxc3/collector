"""Gate publishing on complete packages, tool versions and the embedded trust key."""
import os
from pathlib import Path
import plistlib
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
    mac = "Collector-macOS-arm64.zip"
    update_win = f"Collector_{version}.exe"
    update_mac = f"Collector_{version}_macos_arm64.zip"
    packages = {setup, win, mac, update_win, update_mac}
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
    with zipfile.ZipFile(directory / mac) as full, zipfile.ZipFile(directory / update_mac) as small:
        base = "Collector.app/Contents/"
        for archive in (full, small):
            check(archive.testzip() is None, mac)
            plist = plistlib.loads(archive.read(base + "Info.plist"))
            check(plist["CFBundleShortVersionString"] == version, "Verzia Collectora")
            check(archive.getinfo(base + "MacOS/collector").external_attr >> 16 & 0o111, mac)
        check(not any("/Tools/" in n for n in small.namelist()), update_mac)
        for app, filename, expected in [
            ("100mscript", "100mscript.app/Contents/MacOS/100mscript", measure),
            ("xmltocsv", "XmlToCsv.app/Contents/MacOS/xmltocsv", xml),
        ]:
            prefix = base + f"Resources/Tools/{app}/"
            check(full.read(prefix + "version.txt").decode().strip() == expected, app)
            check(full.getinfo(prefix + filename).external_attr >> 16 & 0o111, filename)
    print(f"Overené vydanie {version}, 100mscript {measure}, XML → CSV {xml}.")


if __name__ == "__main__":
    verify(Path("target/dist"), os.environ["VERSION_OVERRIDE"],
           os.environ["MEASURE_VERSION"], os.environ["XML_VERSION"])
