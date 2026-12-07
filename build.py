"""
Clean automated dependency downloader, verifier & Windows x64 installer builder
for Remontyash Relay (RemontyashConnect) by TheFunder.
"""

from __future__ import annotations

import argparse
import glob
import json
import os
import shutil
import subprocess
import sys
import urllib.request
import zipfile
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parent
ASSETS_DIR = ROOT / "assets"
VENDOR_DIR = ROOT / "vendor" / "downloads"
DIST_DIR = ROOT / "dist"
STAGE_DIR = DIST_DIR / "stage"
LICENSES_DIR = STAGE_DIR / "licenses"

GITHUB_API_HEADERS = {"User-Agent": "RemontyashRelay-Builder/2.0"}

# Verified release fallbacks in case GitHub API rate limits anonymous requests.
FALLBACK_CITRUS_URL = (
    "https://github.com/getmikan/Citrus/releases/download/v1.0.0-beta.4/"
    "citrus-windows-amd64-compatible-v1.0.0-beta.4.zip"
)
FALLBACK_ZAPRET_URL = (
    "https://github.com/Flowseal/zapret-discord-youtube/releases/download/2.0.0/"
    "zapret-discord-youtube-2.0.0.zip"
)
GEOSITE_URL = (
    "https://github.com/runetfreedom/russia-v2ray-rules-dat/releases/latest/download/geosite.dat"
)
GEOIP_URL = (
    "https://github.com/runetfreedom/russia-v2ray-rules-dat/releases/latest/download/geoip.dat"
)
CITRUS_LICENSE_URL = "https://raw.githubusercontent.com/getmikan/Citrus/main/LICENSE"
GEODATA_LICENSE_URL = (
    "https://raw.githubusercontent.com/runetfreedom/russia-v2ray-rules-dat/release/LICENSE"
)
ZAPRET_LICENSE_URL = (
    "https://raw.githubusercontent.com/Flowseal/zapret-discord-youtube/main/LICENSE.txt"
)


def download_cached(url: str, dest: Path) -> Path:
    dest.parent.mkdir(parents=True, exist_ok=True)
    if dest.is_file() and dest.stat().st_size > 1024:
        print(f"[cache] {dest.name} ({dest.stat().st_size:,} B)")
        return dest
    print(f"[download] {url} -> {dest.name}")
    req = urllib.request.Request(url, headers=GITHUB_API_HEADERS)
    with urllib.request.urlopen(req, timeout=60) as resp, dest.open("wb") as out:
        shutil.copyfileobj(resp, out)
    return dest


def download_text(url: str, dest: Path, fallback_text: str) -> None:
    dest.parent.mkdir(parents=True, exist_ok=True)
    try:
        req = urllib.request.Request(url, headers=GITHUB_API_HEADERS)
        with urllib.request.urlopen(req, timeout=20) as resp:
            dest.write_bytes(resp.read())
    except Exception:
        dest.write_text(fallback_text, encoding="utf-8")


def resolve_latest_citrus() -> tuple[str, str]:
    try:
        req = urllib.request.Request(
            "https://api.github.com/repos/getmikan/Citrus/releases/latest",
            headers=GITHUB_API_HEADERS,
        )
        with urllib.request.urlopen(req, timeout=15) as resp:
            rel = json.loads(resp.read().decode("utf-8"))
        tag = rel.get("tag_name", "v1.0.0-beta.4")
        for asset in rel.get("assets", []):
            n = asset["name"].lower()
            if "windows-amd64-compatible" in n and n.endswith(".zip"):
                return tag, asset["browser_download_url"]
        for asset in rel.get("assets", []):
            n = asset["name"].lower()
            if "windows-amd64-" in n and n.endswith(".zip") and "-v2" not in n and "-v3" not in n:
                return tag, asset["browser_download_url"]
    except Exception as exc:
        print(f"[warn] GitHub API lookup failed for Citrus ({exc}); using fallback URL")
    return "v1.0.0-beta.4", FALLBACK_CITRUS_URL


def fetch_citrus(core_dir: Path) -> None:
    core_dir.mkdir(parents=True, exist_ok=True)
    tag, url = resolve_latest_citrus()
    zip_path = download_cached(url, VENDOR_DIR / f"citrus-{tag}-win64.zip")

    citrus_dst = core_dir / "citrus.exe"
    with zipfile.ZipFile(zip_path) as zf:
        exe_members = [m for m in zf.namelist() if m.lower().endswith(".exe")]
        if not exe_members:
            raise RuntimeError(f"No .exe found inside {zip_path}")
        with zf.open(exe_members[0]) as src, citrus_dst.open("wb") as out:
            shutil.copyfileobj(src, out)

    download_text(
        CITRUS_LICENSE_URL,
        LICENSES_DIR / "LICENSE-citrus.txt",
        f"Citrus Core ({tag}) — GPL-3.0\nSource: https://github.com/getmikan/Citrus\n",
    )

    # Verify version CLI execution
    ver = subprocess.run([str(citrus_dst), "-v"], capture_output=True, text=True, check=True)
    print(f"[verify] citrus.exe -v -> {ver.stdout.strip() or ver.stderr.strip()}")


def fetch_geodata(core_dir: Path) -> None:
    core_dir.mkdir(parents=True, exist_ok=True)
    gs = download_cached(GEOSITE_URL, VENDOR_DIR / "GeoSite.dat")
    gi = download_cached(GEOIP_URL, VENDOR_DIR / "GeoIP.dat")
    shutil.copy2(gs, core_dir / "GeoSite.dat")
    shutil.copy2(gi, core_dir / "GeoIP.dat")
    download_text(
        GEODATA_LICENSE_URL,
        LICENSES_DIR / "LICENSE-geodata.txt",
        "russia-v2ray-rules-dat — CC0 / GPL\nSource: https://github.com/runetfreedom/russia-v2ray-rules-dat\n",
    )


def verify_citrus_gecko_config(core_dir: Path) -> None:
    test_cfg = VENDOR_DIR.parent / "verify_gecko_xhttp.json"
    sample = {
        "mixed-port": 17890,
        "mode": "rule",
        "geodata-mode": True,
        "geo-auto-update": False,
        "proxies": [
            {
                "name": "test-gecko",
                "type": "hysteria2",
                "server": "127.0.0.1",
                "port": 443,
                "password": "secret",
                "obfs": "gecko",
                "obfs-password": "gecko-secret",
                "sni": "example.com",
            },
            {
                "name": "test-vless-xhttp",
                "type": "vless",
                "server": "127.0.0.1",
                "port": 443,
                "uuid": "11111111-2222-3333-4444-555555555555",
                "tls": True,
                "servername": "example.com",
                "network": "xhttp",
                "xhttp-opts": {"path": "/xhttp", "mode": "auto"},
            },
        ],
        "proxy-groups": [
            {"name": "PROXY", "type": "select", "proxies": ["test-gecko", "test-vless-xhttp"]}
        ],
        "rules": ["GEOSITE,category-ru,DIRECT", "GEOIP,RU,DIRECT", "MATCH,PROXY"],
    }
    test_cfg.write_text(json.dumps(sample, indent=2), encoding="utf-8")
    res = subprocess.run(
        [str(core_dir / "citrus.exe"), "-t", "-d", str(core_dir), "-f", str(test_cfg)],
        capture_output=True,
        text=True,
    )
    if res.returncode != 0:
        raise RuntimeError(
            f"citrus.exe -t failed:\nSTDOUT:\n{res.stdout}\nSTDERR:\n{res.stderr}"
        )
    print("[verify] citrus.exe -t passed with Hysteria 2 (obfs=gecko), VLESS XHTTP, GeoSite & GeoIP!")


def fetch_zapret(zapret_dir: Path) -> None:
    if zapret_dir.exists():
        shutil.rmtree(zapret_dir)
    zapret_dir.mkdir(parents=True, exist_ok=True)
    zip_path = download_cached(FALLBACK_ZAPRET_URL, VENDOR_DIR / "zapret-discord-youtube-2.0.0.zip")

    with zipfile.ZipFile(zip_path) as zf:
        for member in zf.infolist():
            if member.is_dir():
                continue
            rel = member.filename.replace("\\", "/").lstrip("/")
            # Strip optional top-level folder if present
            parts = rel.split("/")
            if parts and parts[0].lower().startswith("zapret-discord-youtube"):
                rel = "/".join(parts[1:])
            if not rel:
                continue
            target = zapret_dir / rel
            target.parent.mkdir(parents=True, exist_ok=True)
            with zf.open(member) as src, target.open("wb") as out:
                shutil.copyfileobj(src, out)

    presets = sorted(p.name for p in zapret_dir.glob("general*.bat"))
    print(f"[verify] Zapret 2.0.0 extracted: {len(presets)} general*.bat presets")

    # Ensure Flowseal user exclusion/inclusion stubs exist inside lists/ for non-writable Program Files installs
    lists_dir = zapret_dir / "lists"
    lists_dir.mkdir(parents=True, exist_ok=True)
    stubs = {
        "ipset-exclude-user.txt": "203.0.113.113/32\n",
        "list-general-user.txt": "domain.example.abc\n",
        "list-exclude-user.txt": "domain.example.abc\n",
    }
    for fname, body in stubs.items():
        fpath = lists_dir / fname
        if not fpath.is_file():
            fpath.write_text(body, encoding="utf-8")

    download_text(
        ZAPRET_LICENSE_URL,
        LICENSES_DIR / "LICENSE-zapret.txt",
        "Flowseal zapret-discord-youtube v2.0.0 & bol-van zapret2 — MIT License\n"
        "Source: https://github.com/Flowseal/zapret-discord-youtube\n",
    )


def ensure_ico() -> Path:
    png_src = ASSETS_DIR / "app_icon.png"
    ico_dst = ASSETS_DIR / "app_icon.ico"
    if not ico_dst.is_file():
        img = Image.open(png_src).convert("RGBA")
        img.save(
            ico_dst,
            format="ICO",
            sizes=[(16, 16), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)],
        )
    return ico_dst


def find_rc_exe() -> str | None:
    candidates = glob.glob(r"C:\Program Files (x86)\Windows Kits\10\bin\*\x64\rc.exe")
    if not candidates:
        return shutil.which("rc.exe")
    return sorted(candidates)[-1]


def find_iscc() -> str:
    for p in [
        Path(os.environ.get("LOCALAPPDATA", "")) / "Programs" / "Inno Setup 6" / "ISCC.exe",
        Path(r"C:\Program Files (x86)\Inno Setup 6\ISCC.exe"),
        Path(r"C:\Program Files\Inno Setup 6\ISCC.exe"),
    ]:
        if p.is_file():
            return str(p)
    found = shutil.which("ISCC.exe")
    if found:
        return found
    raise FileNotFoundError("Inno Setup 6 ISCC.exe not found")


def compile_rust_binary(ico_path: Path) -> Path:
    DIST_DIR.mkdir(parents=True, exist_ok=True)
    rc_exe = find_rc_exe()
    link_args: list[str] = []

    if rc_exe:
        manifest_file = DIST_DIR / "app.manifest"
        manifest_file.write_text(
            '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n'
            '<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">\n'
            '  <assemblyIdentity version="2.0.2.0" processorArchitecture="amd64" '
            'name="TheFunder.RemontyashRelay" type="win32"/>\n'
            '  <description>Remontyash Relay</description>\n'
            '  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">\n'
            '    <security>\n'
            '      <requestedPrivileges>\n'
            '        <requestedExecutionLevel level="requireAdministrator" uiAccess="false"/>\n'
            '      </requestedPrivileges>\n'
            '    </security>\n'
            '  </trustInfo>\n'
            '  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1">\n'
            '    <application>\n'
            '      <supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/>\n'
            '      <supportedOS Id="{1f676c76-80e1-4239-95bb-83d0f6d0da78}"/>\n'
            '      <supportedOS Id="{4a2f28e3-53b9-4441-ba9c-d69d4a4a6e38}"/>\n'
            '    </application>\n'
            '  </compatibility>\n'
            '  <application xmlns="urn:schemas-microsoft-com:asm.v3">\n'
            '    <windowsSettings>\n'
            '      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>\n'
            '    </windowsSettings>\n'
            '  </application>\n'
            '</assembly>\n',
            encoding="utf-8",
        )
        rc_file = DIST_DIR / "app.rc"
        res_file = DIST_DIR / "app.res"
        ico_escaped = str(ico_path).replace("\\", "\\\\")
        manifest_escaped = str(manifest_file).replace("\\", "\\\\")
        rc_file.write_text(
            f'1 ICON "{ico_escaped}"\n'
            f'1 24 "{manifest_escaped}"\n'
            '1 VERSIONINFO\n'
            'FILEVERSION 2,0,2,0\n'
            'PRODUCTVERSION 2,0,2,0\n'
            'BEGIN\n'
            '  BLOCK "StringFileInfo"\n'
            '  BEGIN\n'
            '    BLOCK "040904B0"\n'
            '    BEGIN\n'
            '      VALUE "CompanyName", "TheFunder"\n'
            '      VALUE "FileDescription", "Remontyash Relay"\n'
            '      VALUE "FileVersion", "2.0.2.0"\n'
            '      VALUE "InternalName", "RemontyashConnect"\n'
            '      VALUE "LegalCopyright", "Copyright (c) 2026 TheFunder"\n'
            '      VALUE "OriginalFilename", "RemontyashConnect.exe"\n'
            '      VALUE "ProductName", "Remontyash Relay"\n'
            '      VALUE "ProductVersion", "2.0.2.0"\n'
            '    END\n'
            '  END\n'
            '  BLOCK "VarFileInfo"\n'
            '  BEGIN\n'
            '    VALUE "Translation", 0x0409, 1200\n'
            '  END\n'
            'END\n',
            encoding="ascii",
        )
        subprocess.run([rc_exe, "/nologo", "/fo", str(res_file), str(rc_file)], check=True)
        link_args = ["-C", f"link-arg={res_file}"]

    cmd = [
        "cargo",
        "rustc",
        "--release",
        "-p",
        "rc-app",
        "--bin",
        "RemontyashConnect",
        "--",
        *link_args,
    ]
    print("[cargo]", " ".join(cmd))
    subprocess.run(cmd, cwd=ROOT, check=True)
    exe_path = ROOT / "target" / "release" / "RemontyashConnect.exe"
    if not exe_path.is_file():
        raise FileNotFoundError(f"Expected built binary at {exe_path}")
    return exe_path


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--no-zip", action="store_true", help="Build installer without zip bundle")
    args = parser.parse_args()

    ico_path = ensure_ico()
    STAGE_DIR.mkdir(parents=True, exist_ok=True)
    LICENSES_DIR.mkdir(parents=True, exist_ok=True)
    shutil.copy2(ROOT / "LICENSE", LICENSES_DIR / "LICENSE-RemontyashConnect.txt")
    (LICENSES_DIR / "LICENSE-fonts-OFL.txt").write_text(
        "Unbounded, Golos Text, JetBrains Mono — SIL Open Font License 1.1 (OFL)\n"
        "Sources: Google Fonts (OFL-1.1)\n",
        encoding="utf-8",
    )

    core_dir = STAGE_DIR / "core"
    zapret_dir = STAGE_DIR / "zapret"
    fetch_citrus(core_dir)
    fetch_geodata(core_dir)
    verify_citrus_gecko_config(core_dir)
    fetch_zapret(zapret_dir)
    shutil.copytree(LICENSES_DIR, DIST_DIR / "licenses", dirs_exist_ok=True)

    built_exe = compile_rust_binary(ico_path)
    shutil.copy2(built_exe, STAGE_DIR / "RemontyashConnect.exe")

    # Bundle animated mascot PNG frames (custom videos can be converted via:
    # `ffmpeg -i rem.mov -vf fps=24 assets/mascot/frame_%03d.png`)
    mascot_src = ROOT / "assets" / "mascot"
    if mascot_src.is_dir():
        mascot_dst = STAGE_DIR / "assets" / "mascot"
        shutil.copytree(mascot_src, mascot_dst, dirs_exist_ok=True)
        cnt = sum(1 for p in mascot_dst.glob("*.png"))
        print(f"[assets] Staged {cnt} mascot PNG frames -> {mascot_dst}")

    iscc = find_iscc()
    iss_path = ROOT / "installer" / "RemontyashRelay.iss"
    print(f"[inno] Compiling {iss_path}")
    subprocess.run([iscc, str(iss_path)], cwd=ROOT, check=True)

    setup_exe = DIST_DIR / "RemontyashRelay-2.0.2-Setup-windows-x64.exe"
    if not setup_exe.is_file():
        raise FileNotFoundError(f"Installer missing at {setup_exe}")
    print(f"[done] Installer ready: {setup_exe} ({setup_exe.stat().st_size:,} B)")

    if not args.no_zip:
        zip_out = shutil.make_archive(str(DIST_DIR / "RemontyashRelay-2.0.2-windows-x64"), "zip", STAGE_DIR)
        print(f"[done] Portable archive: {zip_out}")

    return 0


if __name__ == "__main__":
    sys.exit(main())
