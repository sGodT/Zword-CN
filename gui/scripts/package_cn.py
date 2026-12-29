"""Assemble portable Windows x64 archives using only pinned inputs. Python 3.10+."""
import argparse
import hashlib
import re
import os
import subprocess
import tempfile
from pathlib import Path
from zipfile import ZipFile, ZipInfo, ZIP_DEFLATED
from urllib.request import urlopen
from io import BytesIO

ROOT = Path(__file__).resolve().parents[2]
VERSION = "5.1.0"
ENGINE_URL = "https://github.com/sai2fast/zword/releases/download/v0.2.5/zword-v0.2.5-x86_64-pc-windows-msvc.zip"
ENGINE_ZIP = "4e2518cd4dcf91865cba6732dd13a2447f99c79b7c43e81b143d1ae109327eb6"
HASHES = {
    "zword.exe": "0c302f04abba7929da90f4e63d8788fde19b3dcdc54ef9615d955aa617f3364f",
    "zword-mcp.exe": "0eaaa0a3379e5baab9a78d62dfb33781d5d794d1f7c62c4cba4f1160b8d8936b",
    "LICENSE": "cfc7749b96f63bd31c3c42b5c471bf756814053e847c10f3eb003417bc523d30",
    "THIRD-PARTY-NOTICES.txt": "03187954f79060411c2dddd5a1c88755e10e7b4c98753ac8afe9e27a75b8daea",
    "SHA256SUMS": "ff0549a20f84d697888eaa17e4850948ff91f5e816bf210e2c185ddd3ebe2cc7",
}
GUI = [
    "zword-gui.exe", "LICENSE", "NOTICES.md", "DEPENDENCIES.tsv",
    "THIRD-PARTY-NOTICES.txt", "COPYRIGHT-library.html",
    "fonts/README", "fonts/inventory.tsv", "fonts/NotoSC-OFL.txt",
    "fonts/Inter-OFL.txt", "fonts/JetBrainsMono-OFL.txt", "fonts/Hack-Regular.txt",
    "fonts/UFL.txt", "fonts/OFL.txt", "fonts/egui-icons.txt",
    "fonts/emoji-icon-font-mit-license.txt",
]


def digest(data):
    return hashlib.sha256(data).hexdigest()


def engine(folder):
    if folder:
        files = {name: (folder / name).read_bytes() for name in HASHES}
    else:
        with urlopen(ENGINE_URL, timeout=120) as response:
            archive = response.read()
        if digest(archive) != ENGINE_ZIP:
            raise ValueError("Unexpected upstream archive")
        with ZipFile(BytesIO(archive)) as z:
            [root] = [n[:-len("zword.exe")] for n in z.namelist() if n.split("/")[-1] == "zword.exe"]
            files = {name: z.read(root + name) for name in HASHES}
    for name, data in files.items():
        if digest(data) != HASHES[name]:
            raise ValueError(f"Unexpected engine file {name}")
        yield name if name.endswith(".exe") else "engine-notices/" + name, data


def write_zip(out, stem, files):
    dest = out / (stem + ".zip")
    with ZipFile(dest, "x") as archive:
        for name in sorted(files):
            item = ZipInfo(stem + "/" + name, date_time=(2026, 1, 1, 0, 0, 0))
            item.create_system = 0
            archive.writestr(item, files[name], compress_type=ZIP_DEFLATED, compresslevel=7)
    with ZipFile(dest) as archive:
        if archive.testzip():
            raise ValueError(f"Damaged archive {dest.name}")
    return f"{digest(dest.read_bytes())}  {dest.name}\n"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--gui", type=Path, required=True, help="New directory produced by cargo run --example notices")
    parser.add_argument("--engine", type=Path, help="Local official engine directory. Omit to download pinned release.")
    parser.add_argument("--out", type=Path, required=True, help="New directory for release assets")
    args = parser.parse_args()
    contents = {name: (args.gui / name).read_bytes() for name in GUI}
    exe = contents["zword-gui.exe"]
    if digest(exe).encode() not in contents["THIRD-PARTY-NOTICES.txt"]:
        raise ValueError("GUI digest is missing from the generated notices")
    if b"HanUICN-Regular.ttf\ttrue" not in contents["fonts/inventory.tsv"]:
        raise ValueError("Missing Chinese font")
    for path in (Path.home(), ROOT):
        for val in (str(path), path.as_posix(), re.sub(r"[^a-zA-Z0-9]", "_", str(path))):
            if len(val) > 4 and any(val.encode(enc) in exe for enc in ("utf-8", "utf-16-le")):
                raise ValueError("Private build path found in the GUI. Set RUSTFLAGS --remap-path-prefix.")
    for doc in ("QUICKSTART.md", "UPSTREAM.md", "RELEASE.md", "CODEX.md", "MCP.md"):
        contents[doc] = (ROOT / "docs" / "zh-CN" / doc).read_bytes()
    full = {**contents, **dict(engine(args.engine))}
    full["Install-Zword-CN.ps1"] = (ROOT / "gui/scripts/Install-Zword-CN.ps1").read_bytes()
    args.out.mkdir(parents=True, exist_ok=False)
    base = f"Zword-CN-v{VERSION}-windows-x64"
    sums = write_zip(args.out, base, full)
    sums += write_zip(args.out, base + "-gui-only", contents)
    if os.name == "nt":
        dest = args.out / f"{base}-setup.exe"
        compiler = Path(os.environ["SystemRoot"]) / "Microsoft.NET/Framework64/v4.0.30319/csc.exe"
        with tempfile.TemporaryDirectory() as stage:
            sign = Path(stage) / "full.sha256"
            sign.write_text(sums.splitlines()[0], encoding="ascii")
            subprocess.run([str(compiler), "/nologo", "/target:winexe", "/platform:x64",
                            "/optimize+", "/codepage:65001", "/reference:System.IO.Compression.dll",
                            "/reference:System.IO.Compression.FileSystem.dll",
                            "/reference:System.Windows.Forms.dll", "/reference:Microsoft.CSharp.dll",
                            f"/win32icon:{ROOT / 'gui/assets/zword-cn.ico'}",
                            f"/resource:{args.out / (base + '.zip')},full.zip",
                            f"/resource:{sign},full.sha256",
                            f"/out:{dest}", str(ROOT / "gui/scripts/Setup.cs")], check=True)
        from sign_windows import sign as sign_windows
        sign_windows(dest)
        check = subprocess.run([str(dest.resolve()), "--check-only"], capture_output=True, timeout=210)
        if check.returncode:
            raise ValueError(f"Setup verification failed: {check.stderr[:1024]!r}")
        sums += f"{digest(dest.read_bytes())}  {dest.name}\n"
    (args.out / "SHA256SUMS").write_text(sums, encoding="ascii", newline="\n")
    print(sums, end="")


if __name__ == "__main__":
    main()
