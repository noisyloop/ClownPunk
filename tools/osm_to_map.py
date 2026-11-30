#!/usr/bin/env python3
"""Turn OpenStreetMap data (Overpass JSON) into ClownPunk's compact map file.

    tools/fetch_map.sh            # downloads roads.json + buildings.json, then runs this
    python3 tools/osm_to_map.py roads.json buildings.json data/vegas_strip.txt

What it does (standard library only):
  * finds "Las Vegas Boulevard", fits its straight-line axis and rotates the world so the
    Strip runs along +X (south to north), with east on the player's right (+Z);
  * samples the road's centre line every STEP metres (z as a function of x);
  * reduces every building footprint to its minimum-area bounding rectangle, with a height
    from the OSM tags (or a guess from the footprint) and its name, if it has one.

Data (c) OpenStreetMap contributors, ODbL: https://www.openstreetmap.org/copyright
"""
import json
import math
import statistics
import sys

STEP = 8.0            # metres between road samples
STRIP_START = 20.0    # game x where the Strip begins (the parking lot is before it)
KEEP_CLEAR = 21.5     # buildings must stay this far from the road's centre line
MAX_SETBACK = 700.0   # ignore buildings farther than this from the road
MIN_AREA = 450.0      # unnamed buildings smaller than this are dropped


ALLOWED = set("ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789 &'.-")


def clean_name(raw):
    """OpenStreetMap tags are written by anyone, so treat them as untrusted text: keep only
    plain letters, digits, spaces and a little punctuation, cap the length, and drop names
    that are mostly junk. The result is data for the game to display, never instructions."""
    s = "".join(ch for ch in str(raw) if ch in ALLOWED).strip()
    s = " ".join(s.split())[:32].strip()
    letters = sum(ch.isalpha() for ch in s)
    return s if letters >= 3 and letters * 2 >= len(s) else ""


def project(lat, lon, lat0, lon0):
    """Equirectangular metres east/north of the origin (fine at city scale)."""
    return ((lon - lon0) * 111320.0 * math.cos(math.radians(lat0)), (lat - lat0) * 110574.0)


def load(path):
    with open(path) as f:
        return json.load(f)["elements"]


def pca_axis(pts):
    mx = sum(p[0] for p in pts) / len(pts)
    my = sum(p[1] for p in pts) / len(pts)
    sxx = sum((p[0] - mx) ** 2 for p in pts)
    syy = sum((p[1] - my) ** 2 for p in pts)
    sxy = sum((p[0] - mx) * (p[1] - my) for p in pts)
    ang = 0.5 * math.atan2(2 * sxy, sxx - syy)
    ux, uy = math.cos(ang), math.sin(ang)
    if uy < 0:  # south -> north
        ux, uy = -ux, -uy
    return ux, uy


def hull(points):
    pts = sorted(set(points))
    if len(pts) <= 2:
        return pts

    def cross(o, a, b):
        return (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])

    lower, upper = [], []
    for p in pts:
        while len(lower) >= 2 and cross(lower[-2], lower[-1], p) <= 0:
            lower.pop()
        lower.append(p)
    for p in reversed(pts):
        while len(upper) >= 2 and cross(upper[-2], upper[-1], p) <= 0:
            upper.pop()
        upper.append(p)
    return lower[:-1] + upper[:-1]


def min_rect(points):
    """Minimum-area bounding rectangle: (cx, cz, w, d, yaw) with w along yaw."""
    h = hull(points)
    if len(h) < 3:
        return None
    best = None
    for i in range(len(h)):
        x0, y0 = h[i]
        x1, y1 = h[(i + 1) % len(h)]
        ang = math.atan2(y1 - y0, x1 - x0)
        c, s = math.cos(ang), math.sin(ang)
        us = [(p[0] * c + p[1] * s) for p in h]
        vs = [(-p[0] * s + p[1] * c) for p in h]
        w, d = max(us) - min(us), max(vs) - min(vs)
        if best is None or w * d < best[0]:
            cu, cv = (max(us) + min(us)) / 2, (max(vs) + min(vs)) / 2
            best = (w * d, cu * c - cv * s, cu * s + cv * c, w, d, ang)
    _, cx, cz, w, d, yaw = best
    return cx, cz, w, d, yaw


def parse_height(tags, area):
    for key in ("height", "building:height"):
        if key in tags:
            try:
                return float(str(tags[key]).split()[0].replace(",", "."))
            except ValueError:
                pass
    if "building:levels" in tags:
        try:
            return float(str(tags["building:levels"]).split(";")[0]) * 3.5 + 2.0
        except ValueError:
            pass
    if area > 8000:
        return 45.0
    if area > 3000:
        return 30.0
    if area > 1000:
        return 16.0
    return 9.0


def main(roads_path, blds_path, out_path):
    roads = load(roads_path)
    blvd = [w for w in roads if w.get("type") == "way" and "geometry" in w
            and str(w.get("tags", {}).get("name", "")).startswith("Las Vegas Boulevard")]
    if not blvd:
        sys.exit("no 'Las Vegas Boulevard' way found in the road data")
    ll = [(g["lat"], g["lon"]) for w in blvd for g in w["geometry"]]
    lat0 = sum(p[0] for p in ll) / len(ll)
    lon0 = sum(p[1] for p in ll) / len(ll)
    en = [project(la, lo, lat0, lon0) for la, lo in ll]
    ux, uy = pca_axis(en)
    rx, ry = uy, -ux  # right of the heading

    def to_game(e, n):
        return e * ux + n * uy, e * rx + n * ry

    ab = [to_game(*p) for p in en]
    a_min = min(p[0] for p in ab)
    a_max = max(p[0] for p in ab)
    n_samples = int((a_max - a_min) / STEP) + 1

    # Each way (a carriageway, or a piece of one) as a polyline sorted along the road.
    lines = []
    for w in blvd:
        pts = sorted(to_game(*project(g["lat"], g["lon"], lat0, lon0)) for g in w["geometry"])
        if len(pts) >= 2:
            lines.append(pts)

    def lateral_on(pts, a):
        if a < pts[0][0] or a > pts[-1][0]:
            return None
        for i in range(len(pts) - 1):
            (a0, b0_), (a1, b1) = pts[i], pts[i + 1]
            if a0 <= a <= a1:
                return b0_ if a1 == a0 else b0_ + (b1 - b0_) * (a - a0) / (a1 - a0)
        return None

    # Centre line: average the lateral position of every way that covers this point
    # (a divided road has two carriageways, so the average is the middle).
    raw = []
    for k in range(n_samples):
        a = a_min + k * STEP
        vals = [v for v in (lateral_on(p, a) for p in lines) if v is not None]
        raw.append(sum(vals) / len(vals) if vals else None)
    for k in range(n_samples):  # fill gaps by interpolation
        if raw[k] is None:
            lo = next((j for j in range(k, -1, -1) if raw[j] is not None), None)
            hi = next((j for j in range(k, n_samples) if raw[j] is not None), None)
            if lo is None:
                raw[k] = raw[hi]
            elif hi is None:
                raw[k] = raw[lo]
            else:
                t = (k - lo) / (hi - lo)
                raw[k] = raw[lo] * (1 - t) + raw[hi] * t
    sm = []
    for k in range(n_samples):
        win = raw[max(0, k - 3): k + 4]
        sm.append(sum(win) / len(win))
    b0 = sum(sm[:3]) / 3
    road_b = [v - b0 for v in sm]  # z of the road at x = STRIP_START + k * STEP

    def road_at(a):
        f = (a - a_min) / STEP
        k = max(0, min(n_samples - 2, int(f)))
        t = max(0.0, min(1.0, f - k))
        return road_b[k] * (1 - t) + road_b[k + 1] * t

    # Buildings.
    out_b = []
    dropped_close = 0
    for el in load(blds_path):
        if el.get("type") != "way" or "geometry" not in el:
            continue
        tags = el.get("tags", {})
        pts = [to_game(*project(g["lat"], g["lon"], lat0, lon0)) for g in el["geometry"]]
        pts = [(a - a_min + STRIP_START, b - b0) for a, b in pts]
        if len(pts) < 4:
            continue
        rect = min_rect(pts)
        if rect is None:
            continue
        cx, cz, w, d, yaw = rect
        area = w * d
        name = clean_name(tags.get("name", ""))
        if area < MIN_AREA and not name:
            continue
        if cx < STRIP_START - 150 or cx > STRIP_START + (a_max - a_min) + 150:
            continue
        lat_c = cz - road_at(cx - STRIP_START + a_min)
        if abs(lat_c) > MAX_SETBACK:
            continue
        # Skip anything that reaches into the road corridor (overpasses, bridges, frontage),
        # including buildings that straddle the road.
        lats = [b - road_at(a - STRIP_START + a_min) for a, b in pts]
        if min(lats) < KEEP_CLEAR and max(lats) > -KEEP_CLEAR:
            dropped_close += 1
            continue
        h = min(parse_height(tags, area), 160.0)
        out_b.append((cx, cz, w, d, yaw, h, name or "-"))

    out_b.sort(key=lambda b: b[0])
    # Numbers and cleaned names only: nothing else from the download reaches the map file.
    with open(out_path, "w") as f:
        f.write("# ClownPunk map: Las Vegas Strip (Tropicana Ave to the Wynn)\n")
        f.write("# Data (c) OpenStreetMap contributors, ODbL. Made by tools/osm_to_map.py\n")
        f.write(f"LEN {(a_max - a_min):.1f}\n")
        f.write("R " + " ".join(f"{v:.1f}" for v in road_b) + "\n")
        for cx, cz, w, d, yaw, h, name in out_b:
            f.write(f"B {cx:.1f} {cz:.1f} {w:.1f} {d:.1f} {yaw:.3f} {h:.0f} {name}\n")
    named = sum(1 for b in out_b if b[6] != "-")
    print(f"road: {n_samples} samples over {a_max - a_min:.0f} m; "
          f"max lateral swing {max(road_b) - min(road_b):.0f} m")
    print(f"buildings: {len(out_b)} kept ({named} named), {dropped_close} dropped for touching the road")


if __name__ == "__main__":
    if len(sys.argv) != 4:
        sys.exit(__doc__)
    main(*sys.argv[1:])
