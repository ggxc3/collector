"""Resolve the same two stable releases for both desktop platforms."""
import json
import re
import subprocess

from version import parse


# The original releases predate the GPUI upgrade and the Mac XML package.
# Use the tested rebuilds for those two versions and the release commits thereafter.
STARTERS = {
    "measure": ("100mscript", "0.4.0", "ae278db73b0d5d549a279d2b17ba4eec149a443f"),
    "xml": ("xmltocsv", "0.2.0", "3931e69360676e089f3c0409dffb8ba74ee1a151"),
}


def api(repo, path):
    return json.loads(subprocess.check_output(["gh", "api", f"repos/ggxc3/{repo}/{path}"]))


def resolve(repo, minimum, initial):
    release = api(repo, "releases/latest")
    tag = release["tag_name"]
    version = tag.removeprefix("v")
    if release["draft"] or release["prerelease"] or parse(version) < parse(minimum):
        raise ValueError(f"{repo}: neočakávané vydanie {tag}")
    sha = initial if version == minimum else api(repo, "commits/" + tag)["sha"]
    if not re.fullmatch(r"[a-f0-9]{40}", sha):
        raise ValueError(f"{repo}: neplatný commit")
    return version, sha


if __name__ == "__main__":
    for key, source in STARTERS.items():
        version, sha = resolve(*source)
        print(f"{key}_version={version}")
        print(f"{key}_sha={sha}")
