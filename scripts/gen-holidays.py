"""Generates src/widgets/local/holidays.json: public holidays by region, for
the Holidays widget, which works offline.

Run: pip install holidays==0.111 && python scripts/gen-holidays.py

The dates come from the `holidays` package (MIT, github.com/vacanza/holidays).
Holidays that follow the moon are its best estimate. Raise LAST in a release
well before it is reached.

Per region, a list of [name, dates]: "1225" is that day every year; else one
part per year from FIRST, split by ",", each the days of that year split by
"/" (empty in a year without it).
"""

import json
import re
from datetime import timedelta
from pathlib import Path

import holidays
from dateutil.easter import easter

FIRST, LAST = 2026, 2035
YEARS = range(FIRST, LAST + 1)

# Holidays of a country's largest part, where the country as a whole leaves out ones most people have.
PART = {"GB": "ENG"}

# As people say them.
NAMES = {
    "US": {
        "Washington's Birthday": "Presidents' Day",
        "Juneteenth National Independence Day": "Juneteenth",
    },
    "GB": {"May Day": "Early May bank holiday", "Spring Bank Holiday": "Spring bank holiday", "Late Summer Bank Holiday": "Summer bank holiday"},
}


# Spelled as in the US: its territories too.
US_SPELLING = {"US", "AS", "GU", "MP", "PR", "UM", "VI"}

# Days before Easter the package leaves out in some years.
EASTER = {"HK": {"Good Friday": 2, "The day following Good Friday": 1}}


def tidy(code, name):
    """The holiday's name, and whether it is a day off in place of one."""
    name = re.sub(r"\s*\((estimated|.*, estimated)\)", "", name).strip()
    if re.match(r"(Day off|Substitut|Bridge)", name) and "from" in name:
        return None, False
    stands_in = bool(re.search(r"\((observed|in lieu|substitute day)\)$", name)) or name.startswith(("Alternative holiday for ", "Substitute holiday for ", "Day off for "))
    name = re.sub(r"\s*\([^)]*\)", "", name)
    name = re.sub(r"^(Alternative|Substitute) holiday for |^Day off for |^The second day of ", "", name)
    name = re.sub(r"^The day preceding ", "Day before ", name)
    name = NAMES.get(code, {}).get(name, name)
    if code not in US_SPELLING:
        name = name.replace("Labor", "Labour")
    return name, stands_in


def region(code):
    made = holidays.country_holidays(code, subdiv=PART.get(code), years=YEARS, language=None)
    spoken = made.supported_languages or ()
    english = next((one for one in ("en_US", "en_GB", "en") if one in spoken), None)
    if english:
        made = holidays.country_holidays(code, subdiv=PART.get(code), years=YEARS, language=english)
    by_name = {}
    last = {}
    for day in sorted(made):
        if day.year not in YEARS:
            continue
        for said in made.get_list(day):
            name, stands_in = tidy(code, said)
            if name is None:
                continue
            # A holiday of several days is told once, on its first. The day
            # itself is told after a day off the day before it.
            was, stood_in = last.get(name, (None, False))
            run = was is not None and (day - was).days == 1 and (stands_in or not stood_in)
            last[name] = (day, stands_in)
            if run:
                continue
            key = f"{name} (observed)" if stands_in else name
            by_name.setdefault(key, {}).setdefault(day.year, []).append(f"{day:%m%d}")
    for name, before in EASTER.get(code, {}).items():
        by_name[name] = {year: [f"{easter(year) - timedelta(days=before):%m%d}"] for year in YEARS}
    rows = []
    for name, years in by_name.items():
        each = ["/".join(years.get(year, [])) for year in YEARS]
        rows.append([name, each[0] if len(set(each)) == 1 else ",".join(each)])
    return rows


def main():
    codes = sorted(code for code in holidays.list_supported_countries(include_aliases=False) if re.fullmatch(r"[A-Z]{2}", code))
    table = {code: rows for code in codes if (rows := region(code))}
    out = Path(__file__).parent.parent / "src/widgets/local/holidays.json"
    lines = ",\n".join(f"{json.dumps(code)}:{json.dumps(rows, ensure_ascii=False, separators=(',', ':'))}" for code, rows in table.items())
    out.write_text(f'{{"first":{FIRST},"last":{LAST},"regions":{{\n{lines}\n}}}}\n', encoding="utf-8")
    print(f"{out.name}: {len(table)} regions, {out.stat().st_size // 1024} KB")


if __name__ == "__main__":
    main()
