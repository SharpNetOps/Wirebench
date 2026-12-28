"""Build a portable x64 release from locked Cargo projects. Requires Python 3.11+."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tomllib
from zipfile import ZIP_DEFLATED, ZipFile

ROOT = Path(__file__).resolve().parents[1]
LAB = ROOT / "labs" / "esp32c3-test"
DIST = ROOT / "dist"
ESPFLASH = "4.7.0"
ESP_TARGET = "riscv32imc-unknown-none-elf"


def package(manifest):
    return tomllib.loads(manifest.read_text(encoding="utf-8"))["package"]


def espflash_source():
    home = Path(os.environ.get("CARGO_HOME", Path.home() / ".cargo"))
    sources = home / "registry" / "src"
    pattern = f"index.crates.io-*/espflash-{ESPFLASH}/Cargo.toml"
    if not list(sources.glob(pattern)):
        subprocess.run(["cargo", "info", f"espflash@{ESPFLASH}"], cwd=ROOT, check=True)
    return next(sources.glob(pattern)).parent


def build(project, target, binary, target_dir, manifests, *flags):
    # Cargo reads target-specific .cargo/config.toml from its working directory.
    # Remap both native and POSIX path forms so local home directories do not leak.
    remap = []
    seen = set()
    for base, label in (
        (Path.home().resolve(), "home"),
        (ROOT.resolve(), "wirebench"),
        (project.resolve(), f"source/{binary}"),
    ):
        for variant in (str(base), base.as_posix()):
            if variant not in seen:
                seen.add(variant)
                remap.append(f"--remap-path-prefix={variant}={label}")
    cmd = [
        "cargo", "build", "--release", "--locked", "--target", target,
        "--config", f"target.{target}.rustflags={json.dumps(remap, ensure_ascii=False)}",
        "--target-dir", str(target_dir), "--bin", binary,
        "--message-format=json-render-diagnostics", *flags,
    ]
    output = subprocess.check_output(cmd, cwd=project)
    executable = None
    for line in output.splitlines():
        msg = json.loads(line)
        if msg["reason"] != "compiler-artifact":
            continue
        manifests.add(Path(msg["manifest_path"]))
        if msg["target"]["name"] == binary and msg.get("executable"):
            executable = Path(msg["executable"])
    if not executable or not executable.is_file():
        raise RuntimeError(f"Cargo did not produce {binary}")
    verify_no_home_leak(executable)
    return executable


def verify_no_home_leak(artifact):
    data = artifact.read_bytes().lower()
    home = Path.home().resolve()
    for variant in (str(home), home.as_posix()):
        needle = variant.lower().encode("utf-8")
        if needle and needle in data:
            raise RuntimeError(f"Home directory path leaked into {artifact.name}")


def notices(manifests):
    lines = ["Wirebench third-party notices", "",
             "The following packages were used to build the desktop tools and firmware.",
             "Unmodified source archives are available at the URLs listed below.", ""]
    for manifest in sorted(manifests, key=lambda p: p.parent.name.lower()):
        if manifest.parent in (ROOT, LAB):
            continue
        meta = package(manifest)
        name, version = meta["name"], meta["version"]
        lines.extend(["=" * 72, f"{name} {version}  |  {meta.get('license', 'See source')}",
                      f"https://crates.io/api/v1/crates/{name}/{version}/download",
                      ", ".join(meta.get("authors", []))])
        for path in sorted(manifest.parent.iterdir()):
            if path.name.lower().startswith(("license", "licence", "notice", "copying", "copyright")) and path.is_file():
                lines.extend(["", path.name, path.read_text(encoding="utf-8", errors="replace")])
    return "\n".join(lines)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--target", default="x86_64-pc-windows-msvc",
                        choices=["x86_64-pc-windows-msvc", "x86_64-pc-windows-gnu"])
    args = parser.parse_args()
    version = package(ROOT / "Cargo.toml")["version"]
    manifests = set()
    app = build(ROOT, args.target, "wirebench", ROOT / "target", manifests)
    firmware = build(LAB, ESP_TARGET, "sharpnetops-esp32c3", LAB / "target", manifests)
    flash_source = espflash_source()
    flash = build(flash_source, args.target, "espflash", ROOT / "target/windows-espflash",
                  manifests, "--no-default-features", "--features", "cli")

    files = {
        "wirebench.exe": app, "espflash.exe": flash,
        "firmware/sharpnetops-esp32c3.elf": firmware,
        "START-HERE.txt": ROOT / "docs/windows.txt",
        "LICENSE": ROOT / "LICENSE",
        "licenses/espflash-MIT.txt": flash_source / "LICENSE-MIT",
        "licenses/espflash-APACHE.txt": flash_source / "LICENSE-APACHE",
        "licenses/espflash-resources.md": flash_source / "resources/README.md",
    }
    for path in ["Cargo.toml", "Cargo.lock", "README.md", ".cargo/config.toml",
                 "src/main.rs", "src/lib.rs"]:
        files[f"labs/esp32c3-test/{path}"] = LAB / path
    sysroot = Path(subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip())
    copyright_file = sysroot / "share/doc/rust/COPYRIGHT-library.html"
    if copyright_file.is_file():
        files["licenses/rust-library.html"] = copyright_file
    DIST.mkdir(exist_ok=True)
    name = f"Wirebench-v{version}-windows-x64"
    archive = DIST / f"{name}.zip"
    with ZipFile(archive, "w", compression=ZIP_DEFLATED, compresslevel=9) as bundle:
        for path, source in files.items():
            bundle.write(source, f"{name}/{path}")
        bundle.writestr(f"{name}/licenses/third-party.txt", notices(manifests))
    with ZipFile(archive) as bundle:
        if bundle.testzip() is not None:
            raise RuntimeError("Archive verification failed")
    checksum = hashlib.sha256(archive.read_bytes()).hexdigest()
    archive.with_suffix(".zip.sha256").write_text(f"{checksum}  {archive.name}\n", encoding="ascii")
    print(f"Built {archive}")


if __name__ == "__main__":
    main()
