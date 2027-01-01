"""End-to-end tests with fake game data.
usage: run_tests.py <x360iso.exe> <extract-xiso.exe> <iso2god.exe> <empty scratch folder>
"""
import hashlib, os, shutil, subprocess, sys
from concurrent.futures import ThreadPoolExecutor

exe, xiso, i2g, work = map(os.path.abspath, sys.argv[1:5])
gen = os.path.join(os.path.dirname(os.path.abspath(__file__)), "make_console_package.py")
os.makedirs(work, exist_ok=True)
os.chdir(work)
fails = []


def run(*a, cwd=None):
    p = subprocess.run(a, cwd=cwd, capture_output=True, text=True, encoding="utf-8", errors="replace")
    return p.returncode, p.stdout + p.stderr


def must(*a, **k):
    c, o = run(*a, **k)
    assert c == 0, (a, o)
    return o


def digest(p):
    with open(p, "rb") as f:
        return hashlib.file_digest(f, "sha1").hexdigest()


def tree(d):
    r = {}
    for b, _, fs in os.walk(d):
        for f in fs:
            p = os.path.join(b, f)
            r[os.path.relpath(p, d).lower()] = digest(p)
    return r


def check(name, ok, info=""):
    print("PASS" if ok else "FAIL", name, flush=True)
    if not ok:
        fails.append(name)
        print(info)


def package(root):
    return os.path.join(root, "Content/0000000000000000/4D53FFF0/00004000/ABCDEF0123456789")


def roundtrip(name, src, want, iso_name):
    out = f"out_{name}"
    c, o = run(exe, "convert", src, out)
    iso = os.path.join(out, iso_name)
    if c or not os.path.exists(iso):
        return check(name, False, o + str(os.listdir(out)))
    must(xiso, "-q", "-x", "-d", f"x_{name}", iso)
    check(f"{name}: every file identical when another tool extracts the ISO", tree(f"x_{name}") == want, o)


def damaged(name, target, change, expect):
    """Damages one file. The others are hard links, so only `target` is really copied."""
    root = f"bad_{name}"
    for b, _, fs in os.walk("usb0"):
        for f in fs:
            src = os.path.join(b, f)
            dst = os.path.join(root, os.path.relpath(src, "usb0"))
            os.makedirs(os.path.dirname(dst), exist_ok=True)
            (shutil.copyfile if f == target else os.link)(src, dst)
    change(package(root))
    c, o = run(exe, "convert", root, f"out_{name}")
    left = [f for f in os.listdir(f"out_{name}") if ".iso" in f]
    check(f"damaged copy refused: {name}", c != 0 and expect in o and not left, o + str(left))


def flip(path, off):
    with open(path, "r+b") as f:
        f.seek(off)
        b = f.read(1)
        f.seek(off)
        f.write(bytes([b[0] ^ 1]))


must(sys.executable, gen, "files", "game")
want = tree("game")
must(xiso, "-q", "-c", "game", "src.iso")
shutil.copytree("game", "game_noempty", copy_function=os.link)
os.remove("game_noempty/empty.bin")
want2 = tree("game_noempty")
must(xiso, "-q", "-c", "game_noempty", "src2.iso")

with ThreadPoolExecutor(3) as ex:
    list(ex.map(lambda a: must(*a), [
        (sys.executable, gen, "console", "src.iso", package("usb0"), "0"),
        (sys.executable, gen, "console", "src.iso", package("usb1"), "0x12345"),
        (i2g, "src2.iso", "god"),
    ]))
    J = "Fake Game - The Test (Disc 1).iso"
    god_name = os.listdir("god")[0] + " (Disc 1).iso"
    jobs = [ex.submit(roundtrip, *a) for a in [
        ("console layout, no offset", "usb0", want, J),
        ("console layout, shifted sectors", "usb1", want, J),
        ("Games on Demand layout", "god", want2, god_name),
    ]] + [ex.submit(damaged, *a) for a in [
        ("one flipped bit in game data", "Data0000", lambda p: flip(p + ".data/Data0000", 0x5000123), "do not match"),
        ("one flipped bit in a checksum table", "Data0000", lambda p: flip(p + ".data/Data0000", 0x1005), "damaged"),
        ("one flipped bit in the header hash", "ABCDEF0123456789", lambda p: flip(p, 0x380), "damaged"),
        ("missing last Data file", "Data0001", lambda p: os.remove(p + ".data/Data0001"), "incomplete"),
        ("missing first Data file", "Data0000", lambda p: os.remove(p + ".data/Data0000"), "missing or unreadable"),
        ("last Data file cut short", "Data0001", lambda p: os.truncate(p + ".data/Data0001", 4_096_000), "incomplete"),
        ("first Data file cut short", "Data0000", lambda p: os.truncate(p + ".data/Data0000", 1000), "cut short"),
    ]]
    for j in jobs:
        j.result()

d = "out_console layout, no offset"
c, o = run(exe, "convert", "usb0", d)
check("second run skips finished games", c == 0 and "already converted" in o and "0 ISO(s) made" in o, o)
c, o = run(exe, "check", d)
check("check accepts a good ISO", c == 0 and "intact" in o, o)
flip(os.path.join(d, "Fake Game - The Test (Disc 1).iso"), 150_000_000)
c, o = run(exe, "check", d)
check("check notices one flipped bit in an ISO", c != 0 and "DAMAGED" in o, o)
print(must(exe, "list", "usb1"))
print("ALL PASSED" if not fails else f"{len(fails)} FAILED")
sys.exit(bool(fails))
