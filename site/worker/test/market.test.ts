// Cozy Markets' prices for the app (ADR 0034): the Worker pulls each world's usual prices
// whole, once Cozy Markets says the next file is due, and gives back the items asked about. A
// made-up Cozy Markets answers its asks here, in its file's shape, with made-up items; nothing
// real from it is in the test, and nothing leaves it.
import { env } from "cloudflare:workers";
import { beforeEach, describe, expect, it } from "vitest";
import { READ_KEPT } from "../market";
import { call } from "./api";

/** What the made-up Cozy Markets answers, and how: `status` other than 200 answers that, with
 *  an error. `files` is each world's, as it would make it; `asks` what it was asked. */
interface Answers {
  status: number;
  files: Record<string, unknown>;
  asks: { world: string | null; key: string | null }[];
}

const cozy: Answers = { status: 200, files: {}, asks: [] };

const realFetch = globalThis.fetch;
globalThis.fetch = ((input: RequestInfo | URL, init?: RequestInit) => {
  const url = new URL(input instanceof Request ? input.url : String(input));
  if (url.origin !== "https://cozy.markets") return realFetch(input as RequestInfo, init);
  const key = new Headers(init?.headers).get("authorization")?.replace(/^Bearer /, "") ?? null;
  const world = url.searchParams.get("world");
  cozy.asks.push({ world, key });
  if (url.pathname !== "/trade-api/dev/v1/usual-prices") return Promise.resolve(Response.json({ error: "not found" }, { status: 404 }));
  if (cozy.status !== 200) return Promise.resolve(Response.json({ error: "made up" }, { status: cozy.status }));
  return Promise.resolve(Response.json(cozy.files[world ?? "windia"]));
}) as typeof globalThis.fetch;

const MADE = Date.parse("2030-01-01T06:05:00.000Z");
const NEXT = Date.parse("2030-01-01T12:00:00.000Z");

/** A made-up item in a file: usually `usual` mesos, numbered `page` on the made-up site. */
function item(gameId: number | null, usual: number, page = 100 + (gameId ?? 0) % 1000) {
  return {
    item_id: page,
    game_id: gameId,
    name: `Made-up ${gameId}`,
    gender: null,
    usual,
    basis: "sold",
    window: "day",
    listings: 40,
    sales: 12,
    url: `https://cozy.markets/items/${page}`,
  };
}

/** A made-up file for `world`, made at `made`, with the next due at `next`. */
function file(world: string, items: unknown[], made = MADE, next = NEXT) {
  return {
    source: "Cozy Markets",
    world,
    attribution: "Prices from Cozy Markets (https://cozy.markets)",
    terms: "https://cozy.markets/developers#rules",
    updated_at: new Date(made).toISOString(),
    next_update_at: new Date(next).toISOString(),
    count: items.length,
    items,
  };
}

const ORE = 4010000;
const STAR = 2070000;
const SWORD = 1302000;

interface Read {
  world: string;
  updatedAt: number | null;
  nextAt: number | null;
  items: Record<string, Record<string, unknown>>;
}

async function read(query: string, from = "203.0.113.1"): Promise<Response> {
  return call(`/api/prices?${query}`, { headers: { "cf-connecting-ip": from } });
}

async function readOk(ids: string, world?: string): Promise<Read> {
  const response = await read(world === undefined ? `ids=${ids}` : `world=${world}&ids=${ids}`);
  expect(response.status).toBe(200);
  return response.json();
}

/** Makes every world's next file due `ms` ago, and their last asks that much older. */
async function due(ms = 11 * 60_000) {
  await env.DB.prepare("UPDATE market_pulls SET next_at = ?1, tried_at = tried_at - ?2").bind(Date.now() - ms, ms).run();
}

beforeEach(async () => {
  cozy.asks = [];
  cozy.status = 200;
  cozy.files = {
    windia: file("windia", [item(ORE, 120), item(STAR, 410_000)]),
    zenith: file("zenith", [item(ORE, 150)]),
  };
  await env.DB.batch([
    env.DB.prepare("DELETE FROM market_pulls"),
    env.DB.prepare("DELETE FROM rate_events WHERE bucket LIKE 'market:%'"),
  ]);
});

describe("price reads", () => {
  it("give the items asked about from Windia's file, pulled with the key, when it was made and when the next is due", async () => {
    const answer = await readOk(`${ORE},${SWORD}`);

    expect(answer).toEqual({
      world: "windia",
      updatedAt: MADE,
      nextAt: NEXT,
      items: { [ORE]: { usual: 120, basis: "sold", window: "day", listings: 40, sales: 12 } },
    });
    expect(cozy.asks).toEqual([{ world: "windia", key: "cozy_made-up-key" }]);
  });

  it("give Zenith's from Zenith's file, and refuse a world Cozy Markets doesn't price", async () => {
    const answer = await readOk(String(ORE), "zenith");

    expect(answer.world).toBe("zenith");
    expect(answer.items[ORE].usual).toBe(150);
    expect(cozy.asks).toEqual([{ world: "zenith", key: "cozy_made-up-key" }]);
    expect((await read(`world=khaini&ids=${ORE}`)).status).toBe(400);
  });

  it("keep nothing from a file for another world than the one asked for", async () => {
    cozy.files.zenith = file("windia", [item(ORE, 120)]);

    const answer = await readOk(String(ORE), "zenith");

    expect(answer).toEqual({ world: "zenith", updatedAt: null, nextAt: null, items: {} });
  });

  it("leave out items the game doesn't have, those without a usual price, and those with a figure in another shape", async () => {
    const odd = [{ ...item(4010001, 50), sales: null }, { ...item(4010002, 50), window: "month" }];
    cozy.files.windia = file("windia", [item(ORE, 120), item(null, 500, 7), item(STAR, 0), ...odd, { ...item(SWORD, 9000), clean_usual: 9100, avg_stats: { watk: 17 } }]);

    const answer = await readOk(`${ORE},${STAR},${SWORD},4010001,4010002`);

    expect(Object.keys(answer.items).sort()).toEqual([String(SWORD), String(ORE)].sort());
    expect(Object.keys(answer.items[SWORD]).sort()).toEqual(["basis", "listings", "sales", "usual", "window"]);
  });

  it("pull a world's file once, however many reads, until the next is due", async () => {
    await readOk(String(ORE));
    await readOk(String(STAR));
    await due(5 * 60_000);
    await readOk(String(ORE));
    expect(cozy.asks).toHaveLength(1);

    cozy.files.windia = file("windia", [item(ORE, 130)], NEXT + 5 * 60_000, NEXT + 6 * 3_600_000);
    await due();
    const answer = await readOk(String(ORE));

    expect(cozy.asks).toHaveLength(2);
    expect(answer.items[ORE].usual).toBe(130);
    expect(answer.updatedAt).toBe(NEXT + 5 * 60_000);
    expect(answer.nextAt).toBe(NEXT + 6 * 3_600_000);
  });

  it("keep the copy they have while Cozy Markets can't be asked, and ask again 5 minutes on", async () => {
    await readOk(String(ORE));
    await due();
    cozy.status = 503;

    const kept = await readOk(String(ORE));
    const soon = await readOk(String(ORE));

    expect(kept.items[ORE].usual).toBe(120);
    expect(soon.items[ORE]).toBeDefined();
    expect(cozy.asks).toHaveLength(2);

    await env.DB.prepare("UPDATE market_pulls SET tried_at = tried_at - 301000").run();
    cozy.status = 200;
    await readOk(String(ORE));
    expect(cozy.asks).toHaveLength(3);
  });

  it("ask only hourly once the next file is an hour late, as when Cozy Markets stalls", async () => {
    const late = Date.now() - 61 * 60_000;
    cozy.files.windia = file("windia", [item(ORE, 120)], late - 6 * 3_600_000, late);
    await readOk(String(ORE));

    await env.DB.prepare("UPDATE market_pulls SET tried_at = tried_at - 301000").run();
    await readOk(String(ORE));
    expect(cozy.asks).toHaveLength(1);

    await env.DB.prepare("UPDATE market_pulls SET tried_at = tried_at - 3600000").run();
    await readOk(String(ORE));
    expect(cozy.asks).toHaveLength(2);
  });

  it("keep the copy they have when an answer isn't a file of items", async () => {
    await readOk(String(ORE));
    for (const answer of [file("windia", []), { error: "made up" }]) {
      await due();
      cozy.files.windia = answer;
      expect((await readOk(String(ORE))).items[ORE]).toBeDefined();
    }
  });

  it("keep a file of thousands of items, and give back each one asked about", async () => {
    const ids = Array.from({ length: 4000 }, (_, i) => 1000000 + i);
    cozy.files.windia = file("windia", ids.map((id) => item(id, (id % 1000) + 1)));

    const last = ids[ids.length - 1];
    const answer = await readOk(`${ids[0]},${ids[2345]},${last},${ORE}`);

    expect(Object.keys(answer.items).sort()).toEqual([ids[0], ids[2345], last].map(String).sort());
    expect(answer.items[ids[2345]].usual).toBe((ids[2345] % 1000) + 1);
  });

  it("read a few dozen rows for 20 items, however many the file keeps", async () => {
    const ids = Array.from({ length: 4000 }, (_, i) => 1000000 + i);
    cozy.files.windia = file("windia", ids.map((id) => item(id, (id % 1000) + 1)));
    await readOk(String(ORE));

    const kept = await env.DB.prepare(READ_KEPT).bind(JSON.stringify(ids.slice(0, 20)), "cozy:windia").all();

    // D1 bills each row a statement reads: stepping over every item kept would be 4,000 here.
    expect(kept.meta.rows_read).toBeLessThanOrEqual(50);
  });

  it("have nothing while the world's file was never pulled", async () => {
    cozy.status = 503;

    expect(await readOk(String(ORE))).toEqual({ world: "windia", updatedAt: null, nextAt: null, items: {} });
  });

  it("refuse anything but up to 20 item IDs", async () => {
    const twenty = Array.from({ length: 20 }, (_, i) => 4010000 + i).join(",");

    for (const ids of ["", "abc", "4010000,", `${twenty},4010020`, "1234567890"]) {
      expect((await read(`ids=${ids}`)).status, ids).toBe(400);
    }
    expect((await read(`ids=${twenty}`)).status).toBe(200);
  });

  it("refuse an address past 600 items in 10 minutes, and no other", async () => {
    const twenty = Array.from({ length: 20 }, (_, i) => 4010000 + i).join(",");
    for (let i = 0; i < 30; i++) expect((await read(`ids=${twenty}`, "198.51.100.7")).status).toBe(200);

    const refused = await read(`ids=${ORE}`, "198.51.100.7");

    expect(refused.status).toBe(429);
    expect((await read(`ids=${ORE}`, "198.51.100.8")).status).toBe(200);
  });
});

describe("an item's page", () => {
  it("is its page on Cozy Markets, by the number the file gives it, in the world asked for", async () => {
    await readOk(String(ORE));
    await readOk(String(ORE), "zenith");

    const windia = await call(`/api/market-page/0${ORE}`, { redirect: "manual" });
    const zenith = await call(`/api/market-page/${ORE}?world=zenith`, { redirect: "manual" });

    expect(windia.status).toBe(302);
    expect(windia.headers.get("location")).toBe(`https://cozy.markets/items/${100 + (ORE % 1000)}`);
    expect(zenith.headers.get("location")).toBe(`https://cozy.markets/items/${100 + (ORE % 1000)}?world=zenith`);
  });

  it("is Cozy Markets' items while it has no usual price for the item", async () => {
    await readOk(String(ORE));

    const page = await call(`/api/market-page/${SWORD}?world=zenith`, { redirect: "manual" });

    expect(page.headers.get("location")).toBe("https://cozy.markets/items?world=zenith");
  });
});

describe("apps from before Cozy Markets", () => {
  it("are told nothing, so they say the prices aren't available", async () => {
    const response = await call(`/api/market?ids=${ORE}`);

    expect(await response.json()).toEqual({ prices: null, listed: null });
    expect(cozy.asks).toEqual([]);
  });
});
