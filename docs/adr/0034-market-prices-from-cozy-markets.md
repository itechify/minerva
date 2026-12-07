---
status: accepted
---

# Market prices from Cozy Markets

maplestory.market, the source of the Item Card's Going rate and Cheapest now (ADR 0030), paused in late November 2026. [Cozy Markets](https://cozy.markets) reads players' shops in the Free Market and publishes each item's usual price per game world. Its free Data API (`https://cozy.markets/trade-api/dev/v1`) gives a world's whole file in one response, refreshed every 6 hours, with a key its admins approve by hand. They approved one for Minerva. The Going rate now comes from Cozy Markets, and maplestory.market is dropped. ADR 0030's design otherwise stands: the Worker holds the key, the app asks it for a few items at a time, and the answers live in memory only.

## The decision

- **One figure, the Going rate:** Cozy Markets' `usual`, the median of what the item sold for (`basis: sold`) or of what it was listed for (`listed`), over a `window` of a day, 3 days or a week. Cozy Markets' docs don't say when it picks which. Its tooltip gives that, the week's sales and listings, and when Cozy Markets made the file. Cozy Markets has no cheapest-listing figure, so **Cheapest now goes**. Cozy Markets gives each item's game ID (`game_id`), which is what Minerva keys items by. An item with no `game_id`, or a `usual` of 0 (arrows), is left out. A card with nothing for its item says "No price". "None listed" goes, as Cozy Markets doesn't say why an item has no price.
- **A World in the Settings window**, Windia or Zenith, saved with the settings. Without one, Windia, which Cozy Markets also gives by default. Each ask names the world (`GET /api/prices?world=…&ids=…`). Picking another drops every figure held, so a Windia price never shows for Zenith.
- **The Worker pulls a world's file once Cozy Markets says the next is due**, 10 minutes after its `next_update_at`, when a read finds it so, and at most once every 5 minutes while the file is late or Cozy Markets can't be reached. That is about 4 requests a day per world. The key is `COZY_API_KEY`. Each world's file is kept whole in its `market_pulls` row (`cozy:windia`, `cozy:zenith`), keyed by `game_id`, with the time Cozy Markets made it and the next is due (migration 0012). Only the documented figures are kept, and Cozy Markets' page number. The undocumented equipment fields (`clean_usual`, `avg_stats…`) aren't. A file naming another world than the one asked for is not kept.
- **The app asks again once the next file is due**, using the `nextAt` the Worker sends, and not again within 5 minutes. Without the wall clock, it asks again after an hour. ADR 0030's hourly re-ask would have asked every minute for most of each 6 hours.
- **The per-IP limit drops to 600 items in 10 minutes.** A world's file holds about 1,650 items. At 2,000 one address could copy it in 10 minutes, and Cozy Markets' rules ask that nobody share the whole set. A player reading shops still comes nowhere near it, since each item is asked for once per file.
- **Item pages go through the Worker.** Cozy Markets numbers its pages otherwise than the game. `GET /api/market-page/<game id>?world=…` redirects to the item's page from the kept file, or to Cozy Markets' items while it has none. The card's button and "Prices from Cozy Markets" link there, and so do a map's Map Loot items (ADR 0033). The core needs no Cozy Markets numbers, and maplestory.market's link code goes.
- **Credit:** "Prices from Cozy Markets" at the market section's foot, the card's credit line, and the panel's "Comparing with Cozy Markets' Going rate". The link back is optional under Cozy Markets' rules, but its reviewers look for one on the page named in the application, the FAQ's `#market-prices`.
- **Older apps:** `GET /api/market` stays and answers with no tables, so 0.19 and earlier say "Not available". Their Bug Reports still read: the old answer is kept as written (`Event::MarketAnswer`), and the new one is `Event::PriceAnswer`. A Deal Line saved as either of maplestory.market's figures names no line, so it is the Going rate. The settings and market prices keep their versions.

## Considered options

- **Keeping maplestory.market beside Cozy Markets, as a choice.** It is paused, and two sources would double the Worker and every row's wording for a site that may not come back.
- **Cozy Markets' item lookup (`/items/{id}`) per ask.** It takes Cozy Markets' own ID, not the game's, and would ask once for each item a player looks at, not 4 times a day per world.
- **The world read from the game.** Minerva reads the Status Bar and the minimap, neither of which names the world. A setting is enough for now.
- **Cozy Markets' item IDs sent to the app**, so it could link pages itself. That leaks a table the app doesn't otherwise need, and the redirect also serves the site.

## Consequences

- ADR 0031's overview now reports `market: { on, windia, zenith }`, each with `pulledAt`, `triedAt` and `nextAt`. Pull market prices pulls both worlds.
- maplestory.market's `market_pulls` rows (`prices`, `listed`) stay until a later migration deletes them. The Worker never reads them. The `MM_API_KEY` secret can go once this Worker is deployed.
