"""RL-011: writes the PWA icons (PNG) into the given directory. Generated from code at build time,
so no binary asset is versioned (D-20). Origin: this repository, no third-party material.
Usage: python3 web/icons.py <out dir>
"""

import struct
import sys
import zlib

BACKGROUND = (17, 17, 17)
RED = (216, 26, 26)


def pixel(x, y, size, padding):
    """A red band rising across the middle; `padding` keeps it in the maskable safe zone."""
    u, v = x / size, 1 - y / size
    inner = padding <= u <= 1 - padding and padding <= v <= 1 - padding
    return RED if inner and abs(v - (0.25 + 0.5 * u)) < 0.09 else BACKGROUND


def png(size, padding):
    rows = b"".join(
        b"\0" + bytes(c for x in range(size) for c in pixel(x, y, size, padding))
        for y in range(size)
    )

    def chunk(kind, data):
        return (
            struct.pack(">I", len(data))
            + kind
            + data
            + struct.pack(">I", zlib.crc32(kind + data))
        )

    header = struct.pack(">IIBBBBB", size, size, 8, 2, 0, 0, 0)
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", header)
        + chunk(b"IDAT", zlib.compress(rows, 9))
        + chunk(b"IEND", b"")
    )


if __name__ == "__main__":
    out = sys.argv[1]
    for name, size, padding in [
        ("icon-192.png", 192, 0.12),
        ("icon-512.png", 512, 0.12),
        # Maskable: the platform may crop to a circle of 80% of the width.
        ("icon-maskable-512.png", 512, 0.22),
    ]:
        with open(f"{out}/{name}", "wb") as f:
            f.write(png(size, padding))
