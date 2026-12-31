#!/usr/bin/env python3
"""Measure what part of each state lies in another georegion → georegions/shares.toml

The ground decides: a mainland is America, Eurasia or Africa, and everything the
sea separates from the three is Atlantis. The Suez canal parts Eurasia from
Africa, so Sinai is Eurasia. A state with ground on a mainland is at home there;
its islands are its share in Atlantis.

Coastlines  Natural Earth 1:10m, admin 0 map units (public domain). An island is
            a polygon that touches no mainland in this file. It draws tidal rivers
            as coast, so Montreal and Manhattan are islands; an island in a lake
            is not drawn and stays with its mainland.
People      Kontur Population, 3 km hexagons (CC BY 4.0, kontur.io). A hexagon
            belongs to the polygon under its centre, at sea to the nearest one.

    python3 -m venv ~/.cache/cyber/georegions/venv
    ~/.cache/cyber/georegions/venv/bin/pip install shapely numpy
    ~/.cache/cyber/georegions/venv/bin/python scripts/georegion_shares.py ~/.cache/cyber/georegions

The folder holds ne_10m_admin_0_map_units.geojson and kontur.gpkg. The result
changes only when a source does; it is committed, the build reads it.
"""

import json
import math
import re
import sqlite3
import sys
from collections import defaultdict
from pathlib import Path

import numpy as np
import shapely
from shapely.geometry import Polygon, box, shape

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "georegions" / "shares.toml"
SEEDS = {"Americas": (-100.0, 45.0), "Eurasia": (50.0, 55.0), "Africa": (20.0, 10.0)}
# Port Said → Ismailia → the Bitter Lakes → Suez, then down the middle of the Gulf
CANAL = [(32.31, 31.40), (32.31, 30.60), (32.34, 30.40), (32.55, 30.10), (32.57, 29.80)]
GULF = [(32.90, 29.0), (33.30, 28.30), (33.90, 27.70), (34.40, 27.0)]
SINAI = Polygon(CANAL + GULF + [(36.0, 27.0), (36.0, 31.40)])
# the Caspian is a lake: its islands stay with Eurasia
CASPIAN = box(46.5, 36.4, 54.9, 47.4)
# units Natural Earth codes apart from the state that lists them
SAME_STATE = {"AX": "FI", "YT": "FR", "BQ": "NL"}
FLOOR = 1e-5  # a smaller part of both land and people is below what the sources can tell


def geodesic_km2(poly):
    """Area on the sphere of equal surface, by the line integral of sin(lat)."""

    def ring(coords):
        lon, lat = np.radians(np.asarray(coords)[:, :2]).T
        return abs(np.sum((lon[1:] - lon[:-1]) * (np.sin(lat[1:]) + np.sin(lat[:-1])) / 2)) * 6371.0072**2

    return ring(poly.exterior.coords) - sum(ring(r.coords) for r in poly.interiors)


def listed_states():
    out = {}
    for path in (ROOT / "states").glob("*.toml"):
        text = path.read_text(encoding="utf-8")
        get = lambda key: re.search(rf'^{key} = "(.*)"$', text, re.M).group(1)
        if get("region") != "Solar System":
            out[get("code")] = get("region")
    return out


def pieces(units):
    """Every polygon of every listed state, Egypt cut along the canal."""
    codes, polys = [], []
    for f in json.loads(units.read_text())["features"]:
        p = f["properties"]
        code = p["ISO_A2_EH"]
        code = SAME_STATE.get(code, code)
        geom = shape(f["geometry"])
        parts = [geom.intersection(SINAI), geom.difference(SINAI)] if code == "EG" else [geom]
        for part in parts:
            for poly in getattr(part, "geoms", [part]):
                if poly.area > 0:
                    codes.append(code)
                    polys.append(shapely.make_valid(poly) if not poly.is_valid else poly)
    return codes, polys


def regions_of(codes, polys):
    """Flood each mainland from its seed over touching polygons; the rest is Atlantis."""
    tree = shapely.STRtree(polys)
    a, b = tree.query(shapely.buffer(polys, 1e-6), predicate="intersects")
    near = defaultdict(set)
    canal = shapely.LineString(CANAL)
    for i, j in zip(a.tolist(), b.tolist()):
        if codes[i] == codes[j] == "EG" and shapely.intersection(polys[i], polys[j]).distance(canal) < 1e-3:
            continue  # the canal: water, not a border
        near[i].add(j)
    region = ["Atlantis"] * len(polys)
    for name, seed in SEEDS.items():
        todo = [int(i) for i in tree.query(shapely.Point(seed), predicate="intersects")]
        assert todo, name
        while todo:
            i = todo.pop()
            if region[i] == "Atlantis":
                region[i] = name
                todo += near[i]
            assert region[i] == name, f"{name} and {region[i]} touch at {codes[i]}"
    for i, poly in enumerate(polys):
        if region[i] == "Atlantis" and CASPIAN.contains(poly):
            region[i] = "Eurasia"
    return region


def people(path, polys):
    """Population under each polygon."""
    db = sqlite3.connect(f"file:{path}?mode=ro", uri=True)
    table, column = db.execute("select table_name, column_name from gpkg_geometry_columns").fetchone()
    blobs, count = [], []
    for blob, n in db.execute(f'select "{column}", population from "{table}"'):
        blobs.append(blob[8 + (0, 32, 48, 48, 64)[blob[3] >> 1 & 7]:])
        count.append(n)
    centre = shapely.centroid(shapely.from_wkb(blobs))
    r = 6378137.0
    lon = np.degrees(shapely.get_x(centre) / r)
    lat = np.degrees(2 * np.arctan(np.exp(shapely.get_y(centre) / r)) - math.pi / 2)
    points, count = shapely.points(lon, lat), np.asarray(count, dtype=float)
    tree = shapely.STRtree(polys)
    sums = np.zeros(len(polys))
    pt, poly = tree.query(points, predicate="intersects")
    pt, first = np.unique(pt, return_index=True)
    np.add.at(sums, poly[first], count[pt])
    sea = np.setdiff1d(np.arange(len(points)), pt)
    pt, poly = tree.query_nearest(points[sea], max_distance=0.1, all_matches=False)
    np.add.at(sums, poly, count[sea][pt])
    print(f"people: {count.sum() / 1e9:.3f}B in {len(count)} hexagons, {sums.sum() / count.sum():.4%} placed")
    return sums


def main():
    folder = Path(sys.argv[1]).expanduser()
    states = listed_states()
    codes, polys = pieces(folder / "ne_10m_admin_0_map_units.geojson")
    region = regions_of(codes, polys)
    pop = people(folder / "kontur.gpkg", polys)
    land_of, pop_of = defaultdict(lambda: defaultdict(float)), defaultdict(lambda: defaultdict(float))
    for code, poly, where, n in zip(codes, polys, region, pop):
        if code in states:
            land_of[code][where] += geodesic_km2(poly)
            pop_of[code][where] += n
    lines = [
        "# Ground a state holds outside its home georegion: the fraction of its land and of its people.",
        "# Measured by scripts/georegion_shares.py — do not edit by hand.",
        "# Coastlines: Natural Earth 1:10m. People: Kontur Population (CC BY 4.0, kontur.io).",
        "",
    ]
    wrong = []
    for code in sorted(land_of):
        land, ppl = land_of[code], pop_of[code]
        ground = [r for r in land if r != "Atlantis"]
        home = max(ground, key=land.get) if ground else "Atlantis"
        if home != states[code]:
            wrong.append((code, states[code], home, {r: round(v) for r, v in land.items()}))
        for where in sorted(land):
            part = (land[where] / sum(land.values()), ppl[where] / (sum(ppl.values()) or 1))
            if where != home and max(part) >= FLOOR:
                lines.append(f'[[share]]\ncode = "{code}"\nregion = "{where}"\nland = {part[0]:.6f}\npeople = {part[1]:.6f}\n')
    OUT.parent.mkdir(exist_ok=True)
    OUT.write_text("\n".join(lines), encoding="utf-8")
    print("not in the coastline file:", " ".join(sorted(set(states) - set(land_of))))
    for w in wrong:
        print("home differs from states/:", *w)


main()
