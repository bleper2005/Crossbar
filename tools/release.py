"""Makes a release in dist/: the zip for new users, the single files for automatic updates, and update.json.
release.py <engine exe> <engine source folder> <folder with Microsoft's C++ files> <Xbox Engine.zip> <its source folder> [version for a test]
Publish everything in dist/<version> as the GitHub release "v<version>"."""
import hashlib, json, os, pathlib, re, shutil, subprocess, sys, zipfile
R = pathlib.Path(__file__).resolve().parent.parent; engine, source, runtime, xbox, xbox_source = map(pathlib.Path, sys.argv[1:6])
assert max(f.stat().st_mtime for f in (source / "src/xenia").rglob("*") if f.suffix in (".cc", ".h")) <= (R / "engine/crossbar-engine.patch").stat().st_mtime, "engine/crossbar-engine.patch is older than the source: git add -N new files, then git diff HEAD"
toml = (R / "Cargo.toml").read_text("utf-8"); version = re.search(r'^version = "(.+)"', toml, re.M)[1]; test = sys.argv[6] if len(sys.argv) > 6 else None
home = pathlib.Path(os.environ.get("CARGO_HOME") or pathlib.Path.home() / ".cargo"); sysroot = subprocess.run(["rustc", "--print", "sysroot"], capture_output=True, text=True, check=True).stdout.strip()
# No folders of this PC in the programs, and no extra files needed from Microsoft
flags = ["-Ctarget-feature=+crt-static", "-Clink-arg=/PDBALTPATH:%_PDB%"] + [f"--remap-path-prefix={a}={b}" for a, b in ((home, "cargo"), (sysroot, "rust"), (R, "crossbar"), (pathlib.Path.home(), "home"))]
env = dict(os.environ, CARGO_ENCODED_RUSTFLAGS="\x1f".join(flags), CARGO_TARGET_DIR=str(R / "target" / "release-build"))
def cargo(d): subprocess.run(["cargo", "build", "--release", "--quiet"], cwd=d, env=env, check=True)
if test: (R / "Cargo.toml").write_text(toml.replace(f'version = "{version}"', f'version = "{test}"', 1), "utf-8", newline="\n"); version = test
try: cargo(R)
finally: (R / "Cargo.toml").write_text(toml, "utf-8", newline="\n")
cargo(R / "loader"); out = R / "target" / "release-build" / "release"

def licences():
    seen, text = set(), ["Crossbar and its loader use these Rust libraries. Where a library came without a license text, it uses the MIT or the Apache License 2.0; both texts are in this file many times.\n"]
    for d in (R, R / "loader"):
        m = json.loads(subprocess.run(["cargo", "metadata", "--format-version", "1", "--filter-platform", "x86_64-pc-windows-msvc"], cwd=d, env=env, capture_output=True, check=True).stdout)
        used = {n["id"] for n in m["resolve"]["nodes"]}
        for p in sorted(m["packages"], key=lambda p: p["name"]):
            if p["id"] not in used or not p["source"] or (p["name"], p["version"]) in seen: continue
            seen.add((p["name"], p["version"])); text.append(f"\n{'=' * 78}\n{p['name']} {p['version']}   {p.get('license') or 'see below'}   {p.get('repository') or ''}\n")
            for f in sorted(pathlib.Path(p["manifest_path"]).parent.iterdir()):
                if f.is_file() and re.match(r"(?i)(licen[cs]e|copying|notice|unlicense)", f.name): text.append(f"--- {f.name}\n{f.read_text('utf-8', 'replace')}\n")
    return "".join(text)
def engine_licences():
    text = ["The engine is a changed version of Xenia Canary (https://github.com/xenia-canary/xenia-canary).\nIts source is that project at the commit named in engine/README.md, with engine/crossbar-engine.patch applied.\nThat includes FFmpeg (LGPL 2.1): its source is part of the same source tree.\n"]
    for f in [source / "LICENSE"] + sorted(x for d in (source / "third_party").iterdir() if d.is_dir() for x in list(d.iterdir()) + [y for e in d.iterdir() if e.is_dir() for y in e.iterdir()]):
        if f.is_file() and re.match(r"(?i)(licen[cs]e|copying)", f.name) and f.suffix.lower() not in (".py", ".cmake", ".h", ".c"): text.append(f"\n{'=' * 78}\n{f.relative_to(source).as_posix()}\n\n{f.read_text('utf-8', 'replace')}\n")
    return "".join(text)

def xbox_licences():
    text = ["The engine for original Xbox games is a program of its own: a changed version of Cxbx-Reloaded (https://github.com/Cxbx-Reloaded/Cxbx-Reloaded), under the GNU General Public License, version 2.\nIts source is that project at the commit named in engine-xbox/README.md of https://github.com/bleper2005/Crossbar, with engine-xbox/crossbar-engine-xbox.patch applied.\n"]
    for f in [xbox_source / "COPYING"] + sorted(x for x in (xbox_source / "import").rglob("*") if x.is_file() and re.match(r"(?i)(licen[cs]e|copying)", x.name) and x.suffix.lower() in ("", ".txt", ".md")): text.append(f"\n{'=' * 78}\n{f.relative_to(xbox_source).as_posix()}\n\n{f.read_text('utf-8', 'replace')}\n")
    text.append("\n" + "=" * 78 + "\nxemu\n\nThe second engine for original Xbox games is xemu v0.8.141 (https://xemu.app) with the additions in engine-xemu of https://github.com/bleper2005/Crossbar.\n\n" + zipfile.ZipFile(xbox).read("xemu/License.txt").decode("utf-8", "replace"))
    return "".join(text)

dist = R / "dist" / version; shutil.rmtree(dist, ignore_errors=True); dist.mkdir(parents=True); tree = {
    "Crossbar.exe": (out / "crossbar.exe").read_bytes(), "engine/Crossbar Engine.exe": engine.read_bytes(), "engine/x360iso.exe": (out / "x360iso.exe").read_bytes(), "engine/Xbox Engine.zip": xbox.read_bytes(), "Games/Put your .iso files here.txt": b"Crossbar shows every .iso file in this folder.\r\nYou can also add games from other places in the menu: Add Your Own Games.\r\n",
    "Read me.txt": (R / "engine" / "Read me.txt").read_bytes(), "licenses/Crossbar.txt": (R / "LICENSE").read_bytes(), "licenses/Font.txt": (R / "licenses" / "MPLUS1p-OFL.txt").read_bytes(), "licenses/Engine.txt": engine_licences().encode(), "licenses/Xbox Engine.txt": xbox_licences().encode(), "licenses/Libraries.txt": licences().encode()}
for f in sorted(runtime.glob("*.dll")):
    if f.name.lower() in ("msvcp140.dll", "msvcp140_atomic_wait.dll", "vcruntime140.dll", "vcruntime140_1.dll"): tree["engine/" + f.name] = f.read_bytes()
look = dict(tree, **{f"Xbox Engine.zip/{n}": z.read(n) for z in [zipfile.ZipFile(xbox)] for n in z.namelist()})
for n, b in look.items():
    for w in (str(pathlib.Path.home()), pathlib.Path.home().name, os.environ.get("USERNAME", "-")):
        if w.lower().encode() in b.lower(): sys.exit(f"{n} contains the name of this PC's user")
with zipfile.ZipFile(dist / f"Crossbar-{version}.zip", "w", zipfile.ZIP_DEFLATED, compresslevel=9) as z:
    for n, b in tree.items(): z.writestr("Crossbar/" + n, b)
parts = []
for name, file, path in (("app", "Crossbar.exe", "Crossbar.exe"), ("engine", "Crossbar-Engine.exe", "engine/Crossbar Engine.exe"), ("loader", "x360iso.exe", "engine/x360iso.exe"), ("xbox", "Crossbar-Xbox-Engine.zip", "engine/Xbox Engine.zip")):
    b = tree[path]; (dist / file).write_bytes(b); parts.append({"name": name, "file": file if test else f"v{version}/{file}", "sha256": hashlib.sha256(b).hexdigest(), "size": len(b)})
games = json.loads((R / "games.json").read_text("utf-8"))["games"]; (dist / "update.json").write_text(json.dumps({"version": version, "parts": parts, "games": games}, indent=1, ensure_ascii=False), "utf-8")
for f in sorted(dist.iterdir()): print(f"{f.stat().st_size / 1e6:7.1f} MB  {f.name}")
