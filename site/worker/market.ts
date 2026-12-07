// Cozy Markets' prices (ADR 0034), for the app's Item Card and Deal Finder. Only the Worker
// asks Cozy Markets, with its key (the COZY_API_KEY secret): it pulls each game world's usual
// prices whole (/usual-prices), once Cozy Markets says the next file is due, as a read finds
// that time passed, and keeps them. The app asks for a few items at a time (a card's, or a
// shop's), never the whole file, as Cozy Markets' rules ask. Without a key it never asks,
// and every read says it has nothing.
import { type Answer, badRequest, redirect } from "./http";
import { hash } from "./keys";
import { MARKET_ITEMS, limit } from "./rate-limits";

/** Cozy Markets' usual prices: every item's, for one world. */
const API = "https://cozy.markets/trade-api/dev/v1/usual-prices";

/** Cozy Markets, which the item pages are on. */
const SITE = "https://cozy.markets";

/** The game worlds Cozy Markets prices, each with its own Free Market. Windia is the one it
 *  gives without being told. */
export const WORLDS = ["windia", "zenith"] as const;
export type World = (typeof WORLDS)[number];

/** Each world's row in `market_pulls`. maplestory.market's ('prices', 'listed') are never read. */
const source = (world: World) => `cozy:${world}`;

/** How long after the next file is due the Worker waits before asking for it: Cozy Markets
 *  makes it a few minutes after the hour. */
export const DUE_AFTER_MS = 10 * 60_000;

/** How long after asking Cozy Markets for a world's file the Worker waits before asking again,
 *  whether it answered or not: while a file is late, or Cozy Markets can't be reached... */
export const ASK_AGAIN_MS = 5 * 60_000;

/** ...and once the file is an hour late (Cozy Markets stalled, or paused), an hour. */
export const LATE_MS = 60 * 60_000;

/** The most items one read may ask about: a shop's listings. */
export const MOST_IDS = 20;

/** The game's item IDs as numbers, `?ids=4010000,2070000`. */
const IDS = /^\d{1,9}(,\d{1,9}){0,19}$/;

/** `world` as a world Cozy Markets prices, or `null`. Without one, Windia. */
function worldOf(url: URL): World | null {
  const asked = url.searchParams.get("world") ?? "windia";
  return (WORLDS as readonly string[]).includes(asked) ? (asked as World) : null;
}

/** `GET /api/prices?world=…&ids=…`: Cozy Markets' figures for those items in that world, by
 *  their IDs: `usual`, `basis`, `window`, `listings` and `sales` as /usual-prices gives them.
 *  An item it has no usual price for is left out. `updatedAt` is when Cozy Markets made the
 *  file, and `nextAt` when its next one is due (ms since the Unix epoch); both `null`, and no
 *  items, while the world's file was never pulled. */
export async function readPrices(env: Env, request: Request, url: URL, now = Date.now()): Promise<Answer> {
  const world = worldOf(url);
  if (world === null) return badRequest(`world: one of ${WORLDS.join(", ")}`);
  const asked = url.searchParams.get("ids") ?? "";
  if (!IDS.test(asked)) return badRequest(`ids: up to ${MOST_IDS} item IDs, comma-separated`);
  const ids = [...new Set(asked.split(",").map(Number))];
  const ip = await hash(request.headers.get("cf-connecting-ip") ?? "unknown");
  const refused = await limit(env, `market:${ip}`, MARKET_ITEMS, ids.length);
  if (refused) return refused;
  const nothing = { status: 200, body: { world, updatedAt: null, nextAt: null, items: {} } };
  const key = env.COZY_API_KEY;
  if (!key) return nothing;
  await pullIfDue(env, key, world, now);
  const kept = await env.DB.prepare(READ_KEPT).bind(JSON.stringify(ids), source(world)).first<{ pulled_at: number; next_at: number; items: string }>();
  if (kept === null) return nothing;
  return { status: 200, body: { world, updatedAt: kept.pulled_at, nextAt: kept.next_at, items: JSON.parse(kept.items) } };
}

/** `GET /api/market?ids=…`, which apps before Cozy Markets ask maplestory.market's figures of:
 *  nothing, so they say the prices aren't available. */
export function readOldMarket(): Answer {
  return { status: 200, body: { prices: null, listed: null } };
}

/** A world's file kept (`?2`, its source), with the items asked about (`?1`, their IDs as a JSON
 *  list) picked out of it. D1 counts each item `json_each` steps over as a row read, so this
 *  looks each ID up in the file rather than stepping over its thousands of items. */
export const READ_KEPT = `SELECT pulled_at, next_at,
     (SELECT json_group_object(CAST(id.value AS TEXT), json_remove(json(json_extract(market_pulls.items, '$."' || id.value || '"')), '$.page'))
      FROM json_each(?1) AS id WHERE json_extract(market_pulls.items, '$."' || id.value || '"') IS NOT NULL) AS items
   FROM market_pulls WHERE source = ?2 AND items IS NOT NULL`;

/** `GET /api/market-page/<id>?world=…`: to the item's page on Cozy Markets, by the game's item
 *  ID, which Cozy Markets numbers its pages otherwise; to its items while the file kept has no
 *  usual price for it. The app's Item Card and a map's page link items here. */
export async function marketPage(env: Env, url: URL, id: string): Promise<Answer> {
  const world = worldOf(url) ?? "windia";
  const inWorld = world === "windia" ? "" : `?world=${world}`;
  if (!/^\d{1,9}$/.test(id)) return redirect(`${SITE}/items${inWorld}`);
  const kept = await env.DB.prepare(`SELECT json_extract(items, '$."' || ?1 || '".page') AS page FROM market_pulls WHERE source = ?2`)
    .bind(String(Number(id)), source(world))
    .first<{ page: number | null }>();
  return redirect(kept?.page == null ? `${SITE}/items${inWorld}` : `${SITE}/items/${kept.page}${inWorld}`);
}

/** The maintainer's Pull market prices (ADR 0031): every world's file pulled at once, whether
 *  its next is due or not. */
export async function pullNow(env: Env, now = Date.now()): Promise<Answer> {
  const key = env.COZY_API_KEY;
  if (!key) return { status: 409, body: { error: "market-off" } };
  await Promise.all(WORLDS.map((world) => pullIfDue(env, key, world, now, true)));
  return { status: 204 };
}

/** Pull `world`'s file again if none is kept, or the next is due, and nobody asked for it in the
 *  last 5 minutes (the last hour, once the next is an hour late); or at once with `atOnce`. Never throws: a read gives what is kept whatever
 *  comes of it. */
async function pullIfDue(env: Env, key: string, world: World, now: number, atOnce = false): Promise<void> {
  try {
    // Claim the pull, so reads at the same moment don't all ask.
    const claim = await env.DB.prepare(
      `INSERT INTO market_pulls (source, tried_at) VALUES (?1, ?2)
       ON CONFLICT (source) DO UPDATE SET tried_at = ?2
       WHERE ?5 = 1 OR ((market_pulls.items IS NULL OR market_pulls.next_at IS NULL OR market_pulls.next_at + ?3 <= ?2)
                        AND market_pulls.tried_at <= ?2 - (CASE WHEN market_pulls.next_at + ?6 <= ?2 THEN ?6 ELSE ?4 END))`,
    )
      .bind(source(world), now, DUE_AFTER_MS, ASK_AGAIN_MS, atOnce ? 1 : 0, LATE_MS)
      .run();
    if (claim.meta.changes !== 1) return;
    const response = await fetch(`${API}?world=${world}`, {
      headers: { authorization: `Bearer ${key}`, accept: "application/json", "user-agent": "Minerva (https://owlofminerva.app)" },
    });
    if (!response.ok) return;
    // The file is read by D1 rather than here: it is half a megabyte. What isn't JSON fails the
    // statement, and a file for another world, or without items, changes nothing: either way
    // the copy kept stays. Each item is kept by the game's item ID, with its page's number.
    const text = await response.text();
    await env.DB.prepare(
      `UPDATE market_pulls SET
         pulled_at = COALESCE(CAST(ROUND(unixepoch(json_extract(?1, '$.updated_at'), 'subsec') * 1000) AS INTEGER), ?2),
         next_at = COALESCE(CAST(ROUND(unixepoch(json_extract(?1, '$.next_update_at'), 'subsec') * 1000) AS INTEGER), ?2 + ?5),
         items = (SELECT json_group_object(CAST(json_extract(value, '$.game_id') AS TEXT), ${KEPT})
                  FROM json_each(?1, '$.items') WHERE ${ROW_KEPT})
       WHERE source = ?3 AND json_extract(?1, '$.world') = ?4
         AND json_type(?1, '$.items') = 'array' AND json_array_length(?1, '$.items') > 0`,
    )
      .bind(text, now, source(world), world, 6 * 3_600_000)
      .run();
  } catch {
    // Unreachable, or not JSON: the copy kept stays, and a read 5 minutes on asks again.
  }
}

/** What is kept of each item (`value`): the figures its docs name, and its page's number. */
const KEPT = `json_object('usual', json_extract(value, '$.usual'), 'basis', json_extract(value, '$.basis'),
  'window', json_extract(value, '$.window'), 'listings', json_extract(value, '$.listings'),
  'sales', json_extract(value, '$.sales'), 'page', json_extract(value, '$.item_id'))`;

/** Which items are kept: those the game has (a `game_id`), with a usual price above nothing,
 *  and every figure the app reads in its shape, so one odd item never fails an app's ask. */
const ROW_KEPT = `json_type(value, '$.game_id') = 'integer' AND json_type(value, '$.item_id') = 'integer'
  AND json_type(value, '$.usual') = 'integer' AND json_extract(value, '$.usual') > 0
  AND json_type(value, '$.listings') = 'integer' AND json_type(value, '$.sales') = 'integer'
  AND json_extract(value, '$.basis') IN ('sold', 'listed') AND json_extract(value, '$.window') IN ('day', '3d', 'week')`;
