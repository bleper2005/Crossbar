"""Makes fake game data for testing x360iso. No real game data is involved.

files <dir>                 write a fake game folder (default.xex plus random files)
console <iso> <out> <off>   turn an XISO into a package laid out like the console makes it
                            ("enhanced GDF": no 32 leading sectors, sector numbers shifted)

Written separately from the Rust code on purpose, following Xenia's reader, so a shared
mistake is less likely.
"""
import bisect, hashlib, os, random, struct, sys

TITLE, MEDIA = 0x4D53FFF0, 0x1234ABCD
BLK, PER_L0, PER_FILE = 0x1000, 0xCC, 0xCC * 0xCB


def xex(disc, discs):
    info = struct.pack(">IIIIBBBBI", MEDIA, 0, 0, TITLE, 0, 0, disc, discs, 0)
    head = b"XEX2" + struct.pack(">IIIII", 1, 0x1000, 0, 0x100, 1) + struct.pack(">II", 0x40006, 0x40)
    return head.ljust(0x40, b"\0") + info.ljust(0x3000, b"\x11")


def files(d):
    rnd = random.Random(360)
    os.makedirs(d + "/media/deep/er", exist_ok=True)
    os.makedirs(d + "/many", exist_ok=True)
    w = lambda n, b: open(os.path.join(d, n), "wb").write(b)
    w("default.xex", xex(1, 2))
    w("empty.bin", b"")
    w("odd.bin", rnd.randbytes(12345))
    w("media/deep/er/x.dat", rnd.randbytes(2048))
    with open(d + "/media/big.pak", "wb") as f:  # bigger than one Data file
        for _ in range(180):
            f.write(rnd.randbytes(1 << 20))
    for i in range(400):  # makes a folder table that spans several sectors
        w(f"many/file_number_{i:04}.bin", rnd.randbytes(rnd.randrange(1, 9000)))


class Patched:
    """The ISO, read in pieces, with 4 byte edits kept on the side (the file is never changed)."""

    def __init__(self, f):
        self.f, self.edits, self.order = f, {}, None
        self.size = os.fstat(f.fileno()).st_size

    def __len__(self):
        return self.size

    def __getitem__(self, s):
        a, e = s.start, min(s.stop, self.size)
        self.f.seek(a)
        b = bytearray(self.f.read(max(e - a, 0)))
        if self.order is None:
            self.order = sorted(self.edits)
        for p in self.order[bisect.bisect_right(self.order, a - 4):bisect.bisect_left(self.order, e)]:
            for i, v in enumerate(self.edits[p]):
                if a <= p + i < e:
                    b[p + i - a] = v
        return bytes(b)

    def get(self, fmt, p):  # the original value
        self.f.seek(p)
        return struct.unpack(fmt, self.f.read(struct.calcsize(fmt)))

    def put(self, p, v):
        self.edits[p] = struct.pack("<I", v)
        self.order = None


def fix_tree(iso, fix):
    """Rewrites every sector number in the XISO with fix(sector)."""
    seen_dirs = []

    def node(base, o):
        p = base + o * 4
        l, r, sec, size, attr, n = iso.get("<HHIIBB", p)
        if l == 0xFFFF:
            return
        iso.put(p + 4, fix(sec) if size else sec)
        if attr & 0x10 and size:
            seen_dirs.append(sec)
        if l:
            node(base, l)
        if r:
            node(base, r)

    sys.setrecursionlimit(10000)
    root = iso.get("<I", 0x10014)[0]
    iso.put(0x10014, fix(root))
    seen_dirs.append(root)
    while seen_dirs:
        node(seen_dirs.pop() * 0x800, 0)


def console(path, out, off):
    f = open(path, "rb")
    iso = Patched(f)
    assert iso[0x10000:0x10014] == b"MICROSOFT*XBOX*MEDIA"
    assert off or not any(iso[0x10800:0x11000]), "sector 33 is in use"  # its number would drop below 0
    # Xenia: stored block = sector - off*2 + 2, and stored block 0 is the volume descriptor.
    fix_tree(iso, lambda s: (s - 32) + off * 2 - 2)
    size = len(iso) - 0x10000
    size += -size % BLK
    sha = lambda b: hashlib.sha1(b).digest()
    ddir = out + ".data"
    os.makedirs(ddir)
    masters = []
    for i in range(0, size, PER_FILE * BLK):
        master = b""
        with open(f"{ddir}/Data{len(masters):04}", "wb") as o:
            o.write(b"\0" * BLK)
            for j in range(i, min(i + PER_FILE * BLK, size), PER_L0 * BLK):
                sub = iso[0x10000 + j:0x10000 + min(j + PER_L0 * BLK, i + PER_FILE * BLK, size)]
                sub += b"\0" * (-len(sub) % BLK)
                t = b"".join(sha(sub[k:k + BLK]) for k in range(0, len(sub), BLK)).ljust(BLK, b"\0")
                master += sha(t)
                o.write(t + sub)
        masters.append(master.ljust(0xCB * 20, b"\0"))
    nxt = b"\0" * 20
    for i in range(len(masters) - 1, -1, -1):
        m = (masters[i] + nxt).ljust(BLK, b"\0")
        nxt = sha(m)
        with open(f"{ddir}/Data{i:04}", "r+b") as o:
            o.write(m)
    h = bytearray(0xB000)
    h[:4] = b"LIVE"
    struct.pack_into(">I", h, 0x344, 0x4000)
    struct.pack_into(">I", h, 0x354, MEDIA)
    struct.pack_into(">I", h, 0x360, TITLE)
    h[0x366:0x368] = bytes([1, 2])
    h[0x379] = 0x24
    h[0x37D:0x391] = nxt
    h[0x391] = 0x40
    h[0x392:0x395] = (size // BLK).to_bytes(3, "little")
    h[0x395:0x398] = off.to_bytes(3, "little")
    name = "Fake Game: The Test™".encode("utf-16-be")
    h[0x411:0x411 + len(name)] = name
    open(out, "wb").write(h)
    print("parts", len(masters), "start block", hex(off))


if __name__ == "__main__":
    if sys.argv[1] == "files":
        files(sys.argv[2])
    else:
        os.makedirs(os.path.dirname(sys.argv[3]), exist_ok=True)
        console(sys.argv[2], sys.argv[3], int(sys.argv[4], 0))
