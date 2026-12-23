# Writes THIRD-PARTY-NOTICES.txt: every open-source part that ships inside M Launcher,
# with its license and its own license file (copyright lines included).
# Run again after adding a library:  python tools/third-party-notices.py
import json
import subprocess
from pathlib import Path

root = Path(__file__).resolve().parent.parent
out = root / "THIRD-PARTY-NOTICES.txt"

LICENSE_NAMES = ("license", "licence", "copying", "notice", "unlicense")


def license_files(folder: Path):
    files = []
    if folder.is_dir():
        for f in sorted(folder.iterdir()):
            if f.is_file() and f.name.lower().startswith(LICENSE_NAMES):
                files.append(f)
    return files


def read(f: Path) -> str:
    try:
        return f.read_text(encoding="utf-8", errors="replace").strip()
    except OSError:
        return ""


entries = []  # (name, version, license, url, [texts])

# Rust: everything compiled into the Windows build
meta = json.loads(
    subprocess.run(
        ["cargo", "metadata", "--format-version", "1", "--filter-platform", "x86_64-pc-windows-msvc"],
        cwd=root / "src-tauri",
        capture_output=True,
        text=True,
        encoding="utf-8",
        check=True,
    ).stdout
)
by_id = {p["id"]: p for p in meta["packages"]}
nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
ours = {"m-launcher", "mesh-launcher", "mesh-launcher-core"}
todo = [meta["resolve"]["root"]] if meta["resolve"]["root"] else []
todo += [p["id"] for p in meta["packages"] if p["name"] in ours]
seen = set()
while todo:
    i = todo.pop()
    if i in seen:
        continue
    seen.add(i)
    for d in nodes.get(i, {}).get("deps", []):
        # leave out test-only libraries; they never ship
        if any(k.get("kind") != "dev" for k in d.get("dep_kinds", [])):
            todo.append(d["pkg"])
for i in seen:
    p = by_id[i]
    if p["name"] in ours:
        continue
    folder = Path(p["manifest_path"]).parent
    texts = [read(f) for f in license_files(folder)]
    if p.get("license_file"):
        texts.append(read(folder / p["license_file"]))
    entries.append((p["name"], p["version"], p.get("license") or "see file", p.get("repository") or "", texts))

# The interface (JavaScript inside the app)
for name in ["react", "react-dom", "scheduler", "hls.js", "@tauri-apps/api", "@tauri-apps/plugin-dialog", "@tauri-apps/plugin-opener"]:
    folder = root / "node_modules" / name
    pkg = json.loads((folder / "package.json").read_text(encoding="utf-8"))
    repo = pkg.get("repository")
    repo = repo.get("url", "") if isinstance(repo, dict) else (repo or pkg.get("homepage", ""))
    entries.append((name, pkg["version"], pkg.get("license", "see file"), repo, [read(f) for f in license_files(folder)]))

# Bundled program
presentmon_license = read(root / "tools" / "presentmon" / "LICENSE.txt")  # Intel's own file from the v2.6.0 release
entries.append(("PresentMon (Intel)", "2.6.0", "MIT", "https://github.com/GameTechDev/PresentMon", [presentmon_license]))

entries.sort(key=lambda e: e[0].lower())
lines = [
    "M Launcher - third-party notices",
    "",
    "M Launcher is built on these open-source projects. Thank you to everyone who made them.",
    f"{len(entries)} parts in total. Each one is listed with its license, then its own license file.",
    "",
    "Optional on-demand standalone tool (NOT bundled in M Launcher):",
    "- Legendary 0.21.1 - GPL-3.0 - https://github.com/legendary-gl/legendary",
    "  Downloaded separately at the user's request from its official GitHub release,",
    "  verified by SHA-256 before execution, and run as an independent subprocess.",
    "",
    "=" * 78,
    "",
]
for name, ver, lic, url, _ in entries:
    lines.append(f"{name} {ver} - {lic}" + (f" - {url}" if url else ""))
lines += ["", "=" * 78, ""]
first_with = {}  # a license text many parts share (like Apache-2.0) is printed once
for name, ver, lic, url, texts in entries:
    lines.append(f"{name} {ver}  ({lic})")
    lines.append("-" * 78)
    parts = []
    for t in dict.fromkeys(t for t in texts if t):
        key = " ".join(t.split())
        if key in first_with:
            parts.append(f"[Same license text as {first_with[key]}, above.]")
        else:
            first_with[key] = f"{name} {ver}"
            parts.append(t)
    lines.append("\n\n".join(parts) if parts else f"Licensed under {lic}. See {url or 'the project page'}.")
    lines += ["", ""]
out.write_text("\n".join(lines).rstrip() + "\n", encoding="utf-8", newline="\r\n")
missing = sum(1 for e in entries if not any(e[4]))
print(f"{out.name}: {len(entries)} parts, {missing} without a license file, {out.stat().st_size // 1024} KB")
