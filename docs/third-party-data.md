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
