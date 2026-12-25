# Alpha reference

`alpha-r3/` contains the user-selected official alpha deployment: 35 runtime scripts, the entry HTML, English text, version and build metadata, and license files. Response URLs, capture timestamps, and SHA-256 hashes are recorded in [alpha-baseline.json](../docs/alpha-baseline.json).

Source: <https://kittensgame.com/alpha/>, captured on 2026-12-24. The original authors are bloodrizer / Nuclear Unicorn; see [license.txt](alpha-r3/license.txt). This directory supplies reference data for the local port.

`harness/declare.cjs` comes from upstream [test/declare.js](https://github.com/nuclear-unicorn/kittensgame/blob/6dee9c8ffe21eff60fc835ce18f48622c68920e7/test/declare.js) and provides Dojo class inheritance in Node. Its origin and fingerprint are also recorded in the baseline manifest.

`tools/reference.cjs` loads the original core, managers, and controllers in an isolated VM context. It uses the `kittensgame.com/alpha/` host and path, the entry page's `game` and `gamePage` globals, a fixed clock and random input, and lightweight DOM, jQuery, and network substitutes. Archived source executes the game rules; substitutes handle rendering and external requests.

`tools/fixtures.cjs` executes actions through the original controllers and managers. Each checkpoint records resources, price and effect caches, population, skills, research, season, and ticks. Tests explicitly seed advanced starting states; Rust integration tests separately cover fresh-game progression.

```sh
node tools/reference.cjs
node tools/fixtures.cjs --check
node tools/rules-fixtures.cjs --check
node tools/building-fixtures.cjs --check
node tools/job-fixtures.cjs --check
node tools/census-fixtures.cjs --check
node tools/policy-fixtures.cjs --check
node tools/hunting-fixtures.cjs --check
node tools/upgrade-fixtures.cjs --check
node tools/housing-confirmation-fixtures.cjs --check
node tools/trade-fixtures.cjs --check
node tools/religion-fixtures.cjs --check
node tools/prestige-fixtures.cjs --check
node tools/achievement-fixtures.cjs --check
node tools/challenge-fixtures.cjs --check
node tools/export-content.cjs --check
```

The complete content identifiers and effective feature flags are generated into [content-inventory.json](../docs/content-inventory.json). Coverage includes 17 opening scenarios; 180 population, production, policy, crafting, and queue scenarios; 360 building effect and change-entry checks across nine states; 144 job production checks across 16 upgrade combinations; 114 birth profiles and 48 leader trait combinations; 896 policy queries; 1287 Workshop upgrade queries; 100 hunting scenarios; and Iron Will queue housing confirmations. Another 144 scenarios cover trading, embassies, discovery, Elders, ambassador supply, and embassy queues, checking values, caches, and random draw order. Hunting also checks draw order. Production covers stock, capacity, rates, and conversion for all 60 resources, along with research flags, recipe state, engineer caches, and Workshop capacity caches. Industrial scenarios cover shortages, competing inputs, power deficits, automatic shutdown, yearly jams, and seasonal energy changes. Each system's implementation includes its manager update rules.

Network boundary: in the web game, `game.js`'s `Server.fetchBcoinPrice()` reads CoinGecko's `bitcoin.usd` in HODL mode and accepts only positive numbers. The default cached quote is 63918; the latest quote is stored in `server.bcoinPrice` and retained on request failure. Refreshes are scheduled every five minutes. The local version runs entirely offline and uses the saved HODL quote.
