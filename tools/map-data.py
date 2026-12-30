"""Makes the map that comes with the plugin "map" out of Natural Earth 1:10m (public domain, https://www.naturalearthdata.com).

map-data.py FOLDER_WITH_THE_ZIP_FILES OUTPUT

The file: "EXOMAP1\\n", then one zlib stream. In it for each layer (0 land, 1 lakes, 2 rivers, 3 borders): a varint with the number of its
lines; for each line the smallest zoom that shows it (a byte), a varint with the number of its points, and the points as zigzag varints, each
as the difference to the one before, longitude first, in 1/10000 degree. Land and lakes are closed areas (even-odd: islands are holes).
"""
import os
import struct
import sys
import zipfile
import zlib

LAYERS = [
    (0, "ne_10m_land", 5), (1, "ne_10m_lakes", 5), (1, "ne_10m_lakes_europe", 5),
    (2, "ne_10m_rivers_lake_centerlines", 3), (2, "ne_10m_rivers_europe", 3), (3, "ne_10m_admin_0_boundary_lines_land", 3),
]
UNIT = 10000
# About 100 m: the source is not more exact than that.
TOLERANCE = 10.0


def table(raw):
    """The fields of a dbf file as texts."""
    count, head, size = struct.unpack("<IHH", raw[4:12])
    fields, at = [], 32
    while raw[at] != 0x0D:
        fields.append((raw[at:at + 11].split(b"\0")[0].decode().lower(), raw[at + 16]))
        at += 32
    for row in range(count):
        at, out = head + row * size + 1, {}
        for name, width in fields:
            out[name] = raw[at:at + width].decode("utf-8", "replace").strip(" \0")
            at += width
        yield out


def rank(row):
    """From which zoom on it is worth being seen. (Some have stars instead of a number.)"""
    for name in ("min_zoom", "scalerank"):
        try:
            return float(row[name])
        except (KeyError, ValueError):
            pass
    return 0.0


def shapes(raw):
    """The parts of each record of a shp file."""
    at = 100
    while at < len(raw):
        length = struct.unpack(">i", raw[at + 4:at + 8])[0] * 2
        body = raw[at + 8:at + 8 + length]
        at += 8 + length
        if struct.unpack("<i", body[:4])[0] == 0:
            yield []
            continue
        parts, points = struct.unpack("<ii", body[36:44])
        starts = list(struct.unpack(f"<{parts}i", body[44:44 + 4 * parts])) + [points]
        flat = struct.unpack(f"<{2 * points}d", body[44 + 4 * parts:44 + 4 * parts + 16 * points])
        yield [[(round(flat[2 * i] * UNIT), round(flat[2 * i + 1] * UNIT)) for i in range(a, b)] for a, b in zip(starts, starts[1:])]


def simpler(line, tolerance):
    """Douglas and Peucker, without recursion."""
    if len(line) < 3:
        return line
    keep, todo = {0, len(line) - 1}, [(0, len(line) - 1)]
    while todo:
        a, b = todo.pop()
        (ax, ay), (bx, by) = line[a], line[b]
        dx, dy = bx - ax, by - ay
        long = dx * dx + dy * dy
        most, where = tolerance * tolerance, None
        for i in range(a + 1, b):
            px, py = line[i][0] - ax, line[i][1] - ay
            t = max(0.0, min(1.0, (px * dx + py * dy) / long)) if long else 0.0
            far = (px - t * dx) ** 2 + (py - t * dy) ** 2
            if far > most:
                most, where = far, i
        if where is not None:
            keep.add(where)
            todo += [(a, where), (where, b)]
    return [line[i] for i in sorted(keep)]


def varint(value, out):
    while value > 127:
        out.append(value & 127 | 128)
        value >>= 7
    out.append(value)


def main(folder, target):
    layers = [[], [], [], []]
    for layer, name, kind in LAYERS:
        with zipfile.ZipFile(os.path.join(folder, name + ".zip")) as pack:
            rows, all_parts = table(pack.read(name + ".dbf")), shapes(pack.read(name + ".shp"))
            for row, parts in zip(rows, all_parts):
                zoom = rank(row)
                for line in parts:
                    line = simpler(line, TOLERANCE)
                    if len(line) >= (4 if kind == 5 else 2):
                        layers[layer].append((max(0, min(20, int(zoom))), line))
    out = bytearray()
    for lines in layers:
        varint(len(lines), out)
        for zoom, line in lines:
            out.append(zoom)
            varint(len(line), out)
            x = y = 0
            for px, py in line:
                for step in (px - x, py - y):
                    varint(step * 2 if step >= 0 else -step * 2 - 1, out)
                x, y = px, py
    with open(target, "wb") as file:
        file.write(b"EXOMAP1\n" + zlib.compress(bytes(out), 9))
    print([(len(lines), sum(len(line) for _, line in lines)) for lines in layers], len(out), os.path.getsize(target))


main(sys.argv[1], sys.argv[2])
