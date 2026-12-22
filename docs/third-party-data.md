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

## GitHub (GitHub streak, PRs, CI and stars)

- GraphQL and REST APIs at api.github.com, and signing in at github.com with a device code. The user signs in to their own account; the app is a GitHub App with read-only permissions (Metadata, Pull requests, Checks, Commit statuses, Actions). No client secret is used or shipped.
- Terms: GitHub Terms of Service, section H, API Terms (docs.github.com/en/site-policy/github-terms/github-terms-of-service). They allow paid apps; what they forbid is excessive use, sharing tokens to get round rate limits, and spam. Read 22 Dec 2026.
- Asked only while a signed-in GitHub widget can be seen. At most: streak and stars every 30 minutes, repositories every 5, pull requests every 3, CI every 2 (every 30 seconds while a run is going). Widgets that show the same thing share one request.
- After a refusal the wait doubles; `Retry-After` and `X-RateLimit-Reset` are kept to.
- What is sent: the user's own token, to GitHub only, and the name of the repository a CI widget watches. A User-Agent with product contacts only.
- The token is kept in Windows Credential Manager as `KaleoDock/github/account`, and deleted on Disconnect.
- GitHub's mark (src/widgets/online/logos.tsx) is GitHub's trademark, drawn unaltered in ink to say whose data it is.
