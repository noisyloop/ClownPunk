#!/bin/bash
# Download the Las Vegas Strip (Tropicana Ave to the Wynn) from OpenStreetMap and
# convert it into data/vegas_strip.txt. Needs network access to an Overpass server.
# Change BBOX (south,west,north,east) to map a different stretch.
set -e
cd "$(dirname "$0")/.."
BBOX="${BBOX:-36.094,-115.186,36.134,-115.152}"
HOST="${OVERPASS:-https://overpass-api.de}"
tmp="$(mktemp -d)"
printf '[out:json][timeout:90];\nway["highway"~"^(motorway|trunk|primary|secondary|tertiary)$"](%s);\nout geom tags;\n' "$BBOX" > "$tmp/r.txt"
printf '[out:json][timeout:120];\nway["building"](%s);\nout geom tags;\n' "$BBOX" > "$tmp/b.txt"
curl -sf -m 150 -X POST "$HOST/api/interpreter" --data-urlencode data@"$tmp/r.txt" -o "$tmp/roads.json"
curl -sf -m 200 -X POST "$HOST/api/interpreter" --data-urlencode data@"$tmp/b.txt" -o "$tmp/buildings.json"
python3 -I tools/osm_to_map.py "$tmp/roads.json" "$tmp/buildings.json" data/vegas_strip.txt
rm -rf "$tmp"
