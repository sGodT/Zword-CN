"""Opt-in Authenticode signing for the GUI and Setup. No key material in this repo."""
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys


def sign(exe: Path) -> None:
    fingerprint = os.environ.get("ZWORD_CN_SIGN_CERT", "").strip()
    if not fingerprint:
        if os.environ.get("ZWORD_CN_REQUIRE_SIGNATURE") == "1":
            raise RuntimeError("Missing ZWORD_CN_SIGN_CERT for required signing")
        print("Unsigned community build:", exe.name)
        return
    if not re.fullmatch(r"[0-9A-Fa-f]{40}", fingerprint):
        raise ValueError("Expected a Windows certificate thumbprint")
    tool = shutil.which("signtool.exe")
    if not tool or not exe.is_file():
        raise RuntimeError("Windows SDK SignTool and an existing executable are required")
    args = [tool, "sign", "/sha1", fingerprint, "/fd", "SHA256"]
    timestamp = os.environ.get("ZWORD_CN_TIMESTAMP_URL", "")
    if timestamp:
        if not timestamp.startswith("https://"):
            raise ValueError("Use an HTTPS timestamp service")
        args.extend(["/tr", timestamp, "/td", "SHA256"])
    subprocess.run([*args, str(exe)], check=True, timeout=180)
    subprocess.run([tool, "verify", "/pa", "/all", str(exe)], check=True, timeout=90)


if __name__ == "__main__":
    sign(Path(sys.argv[1]))
