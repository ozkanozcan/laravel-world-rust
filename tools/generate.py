#!/usr/bin/env python3
"""Generate the embedded data files in `data/` from GeoNames and the Unicode CLDR.

Run it with isolated mode so nothing in the working directory is imported:

    python3 -I tools/generate.py --raw-dir /path/to/empty-or-cache-dir

Sources (the only ones this crate uses):

  - GeoNames (CC BY 4.0): countryInfo.txt, admin1CodesASCII.txt, cities15000.zip, and cities500.zip (read only to
    derive each country's time zones, its rows are not embedded). https://download.geonames.org/export/dump/
  - Unicode CLDR (Unicode License V3): cldr-localenames-full, territory names.
    https://github.com/unicode-org/cldr-json (npm package `cldr-localenames-full`)

Downloads are untrusted data: they are only parsed, never executed, and every size is capped.
Use `--offline` to reuse the files already in the raw directory.

Output (zlib, level 9, tab separated, UTF-8, one record per line, no header unless noted):

  data/countries.tsv.z   alpha2 alpha3 numeric name capital continent currency_code currency_name phone tld
                         languages area population geonameid postal_format neighbours timezones
  data/names.tsv.z       first line: "alpha2" and the locale codes; then alpha2 and one name per locale
  data/states.tsv.z      country admin1_code name ascii_name geonameid
  data/cities.tsv.z      geonameid name ascii_name lat lon population country admin1_code feature_code timezone
  data/VERSION           source dates and counts

Countries without a CLDR English name (the retired codes AN and CS) are dropped, with their states and cities.
"""

import argparse
import datetime
import email.utils
import io
import json
import os
import sys
import tarfile
import urllib.request
import zipfile
import zlib

GEONAMES = "https://download.geonames.org/export/dump/"
CLDR_PACKAGE = "https://registry.npmjs.org/cldr-localenames-full/-/cldr-localenames-full-{v}.tgz"
CLDR_LATEST = "https://registry.npmjs.org/cldr-localenames-full/latest"

LOCALES = [
    "en", "tr", "de", "fr", "es", "it", "pt", "nl", "ru", "ar", "zh", "ja", "ko", "pl", "sv", "id", "hi", "uk",
    "cs", "el", "fa", "he", "vi", "da",
]

CAP = {
    "countryInfo.txt": 1 << 20,
    "admin1CodesASCII.txt": 4 << 20,
    "cities15000.zip": 16 << 20,
    "cities500.zip": 64 << 20,
    "cldr.tgz": 64 << 20,
}


def fetch(url, path, cap):
    request = urllib.request.Request(url, headers={"User-Agent": "laravel-world-data-generator"})
    with urllib.request.urlopen(request, timeout=120) as response:
        modified = response.headers.get("Last-Modified")
        size = 0
        with open(path, "wb") as out:
            while True:
                chunk = response.read(1 << 16)
                if not chunk:
                    break
                size += len(chunk)
                if size > cap:
                    raise SystemExit(f"{url}: larger than {cap} bytes, refusing")
                out.write(chunk)
    return modified


def clean(value):
    return value.replace("\t", " ").replace("\n", " ").replace("\r", " ").strip()


def read_text(path):
    with open(path, "rb") as handle:
        return handle.read().decode("utf-8")


def read_zip_text(path, member):
    with zipfile.ZipFile(path) as archive:
        info = archive.getinfo(member)
        if info.file_size > 400 << 20:
            raise SystemExit(f"{member}: unexpectedly large")
        return archive.read(member).decode("utf-8")


def write_z(path, text):
    with open(path, "wb") as out:
        out.write(zlib.compress(text.encode("utf-8"), 9))


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--raw-dir", required=True, help="where raw downloads are kept")
    parser.add_argument("--out", default=os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "data"))
    parser.add_argument("--offline", action="store_true", help="do not download, use the raw directory as is")
    args = parser.parse_args()

    raw = os.path.abspath(args.raw_dir)
    out = os.path.abspath(args.out)
    os.makedirs(raw, exist_ok=True)
    os.makedirs(out, exist_ok=True)

    dates = {}
    if not args.offline:
        for name in ("countryInfo.txt", "admin1CodesASCII.txt", "cities15000.zip", "cities500.zip"):
            dates[name] = fetch(GEONAMES + name, os.path.join(raw, name), CAP[name])
        with urllib.request.urlopen(CLDR_LATEST, timeout=60) as response:
            version = json.loads(response.read(1 << 20))["version"]
        fetch(CLDR_PACKAGE.format(v=version), os.path.join(raw, "cldr.tgz"), CAP["cldr.tgz"])
        with open(os.path.join(raw, "cldr.version"), "w") as handle:
            handle.write(version)
        with open(os.path.join(raw, "dates.json"), "w") as handle:
            json.dump(dates, handle)
    else:
        with open(os.path.join(raw, "cldr.version")) as handle:
            version = handle.read().strip()
        with open(os.path.join(raw, "dates.json")) as handle:
            dates = json.load(handle)

    def http_date(name):
        value = dates.get(name)
        if not value:
            return "unknown"
        return email.utils.parsedate_to_datetime(value).date().isoformat()

    # --- Time zones per country, from the small-city list. Ordered by population, biggest zone first.
    zone_pop = {}
    for line in read_zip_text(os.path.join(raw, "cities500.zip"), "cities500.txt").splitlines():
        cols = line.split("\t")
        if len(cols) < 19 or not cols[17]:
            continue
        zones = zone_pop.setdefault(cols[8], {})
        zones[cols[17]] = zones.get(cols[17], 0) + int(cols[14] or 0) + 1
    # --- CLDR names
    names = {}
    with tarfile.open(os.path.join(raw, "cldr.tgz"), "r:gz") as tar:
        for locale in LOCALES:
            member = tar.getmember(f"package/main/{locale}/territories.json")
            if member.size > 8 << 20:
                raise SystemExit("territories.json is unexpectedly large")
            data = json.load(tar.extractfile(member))
            names[locale] = data["main"][locale]["localeDisplayNames"]["territories"]
        license_text = tar.extractfile("package/LICENSE").read().decode("utf-8")
    with open(os.path.join(raw, "cldr-LICENSE.txt"), "w", encoding="utf-8") as handle:
        handle.write(license_text)

    # --- Countries
    countries = []
    for line in read_text(os.path.join(raw, "countryInfo.txt")).splitlines():
        if not line or line.startswith("#"):
            continue
        c = line.split("\t")
        c += [""] * (19 - len(c))
        alpha2 = c[0]
        if not names["en"].get(alpha2):
            # Retired codes (AN, CS) have no CLDR name in any language; they are not countries any more.
            print("dropping retired code", alpha2, file=sys.stderr)
            continue
        zones = zone_pop.get(alpha2, {})
        ordered = sorted(zones, key=lambda z: (-zones[z], z))
        # c: 0 iso, 1 iso3, 2 numeric, 3 fips, 4 name, 5 capital, 6 area, 7 population, 8 continent, 9 tld,
        #    10 currency code, 11 currency name, 12 phone, 13 postal format, 14 postal regex, 15 languages,
        #    16 geonameid, 17 neighbours, 18 equivalent fips
        phone = c[12].replace("+", "").replace(" ", "")
        row = [
            alpha2, c[1], c[2], c[4], c[5], c[8], c[10], c[11], phone, c[9], c[15], c[6], c[7], c[16], c[13],
            c[17], ";".join(ordered),
        ]
        countries.append([clean(v) for v in row])
    countries.sort(key=lambda r: r[0])
    known = {r[0] for r in countries}
    write_z(os.path.join(out, "countries.tsv.z"), "\n".join("\t".join(r) for r in countries) + "\n")

    # --- Localized names
    lines = ["\t".join(["alpha2"] + LOCALES)]
    for row in countries:
        code = row[0]
        lines.append("\t".join([code] + [clean(names[locale].get(code, "")) for locale in LOCALES]))
    write_z(os.path.join(out, "names.tsv.z"), "\n".join(lines) + "\n")

    # --- States (GeoNames admin1)
    states = []
    for line in read_text(os.path.join(raw, "admin1CodesASCII.txt")).splitlines():
        cols = line.split("\t")
        if len(cols) < 4 or "." not in cols[0]:
            continue
        country, code = cols[0].split(".", 1)
        if country not in known:
            continue
        states.append([country, code, clean(cols[1]), clean(cols[2]), cols[3]])
    states.sort(key=lambda r: (r[0], r[1]))
    write_z(os.path.join(out, "states.tsv.z"), "\n".join("\t".join(r) for r in states) + "\n")

    # --- Cities
    cities = []
    for line in read_zip_text(os.path.join(raw, "cities15000.zip"), "cities15000.txt").splitlines():
        c = line.split("\t")
        if len(c) < 19 or c[8] not in known:
            continue
        admin1 = "" if c[10] == "00" else c[10]  # "00" means no first-level division
        cities.append([c[0], clean(c[1]), clean(c[2]), c[4], c[5], c[14] or "0", c[8], admin1, c[7], clean(c[17])])
    cities.sort(key=lambda r: (r[6], r[7], r[2].lower(), int(r[0])))
    write_z(os.path.join(out, "cities.tsv.z"), "\n".join("\t".join(r) for r in cities) + "\n")

    version_text = (
        "geonames_country_info={}\ngeonames_admin1={}\ngeonames_cities15000={}\ngeonames_cities500_timezones={}\n"
        "cldr_localenames_full={}\nlocales={}\ngenerated={}\n"
        "rows_countries={}\nrows_states={}\nrows_cities={}\n"
    ).format(
        http_date("countryInfo.txt"), http_date("admin1CodesASCII.txt"), http_date("cities15000.zip"),
        http_date("cities500.zip"), version, ",".join(LOCALES), datetime.date.today().isoformat(),
        len(countries), len(states), len(cities),
    )
    with open(os.path.join(out, "VERSION"), "w") as handle:
        handle.write(version_text)
    print(version_text)


if __name__ == "__main__":
    sys.exit(main())
