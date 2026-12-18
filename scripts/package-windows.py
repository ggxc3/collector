"""Build a portable ZIP from the release binaries and only the stock filters."""
from pathlib import Path
import struct
import sys
import tomllib
import zipfile


ROOT = Path(__file__).resolve().parents[1]


def version(repo):
    with (repo / "Cargo.toml").open("rb") as f:
        manifest = tomllib.load(f)
    return manifest.get("workspace", manifest)["package"]["version"]


def executable(archive, name, destination):
    path = ROOT / "target/release" / name
    with path.open("rb") as f:
        if f.read(2) != b"MZ":
            raise ValueError(f"{name} nie je program pre Windows")
        f.seek(60)
        f.seek(struct.unpack("<I", f.read(4))[0])
        if f.read(6) != b"PE\0\0\x64\x86":
            raise ValueError(f"{name} nie je program pre Windows x64")
    archive.write(path, destination)


def package(repos):
    with (ROOT / "apps.toml").open("rb") as f:
        catalog = {item["id"]: item for item in tomllib.load(f)["app"]}
    dist = ROOT / "target/dist"
    dist.mkdir(exist_ok=True, parents=True)
    output = dist / f"Collector_{version(ROOT)}_windows_x64.zip"
    with zipfile.ZipFile(output, "w", zipfile.ZIP_DEFLATED) as archive:
        executable(archive, "collector.exe", "Collector.exe")
        for repo in repos:
            app = catalog[repo.name]
            binary = app.get("windows", {}).get("bin", repo.name + ".exe")
            directory = f"Tools/{repo.name}"
            executable(archive, Path(binary).name, f"{directory}/{binary}")
            archive.writestr(f"{directory}/version.txt", version(repo) + "\n")
            if repo.name == "100mscript":
                for folder in ("filters", "filtre_5G"):
                    files = sorted((repo / folder).glob("Filter_pre_231-*.txt"))
                    if not files:
                        raise ValueError(f"Chýbajú filtre v {folder}")
                    for path in files:
                        archive.write(path, f"{directory}/{folder}/{path.name}")
    with zipfile.ZipFile(output) as archive:
        failed = archive.testzip()
        if failed:
            raise ValueError(f"Poškodený súbor {failed}")
    print(output)


if __name__ == "__main__":
    package([Path(arg).resolve() for arg in sys.argv[1:]])
