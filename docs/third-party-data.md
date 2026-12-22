# Data from others

What the app carries or fetches that someone else made, and the terms.

## MET Norway weather (Weather widget)

- Locationforecast 2.0, `complete`, from api.met.no. Asked only while a Weather widget is on.
- Licence: CC BY 4.0 (data) and NLOD. Credit: the L size shows "Weather: MET Norway", as Figma 62:105 does.
- Terms we follow (api.met.no/doc/TermsOfService):
  - An identifying User-Agent: `KaleoDock/<version> (+https://kaleodock.com; support@kaleodock.com)`. Product contacts only, never the user's.
  - Positions to 4 decimals at most.
  - No new request before the last answer's `Expires`, and never more than once in 10 minutes per place. Each request carries `If-Modified-Since`.
  - After a refusal, wait 2 minutes; after 429 (too many), 12.
- What is sent: the city's latitude and longitude, nothing else.

## GeoNames cities (Weather widget's city search)

- crates/core/data/cities.tsv and countries.tsv: cities of 15,000 people or more and country names, from GeoNames (geonames.org), by way of the geonamescache package (MIT). Made by scripts/gen-cities.py.
- Licence: CC BY 4.0. Credit belongs in the app's About page when Settings lands.
- The search runs on the PC: nothing typed goes online.
