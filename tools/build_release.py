"""Build the release binary of Pierzu and put it in dist/<version>/ with its SHA-256 checksum and the changelog.

Usage, from any folder:

    python tools/build_release.py            # cargo builds with its default number of jobs
    python tools/build_release.py --jobs 2   # fewer parallel jobs, less memory

The version comes from [workspace.package] in Cargo.toml. The script stops when dist/<version>/ already exists, so
it never replaces a build. It does not tag, push or install anything.
"""

import argparse
import hashlib
import shutil
import subprocess
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BINARY = "pierzu.exe" if sys.platform == "win32" else "pierzu"


def workspace_version() -> str:
    with open(ROOT / "Cargo.toml", "rb") as manifest:
        return tomllib.load(manifest)["workspace"]["package"]["version"]


def build(jobs: int | None) -> Path:
    command = ["cargo", "build", "--release", "--locked", "-p", "pierzu-cli"]
    if jobs is not None:
        command += ["--jobs", str(jobs)]
    subprocess.run(command, cwd=ROOT, check=True)
    return ROOT / "target" / "release" / BINARY


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with open(path, "rb") as file:
        for block in iter(lambda: file.read(1 << 20), b""):
            digest.update(block)
    return digest.hexdigest()


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--jobs", type=int, help="the number of parallel jobs that cargo uses")
    arguments = parser.parse_args()

    version = workspace_version()
    folder = ROOT / "dist" / version
    if folder.exists():
        print(f"{folder} exists already; delete it or change the version first", file=sys.stderr)
        return 1
    binary = build(arguments.jobs)
    folder.mkdir(parents=True)
    shutil.copy2(binary, folder / BINARY)
    # The format of sha256sum, so that `sha256sum -c` checks it.
    (folder / f"{BINARY}.sha256").write_text(f"{sha256(folder / BINARY)}  {BINARY}\n", encoding="utf-8")
    shutil.copy2(ROOT / "CHANGELOG.md", folder / "CHANGELOG.md")
    print(f"pierzu {version}: {folder}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
