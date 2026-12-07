import type { CardView } from "../../../src/item-card";

/** A card with Cozy Markets' Going rate and the player's own lines priced. */
export default {
  shown: true,
  card: {
    card: 1,
    status: "card",
    id: "1082002",
    name: "Leather Mitts",
    icon: null,
    shop: { status: "sells", mesos: 50 },
    marketRows: {
      goingRate: {
        status: "goingRate",
        goingRate: { mesos: 1_250_000, basis: "sold", window: "threeDays", listings: 31, sales: 14 },
        asOfUnixMs: 1_793_000_000_000,
      },
      anyRoll: true,
      world: "windia",
    },
    market: [
      { id: "line-1", name: "Lowest ask", price: { mesos: 1_200_000, setAtUnixMs: 1_792_900_000_000 } },
      { id: "line-2", name: "My sell price", price: null },
    ],
    marketEdit: null,
    savedCopyFromUnixMs: null,
    credit: "Data: OSMS Data Explorer · Pages: NiaMeowDB, Cozy Markets",
  },
} satisfies CardView;
