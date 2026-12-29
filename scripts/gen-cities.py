"""Writes crates/core/data/cities.tsv and countries.tsv for the Weather
widget's city search, from the geonamescache package's GeoNames data.

    pip download --no-deps geonamescache==3.0.2
    unzip geonamescache-3.0.2-py3-none-any.whl -d geonamescache-3.0.2
    python3 -I scripts/gen-cities.py geonamescache-3.0.2

Cities of 15,000 people or more, biggest first. The second column is the
name folded for search (no accents, lower case) when that differs from the
name in lower case.
"""

import json
import sys
import unicodedata
from pathlib import Path

DATA = Path(sys.argv[1]) / "geonamescache" / "data"
OUT = Path(__file__).resolve().parent.parent / "crates" / "core" / "data"


# As the core folds what is typed (search::fold), for the letters that city
# names have. A test there checks every row.
PLAIN = str.maketrans(
    {"đ": "d", "ð": "d", "ħ": "h", "ı": "i", "ł": "l", "ø": "o", "ŧ": "t"}
    | {"ß": "ss", "æ": "ae", "œ": "oe", "þ": "th", "·": None}
)


def fold(text: str) -> str:
    text = unicodedata.normalize("NFKD", text).lower()
    return "".join(ch for ch in text if not unicodedata.combining(ch)).translate(PLAIN)


cities = json.loads((DATA / "cities15000.json").read_text(encoding="utf-8"))
countries = json.loads((DATA / "countries.json").read_text(encoding="utf-8"))
rows = []
for city in sorted(cities.values(), key=lambda city: (-city["population"], city["geonameid"])):
    name = " ".join(city["name"].split())
    if not name:
        continue
    folded = fold(name)
    rows.append(
        "\t".join(
            [
                name,
                "" if folded == name.lower() else folded,
                city["countrycode"],
                f"{city['latitude']:.4f}",
                f"{city['longitude']:.4f}",
            ]
        )
    )
header = (
    "# Cities of 15,000 people or more, biggest first: name, name folded for\n"
    "# search when it differs, country, latitude, longitude. From GeoNames\n"
    "# (geonames.org), CC BY 4.0, by way of the geonamescache package (MIT).\n"
    "# Made by scripts/gen-cities.py.\n"
)
(OUT / "cities.tsv").write_text(header + "\n".join(rows) + "\n", encoding="utf-8", newline="\n")
names = "\n".join(f"{code}\t{country['name']}" for code, country in sorted(countries.items()))
(OUT / "countries.tsv").write_text(
    "# Country names by ISO code, from GeoNames (geonames.org), CC BY 4.0.\n# Made by scripts/gen-cities.py.\n"
    + names
    + "\n",
    encoding="utf-8",
    newline="\n",
)
print(f"{len(rows)} cities, {len(countries)} countries")
