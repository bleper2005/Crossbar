"""small_iso.py <file> [megabytes]   Makes a tiny disc image that looks like an Xbox 360 game (title 4D530000). For tests only, it has no game in it."""
import struct, sys
mb = int(sys.argv[2]) if len(sys.argv) > 2 else 40
x = bytearray(4096); x[:4] = b"XEX2"; x[0x14:0x18] = struct.pack(">I", 1); x[0x18:0x20] = struct.pack(">II", 0x40006, 0x100); x[0x100:0x118] = struct.pack(">6I", 1, 0, 0, 0x4D530000, 0, 0)
d = bytearray(); files = [(b"default.xex", 34, len(x)), (b"data.bin", 40, mb << 20)]
second = (14 + len(files[0][0]) + 3) // 4 * 4                       # data.bin is left of default.xex in the tree
d += struct.pack("<HHIIBB", second // 4, 0, files[0][1], files[0][2], 0x80, len(files[0][0])) + files[0][0]; d += b"\xff" * (second - len(d))
d += struct.pack("<HHIIBB", 0, 0, files[1][1], files[1][2], 0x80, len(files[1][0])) + files[1][0]; d += b"\xff" * (2048 - len(d))
v = bytearray(2048); v[:20] = v[2028:2048] = b"MICROSOFT*XBOX*MEDIA"; v[20:28] = struct.pack("<II", 33, 2048)
with open(sys.argv[1], "wb") as f: f.write(bytes(0x10000) + v + d + x); f.seek(40 * 2048); f.write(bytes(range(256)) * (mb << 12))
