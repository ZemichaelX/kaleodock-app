# Data from others

What the app carries or fetches that someone else made, and the terms.

## When a service changes its answer

The app has no telemetry, so nobody tells us. `.github/workflows/services.yml` asks each service that needs no sign-in once a day at 04:43 UTC, or by hand, and reads the answers with the app's own code (`crates/core/examples/services.rs`). It goes red with one line that names the service, what is missing and the widgets that show it.

- Asked, one request each and one after the other: MET Norway for New York, the ECB's file, Wikipedia's list for the day, the page of GitHub where a device code is typed, and Netlify's address for the sites, which has to answer that it wants a sign-in. Nothing is tried again, forks ask nothing, and the User-Agent is the app's.
- Not asked: what needs a sign-in (GitHub's and Netlify's answers themselves), Vercel (hidden), and the feeds, pages, calendars and servers a user adds.
- The public holidays need no question: they are a list in the app.
- The answers are kept with the run for 14 days, to see what changed.
- GitHub runs a schedule from the default branch only, and stops it after 60 days without a commit in a public repository.

What the user sees meanwhile. The last good numbers stay, with their age; nothing is shown that the service didn't say.

| The answer | The widget |
| --- | --- |
| Whole data in a form we don't know, three times in a row | "Update due, 2 h old". Without numbers to keep: "MET Norway changed its answers. Kaleo Dock needs an update." |
| The same, once or twice; nothing; a web page; data that breaks off | "No answer, 2 h old", or "MET Norway had a problem. Trying again soon." |
| Data that was made long ago (a forecast over a day, rates over six days) | Its own age, "3 d old", or the rates' date, however new the answer is |
| One value missing, in another unit, or one that can't be | That value is left out: no 0% for a chance of rain MET doesn't give, no clear sky for a word we don't know |

An old answer never replaces a newer one. Readings are kept in memory only, so after a restart there are words and no old numbers.

## Not every PC at once

No service should get the questions of every PC in the same minute. So each PC draws a number of its own at each start (`Clock::turn`; nothing about the PC goes into it, and it is never sent), and asks at its own part of a time:

- On this day: some time in the first four hours after the PC's midnight. Until then yesterday's list stays, with its date.
- The ECB: within 90 minutes after 15:15 UTC on a working day.
- MET Norway: within 10 minutes after the last answer's `Expires`.
- Everything else goes by when the widget was first seen: every so many minutes from then, or when the user asks.
- With nothing to show, a widget asks at once.

## MET Norway weather (Weather, Hourly forecast, 5-day forecast, UV index, Wind)

- Locationforecast 2.0, `complete`, from api.met.no. Asked only while one of these widgets is on. Widgets that show the same city share one request.
- Licence: CC BY 4.0 (data) and NLOD. Credit: every L size shows "Weather: MET Norway", as Figma does.
- Terms we follow (api.met.no/doc/TermsOfService):
  - An identifying User-Agent: `KaleoDock/<version> (+https://kaleodock.com; support@kaleodock.com)`. Product contacts only, never the user's.
  - Positions to 4 decimals at most.
  - No new request before the last answer's `Expires`, each PC up to 10 minutes after it, and never more than once in 10 minutes per place. Each request carries `If-Modified-Since`.
  - After a refusal, wait 2 minutes; after 429 (too many), 12.
- What is sent: the city's latitude and longitude, nothing else.
- Some values are missing in some places (MET's data model page says so): gusts are seldom given outside the Nordic countries. The widgets then show the day's strongest wind, or say that MET has none.
- The UV index is MET's value for a clear sky. The L size says so.

## GeoNames cities (Weather widget's city search)

- crates/core/data/cities.tsv and countries.tsv: cities of 15,000 people or more and country names, from GeoNames (geonames.org), by way of the geonamescache package (MIT). Made by scripts/gen-cities.py.
- Licence: CC BY 4.0. Credit belongs in the app's About page when Settings lands.
- The search runs on the PC: nothing typed goes online.

## GitHub (GitHub streak, PRs, CI and stars, Build status)

- GraphQL and REST APIs at api.github.com, and signing in at github.com with a device code. The user signs in to their own account; the app is a GitHub App with read-only permissions (Metadata, Pull requests, Checks, Commit statuses, Actions). No client secret is used or shipped.
- Terms: GitHub Terms of Service, section H, API Terms (docs.github.com/en/site-policy/github-terms/github-terms-of-service). They allow paid apps; what they forbid is excessive use, sharing tokens to get round rate limits, and spam. Read 22 Dec 2026.
- Asked only while a signed-in GitHub widget can be seen. At most: streak and stars every 30 minutes, repositories every 5, pull requests every 3, CI and Build status every 2 (every 30 seconds while a run is going). The branches Build status offers are read from the repository's latest 50 runs, so it needs no permission to read code; at most every 5 minutes, and only while the user picks one. Widgets that show the same thing share one request.
- After a refusal the wait doubles; `Retry-After` and `X-RateLimit-Reset` are kept to.
- What is sent: the user's own token, to GitHub only, and the name of the repository, and its branch, that GitHub CI or Build status watches. A User-Agent with product contacts only.
- A build without the app's client ID (`KALEO_GITHUB_CLIENT_ID`) leaves these widgets out: nobody could sign in.
- The token is kept in Windows Credential Manager as `KaleoDock/github/account`, and deleted on Disconnect.
- GitHub's mark (src/widgets/online/logos.tsx) is GitHub's trademark, drawn unaltered in ink to say whose data it is.

## European Central Bank (Exchange rates, Currency converter)

- The euro foreign exchange reference rates, one XML file with the last 90 days: www.ecb.europa.eu/stats/eurofxref/eurofxref-hist-90d.xml. No account, no key. Both widgets share one request.
- Terms (www.ecb.europa.eu/services/using-our-site/disclaimer): free use of what is on the site, as long as it is reproduced accurately and the ECB is named as the source. Whoever sells something with it in must also tell buyers that it is free on the ECB's site, before they pay and each time they see it. Read through a search engine's excerpt on 22 Dec 2026; to be read in full before launch.
- What we do for that: every size names the ECB, online or not, and the name opens its page of the rates (www.ecb.europa.eu/stats/policy_and_exchange_rates/euro_reference_exchange_rates). Both L sizes say "free at ecb.europa.eu", and so does the tooltip on the name at S and M. The page where Kaleo Dock is sold has to say it too (for the owner).
- Every pair without the euro is worked out from two of the ECB's rates. The rates are for information, not for trading; the tooltip says so.
- Asked only while one of these widgets can be seen, once a working day, after new rates are due (about 16:00 in Frankfurt), each PC at its own time from 15:15 to 16:45 UTC. Every hour for three hours if they are late, every six on a holiday. After a refusal the wait starts at 15 minutes and doubles up to an hour.
- What is sent: the file's address and a User-Agent with product contacts only. The amount and the currencies stay on the PC.

## Vercel (Vercel deploys)

- The REST API at api.vercel.com, with a token the user makes in their own Vercel account and pastes. Read: teams, projects, and a project's latest deployments. The app only reads.
- Vercel has no read-only kind of token. A token can be held to one team or project and given an end date; the Connect card asks for one held to a team.
- Terms: Vercel's API terms have a line against developers who ask users for their tokens. Here the token goes from the user's PC to Vercel only and never reaches us, but the owner decided on 22 Dec 2026 not to ask for one. Terms, limits (500 requests a minute) and the sign-in pages below were read through a search engine's excerpts on 22 Dec 2026.
- Hidden until after launch, by the owner's choice: the menu and the widget library leave it out (`WidgetKind::offered`), so nothing here goes online. Its sign-in needs a server-side exchange we haven't built: a Vercel integration (vercel.com/docs/integrations/create-integration) trades the code for a token with a client secret, which an app on the user's PC can't keep.
- Asked only while the widget can be seen: deployments every 2 minutes, every 30 seconds while one is running; projects at most every 10 minutes, until one is picked or while the user picks. After a refusal the wait doubles; `Retry-After` and `X-RateLimit-Reset` are kept to.
- What is sent: the token, to Vercel only, and the project's and team's IDs. A User-Agent with product contacts only.
- The token is kept in Windows Credential Manager as `KaleoDock/vercel/token`, and deleted on Disconnect and on uninstall.
- Vercel's triangle (src/widgets/online/logos.tsx) is Vercel's trademark, drawn unaltered in ink to say whose data it is.

## Netlify (Netlify deploys)

- The REST API at api.netlify.com, after a sign-in in the browser. Read: the user's sites, and a site's latest deploys. The app only reads.
- Signing in: the way Netlify's own command line does it. The app asks for a ticket with its public client ID (the build variable `KALEO_NETLIFY_CLIENT_ID`), the user says yes on app.netlify.com, and the app trades the ticket for a token. No client secret, no server on the PC. Netlify documents no PKCE; its redirect to localhost would put the token in an address.
- A build without that client ID hides the widget (`WidgetKind::offered`): not listed, and it can't be added.
- Netlify's tokens have no scopes: one can do what the user can.
- Asked only while the widget can be seen: deploys every 2 minutes, every 30 seconds while one is running; sites at most every 10 minutes. During a sign-in the ticket is looked at every 3 seconds, for 10 minutes at most. After a refusal the wait doubles.
- What is sent: the token, to Netlify only, and the site's ID. A User-Agent with product contacts only.
- The token is kept in Windows Credential Manager as `KaleoDock/netlify/account`, and deleted on Disconnect and on uninstall.
- Netlify's mark (src/widgets/online/logos.tsx) is Netlify's trademark, drawn in its own colours.

## OBS Studio (Live timer, Bitrate, Dropped frames, Recording)

- obs-websocket 5, the server OBS has built in (github.com/obsproject/obs-websocket, GPL-2.0). The app talks to it over its public protocol and carries none of its code.
- It never leaves the PC: every connection goes to 127.0.0.1.
- Its figures are asked only while an OBS widget can be seen: every 2 seconds while streaming or recording, every 5 while not, every 10 while OBS is closed. The connection closes about a minute after the last look.
- While a Live timer is out, seen or not, one more connection stays open and OBS tells it when a stream starts or stops (`StreamStateChanged`); nothing is asked over it after the first look. While OBS is closed it is tried once a minute. Only the longest stream's length is kept, in `streams.json` in the app's folder.
- The password is kept in Windows Credential Manager as `KaleoDock/obs/server`, and deleted on Disconnect. It is never sent: OBS gets a hash, as its protocol asks.
- Live timer reads OBS and what the widget itself saw (the longest stream), nothing from Twitch. The scene's name is only drawn: it is not logged or kept.
- The stream key is never read. OBS' stream settings, which hold it, are not asked for.
- "OBS" is used as the program's name only. No OBS logo is carried.
- tungstenite (the WebSocket library): MIT or Apache-2.0.

## Feeds and pages the user adds (RSS feed, Headlines, Read later)

- No service of ours or anyone's in between: the app reads the RSS or Atom address the user pasted, straight from that site. No news source is suggested or built in, so there is no news provider whose terms we take on. Publishing a feed is an offer to read it with a feed reader; what each site allows is between it and the user, as in any reader.
- Shown of a story: its headline, the feed's name and its time, with a link to the page. Never its text or pictures.
- Each feed is asked at most every 30 minutes, less often if its `ttl` asks for that, with `If-None-Match` and `If-Modified-Since`, and only while such a widget can be seen. `Retry-After` is kept to; after a refusal the wait doubles.
- Read later reads each saved page once, for its title and its length. The page isn't kept.
- What is sent: the address, and a User-Agent with product contacts only. Always over https, no cookies.
- The list of feeds and links stays on this PC, in the widget's own storage. It is never logged.
- quick-xml (reads the feeds): MIT.

## The user's calendar (Next event, Calendar - Today, Week agenda, Join meeting)

- What it is: the secret iCal address of the user's own calendar, which they paste. Google Calendar and Outlook both offer one. No sign-in, no key, no API.
- What the app reads: the events of the next week, with their titles, times, places, notes, call links, and the names and answers of the people who were asked. All of it stays on the PC. The address and the events are never logged.
- How often: every 15 minutes, and only while something shows the events: a calendar widget, Do Not Disturb at M or L ("until the event ends"), the Island's Next event or the meeting Smart moment. Once nothing does, nothing is asked and the events are forgotten; the address stays until the user removes the calendar. If its file can't be deleted then, the widgets say so, the address isn't used again, and every start tries again.
- Calls: the app looks for a link of a known call service (Google Meet, Zoom, Teams, Webex and others) in the event, and opens it in the browser when the user presses Join. It calls none of those services, shows no logo of theirs, and doesn't know who is in a call.

## Wikipedia (On this day)

- API: `https://en.wikipedia.org/api/rest_v1/feed/onthisday/selected/{month}/{day}`, the list Wikipedia's editors keep for the front page. No account, no key.
- Licence: the text is CC BY-SA 4.0, which allows commercial use with credit and a link. The widget says "From Wikipedia, CC BY-SA 4.0" at L, and in the tip and Narrator's words of every event at every size. Pressing an event opens its article.
- What is changed: notes on a picture, such as "(pictured)", are left out, and long texts end in an ellipsis. Pictures aren't used: each has its own licence.
- Terms: Wikimedia's User-Agent policy, API access policy and rate limits, read by the orchestrator on 24 Dec 2026. What they ask, and what we do:
  - A User-Agent with the app's name, its version and a contact, as an address or an email. Ours has both.
  - Requests one after another. The widget makes one a day, while it is out.
  - 200 requests a minute with a proper User-Agent, 10 without one. The pages don't say whether the 200 are for each PC or for everyone with the same User-Agent, so we plan for the second: each PC asks at a time of its own in the four hours after its midnight. Until then, and while Wikipedia doesn't answer, the last list stays, with its date.
  - A 429 is waited out, as long as it says.

## GitHub Releases (wallpapers)

- Not built into anything the user can reach yet. The library's other wallpapers are files of one release on github.com/ZemichaelX/kaleodock-releases (docs/wallpapers.md). No account, no key, no API: a plain download, as a browser makes it.
- Terms: GitHub's Acceptable Use Policies, section 9, and "About releases", read by the orchestrator on 24 Dec 2026. A release has no limit on its size or its bandwidth, and a file must be under 2 GiB. GitHub may slow down or stop an account whose use is far above others'. So releases are fine for the installer and the wallpapers, and moving away has to stay cheap.
- To move the wallpapers to another host: `RELEASE` and `FILE_HOSTS`, one under the other in crates/core/src/wallpapers/library.rs, and an update. The release script reads the address from there. The installer's and the update's addresses are variables of the build.
- Asked only when the user picks a wallpaper that isn't on the PC, one file at a time, never again by itself after a failure. Looking at the list asks nothing: its small pictures come with the installer.
- A redirect is followed only to release-assets.githubusercontent.com or objects.githubusercontent.com, over https, three times at most.
- What is sent: the file's address. The app adds no cookie, no key, no User-Agent and nothing about the user or the PC. GitHub sees the IP address, as with any download.
- A file is kept only if its size and SHA-256 are those in the list the installer brought (crates/core/src/wallpapers/library.json). Downloads go to `%LOCALAPPDATA%\KaleoDock\wallpapers`, which uninstall removes.
- The wallpapers in this repository are gradients for the tests only, made by scripts/gen-test-wallpapers.py. A build without the owner's pack has none, and the pack never goes in this repository.

## Pings (Latency)

- What goes out: Windows' own ping (ICMP, 32 fixed bytes) to the one server the user typed. No server is built in, and nothing is sent to anyone else but the name lookup Windows does.
- How often: every 5 seconds while the widget can be seen, every 30 when the server doesn't answer. Two pings when a server is added.
- What is kept: the last five minutes, in memory. The server's address stays on the PC and is never logged.

## Public holidays (Holidays widget)

- src/widgets/local/holidays.json: public holidays of 246 regions, 2026 to 2035, from the holidays package 0.111 (github.com/vacanza/holidays). Made by scripts/gen-holidays.py.
- Holidays that follow the moon are the package's best estimate.
- The list is read on the PC: nothing goes online.
- Licence: MIT. Its notice:

```
Copyright (c) Vacanza Team and individual contributors (see CONTRIBUTORS file)
Copyright (c) dr-prodigy <dr.prodigy.github@gmail.com>, 2017-2023
Copyright (c) ryanss <ryanssdev@icloud.com>, 2014-2017

All rights reserved.

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
THE SOFTWARE.
```

## Quotes (Quote of the day widget)

- src/widgets/local/quotes.json: 366 quotes from 40 works in the public domain, each word for word from the Standard Ebooks edition (standardebooks.org), with its author and work.
- Writers: Emerson, Thoreau, Seneca, Epictetus, Marcus Aurelius, Laozi, Gibran, George Eliot, Charlotte Brontë, Louisa May Alcott, L. M. Montgomery and Jane Austen. Translators: Aubrey Stewart (Seneca), George Long (Epictetus, Marcus Aurelius), James Legge (Laozi).
- Licence: Standard Ebooks dedicates its editions to the public domain (CC0 1.0). No credit is asked for; the widget names the author and work.
- The words of Word of the day (src/widgets/local/words.json), with their meanings, sentences and origins, were written for the app.
- Both lists are read on the PC: nothing goes online.
