//! Cozy Markets' prices (ADR 0034): what an item usually goes for between players in the
//! player's game world, from its scans of the Free Market's player shops, on every Item Card
//! above the player's own Market Lines, and for the Deal Finder to judge listings against. One
//! figure, the **Going rate**: Cozy Markets' usual price, the middle of what the item sold
//! for, or of what it was listed for, over the last day, 3 days or week.
//!
//! Minerva never asks Cozy Markets itself: the site's Worker does, with its key, and the core
//! asks the Worker for a few items at a time ([`MarketAsk`]), which the shell makes and
//! answers ([`crate::Minerva::on_market_answer`]). A card's item is asked for as the card
//! shows, a shop's items as the Deal Finder reads it while the Going rate is the Deal Line.
//! What comes back is kept in memory, never saved: a saved market price would look like the
//! player's own. The player may turn it off in the Settings window: then nothing is asked,
//! and nothing of it shows.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

/// The Going rate's ID, as the Deal Line: no line the player adds is numbered so, and a tool
/// of theirs has no reason to name one so. A Deal Line saved as one of maplestory.market's
/// figures, before Cozy Markets, names no line, so it is the Going rate too.
pub const GOING_RATE_LINE: &str = "cozy.markets:going-rate";

/// What the card and the Settings window call it.
pub const GOING_RATE_NAME: &str = "Going rate";

/// The most items one ask holds: the Worker's most, a shop's listings.
const MOST_PER_ASK: usize = 20;

/// Cozy Markets makes each file a few minutes after it is due, and the Worker pulls it 10
/// minutes after: an item held from a file whose next is due that long ago is asked for again
/// when wanted...
const DUE_AFTER_MS: u64 = 10 * 60_000;

/// ...but not within 5 minutes of the last ask for it, as the Worker asks Cozy Markets, while
/// a file is late, or within an hour once it is an hour late (Cozy Markets stalled)...
const HELD_ASK_AGAIN_MS: u64 = 5 * 60_000;
const LATE_MS: u64 = 60 * 60_000;

/// ...or within a minute of an ask that failed.
const FAILED_ASK_AGAIN_MS: u64 = 60_000;

/// Without the wall clock, or a time the next file is due, an item held is asked for again an
/// hour after it was.
const HELD_WITHOUT_A_CLOCK_MS: u64 = 60 * 60_000;

/// The game worlds Cozy Markets prices, each with its own Free Market and so its own prices.
/// The player picks theirs in the Settings window.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum World {
    #[default]
    Windia,
    Zenith,
}

impl World {
    pub const ALL: [World; 2] = [World::Windia, World::Zenith];

    /// As Cozy Markets and the Worker write it.
    pub fn id(self) -> &'static str {
        match self {
            Self::Windia => "windia",
            Self::Zenith => "zenith",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Windia => "Windia",
            Self::Zenith => "Zenith",
        }
    }
}

/// An ask of the Worker for Cozy Markets' figures on a few items in a world, from when the
/// core makes it until the shell tells it the answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MarketAsk {
    /// Which ask it is: one more with each the core makes. The answer names it.
    pub id: u64,
    pub world: World,
    /// The items, by the game's item ID (8 digits).
    pub items: Vec<String>,
}

impl MarketAsk {
    /// Where on the site it goes, from [`crate::SITE_URL`]: a `GET`.
    pub fn path(&self) -> String {
        let ids: Vec<&str> = self.items.iter().map(|id| number(id)).collect();
        format!("api/prices?world={}&ids={}", self.world.id(), ids.join(","))
    }
}

/// The item's page on Cozy Markets, where its prices and their history are: the market
/// section's buttons open it in the player's browser. Cozy Markets numbers its pages
/// otherwise than the game, so the Worker, which keeps its numbers, sends the browser on there,
/// in `world` (ADR 0034).
pub fn market_page(id: &str, world: World) -> String {
    let in_world = match world {
        World::Windia => String::new(),
        world => format!("?world={}", world.id()),
    };
    format!("{}api/market-page/{}{in_world}", crate::SITE_URL, number(id))
}

/// The game's item ID as Cozy Markets writes it: without the leading zeros.
fn number(id: &str) -> &str {
    let trimmed = id.trim_start_matches('0');
    if trimmed.is_empty() { "0" } else { trimmed }
}

/// What an ask came to, as the shell tells it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum MarketAnswer {
    /// The Worker's figures: when Cozy Markets made the file they are from, and when its next
    /// is due (ms since the Unix epoch; both `None` while the Worker has no file, as with no
    /// key), and each item's Going rate, by the game's item ID (8 digits). An item Cozy Markets
    /// has no usual price for is left out.
    Answered { made_at_unix_ms: Option<u64>, next_at_unix_ms: Option<u64>, items: BTreeMap<String, GoingRate> },
    /// The Worker couldn't be reached, or answered otherwise: why, in words.
    Failed { why: String },
}

/// An item's Going rate on Cozy Markets, and what is behind it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GoingRate {
    /// For one, in mesos: a throwing star's or a bullet's for the set, as its listing is one.
    pub mesos: u64,
    pub basis: Basis,
    /// Over how long.
    pub window: Window,
    /// Its listings and sales seen in the last week.
    pub listings: u64,
    pub sales: u64,
}

/// What the Going rate is the middle of: what the item sold for, or what it was listed for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Basis {
    Sold,
    Listed,
}

/// How far back the Going rate looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Window {
    Day,
    ThreeDays,
    Week,
}

/// What the Worker answered `status` with `body` comes to: its figures, or why not.
pub fn read_market_answer(status: u16, body: &str) -> MarketAnswer {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Answer {
        updated_at: Option<u64>,
        next_at: Option<u64>,
        items: BTreeMap<String, Row>,
    }
    #[derive(Deserialize)]
    struct Row {
        usual: u64,
        basis: String,
        window: String,
        listings: u64,
        sales: u64,
    }
    match status {
        200 => {}
        429 => return MarketAnswer::Failed { why: "asked too often".into() },
        status => return MarketAnswer::Failed { why: format!("the site answered {status}") },
    }
    let answer: Answer = match serde_json::from_str(body) {
        Ok(answer) => answer,
        Err(e) => return MarketAnswer::Failed { why: format!("an answer in another shape: {e}") },
    };
    let items = answer
        .items
        .into_iter()
        .filter_map(|(id, row)| {
            // The game's item ID as the game writes it, 8 digits, from Cozy Markets' number.
            let id = format!("{:08}", id.parse::<u32>().ok()?);
            let basis = match row.basis.as_str() {
                "sold" => Basis::Sold,
                "listed" => Basis::Listed,
                _ => return None,
            };
            let window = match row.window.as_str() {
                "day" => Window::Day,
                "3d" => Window::ThreeDays,
                "week" => Window::Week,
                _ => return None,
            };
            (row.usual > 0).then_some((id, GoingRate { mesos: row.usual, basis, window, listings: row.listings, sales: row.sales }))
        })
        .collect();
    MarketAnswer::Answered { made_at_unix_ms: answer.updated_at, next_at_unix_ms: answer.next_at, items }
}

/// What the Going rate's row on a card says.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "status", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum SourceRow {
    /// Asked for, not answered yet.
    Loading,
    /// The Worker couldn't be reached, or has nothing from Cozy Markets.
    NotAvailable,
    /// Cozy Markets has no usual price for it: it hasn't seen enough listings or sales.
    NoPrice,
    GoingRate {
        going_rate: GoingRate,
        /// When Cozy Markets made the file it is from (ms since the Unix epoch).
        as_of_unix_ms: u64,
    },
}

/// Cozy Markets' row on a card, above the player's own lines.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MarketRows {
    pub going_rate: SourceRow,
    /// It is equipment: Cozy Markets' figure is of every copy, whatever its stats.
    pub any_roll: bool,
    /// The world it is from, which the Settings window picks.
    pub world: World,
}

/// One item's Going rate as held, and from when.
#[derive(Debug, Clone)]
struct Held {
    /// `None` for an item the file has no usual price for.
    going_rate: Option<GoingRate>,
    /// When Cozy Markets made the file, and when its next is due; `None` with no file.
    made_at: Option<u64>,
    next_at: Option<u64>,
    /// When the ask that brought it was made (the core's clock).
    asked_at_ms: u64,
}

/// Cozy Markets' figures held for the player's world, and the asks for more under way.
#[derive(Default)]
pub(crate) struct Market {
    /// The world they are from: when the player picks another, all goes.
    world: World,
    held: HashMap<String, Held>,
    /// Items the last ask for failed, and when it was made (the core's clock).
    failed: HashMap<String, u64>,
    /// The asks under way, each with when it was made (the core's clock).
    under_way: Vec<(MarketAsk, u64)>,
    /// The last ask's id: ids only grow.
    last_id: u64,
    /// The items wanted now: the card's, then the shop's.
    wanted: Vec<String>,
}

impl Market {
    /// The items wanted now, as the card and the Deal Finder show: asked for at the next tick
    /// if not held, or held from a file whose next is due.
    pub fn want(&mut self, items: Vec<String>) {
        self.wanted = items;
    }

    /// Ask for the items wanted that are due in `world`, at most [`MOST_PER_ASK`] an ask; while
    /// `on`, or else nothing is asked, and the asks under way are dropped. What is held from
    /// another world goes first.
    pub fn tick(&mut self, at_ms: u64, wall_clock: Option<u64>, on: bool, world: World) {
        self.set_world(world);
        if !on {
            self.stop();
            return;
        }
        let mut due: Vec<String> = Vec::new();
        for item in &self.wanted {
            let asking = self.under_way.iter().any(|(ask, _)| ask.items.contains(item));
            let since = |asked_at: u64, wait: u64| at_ms.saturating_sub(asked_at) >= wait;
            let is_due = match (self.held.get(item), self.failed.get(item)) {
                _ if asking || due.contains(item) => false,
                (_, Some(&failed_at)) => since(failed_at, FAILED_ASK_AGAIN_MS),
                (None, None) => true,
                (Some(held), None) => since(held.asked_at_ms, ask_again_ms(held, wall_clock)) && stale(held, at_ms, wall_clock),
            };
            if is_due {
                due.push(item.clone());
            }
        }
        for items in due.chunks(MOST_PER_ASK) {
            self.last_id += 1;
            self.under_way.push((MarketAsk { id: self.last_id, world, items: items.to_vec() }, at_ms));
        }
    }

    /// The player's world is `world`: if it is another, what is held from the one before goes,
    /// with the asks under way for it.
    pub fn set_world(&mut self, world: World) {
        if world != self.world {
            self.world = world;
            self.held.clear();
            self.failed.clear();
            self.stop();
        }
    }

    /// Drop the asks under way: their answers change nothing.
    pub fn stop(&mut self) {
        self.under_way.clear();
    }

    pub fn asks(&self) -> Vec<MarketAsk> {
        self.under_way.iter().map(|(ask, _)| ask.clone()).collect()
    }

    /// Ask `id` came to `answer`. One no longer under way changes nothing.
    pub fn answer(&mut self, id: u64, answer: MarketAnswer) {
        let Some(at) = self.under_way.iter().position(|(ask, _)| ask.id == id) else { return };
        let (ask, asked_at_ms) = self.under_way.remove(at);
        match answer {
            MarketAnswer::Answered { made_at_unix_ms, next_at_unix_ms, mut items } => {
                for item in ask.items {
                    let going_rate = items.remove(&item);
                    self.failed.remove(&item);
                    self.held.insert(item, Held { going_rate, made_at: made_at_unix_ms, next_at: next_at_unix_ms, asked_at_ms });
                }
            }
            MarketAnswer::Failed { .. } => {
                for item in ask.items {
                    self.failed.insert(item, asked_at_ms);
                }
            }
        }
    }

    /// Cozy Markets' row for item `id` (8 digits): what is held, else whether it is being
    /// asked for or couldn't be had.
    pub fn rows(&self, id: &str) -> MarketRows {
        let any_roll = id.parse::<u32>().is_ok_and(|id| id / 1_000_000 == 1);
        let going_rate = match self.held.get(id) {
            None if self.failed.contains_key(id) => SourceRow::NotAvailable,
            None => SourceRow::Loading,
            Some(Held { made_at: None, .. }) => SourceRow::NotAvailable,
            Some(Held { going_rate: None, .. }) => SourceRow::NoPrice,
            Some(Held { going_rate: Some(going_rate), made_at: Some(at), .. }) => {
                SourceRow::GoingRate { going_rate: *going_rate, as_of_unix_ms: *at }
            }
        };
        MarketRows { going_rate, any_roll, world: self.world }
    }

    /// The Going rate for item `id` (8 digits), for the Deal Finder; `None` while none is held.
    pub fn price(&self, id: &str) -> Option<u64> {
        self.held.get(id)?.going_rate.map(|rate| rate.mesos)
    }
}

/// How long after asking for `held` to wait before asking again: 5 minutes, or an hour once its
/// file's next is an hour late by the wall clock.
fn ask_again_ms(held: &Held, wall_clock: Option<u64>) -> u64 {
    match (wall_clock, held.next_at) {
        (Some(now), Some(next)) if now >= next.saturating_add(LATE_MS) => LATE_MS,
        _ => HELD_ASK_AGAIN_MS,
    }
}

/// Whether `held` is from a file the Worker will have pulled again since: its next due 10
/// minutes ago by the wall clock, or with either unknown, asked for an hour ago.
fn stale(held: &Held, at_ms: u64, wall_clock: Option<u64>) -> bool {
    match (wall_clock, held.next_at) {
        (Some(now), Some(next)) => now >= next.saturating_add(DUE_AFTER_MS),
        _ => at_ms.saturating_sub(held.asked_at_ms) >= HELD_WITHOUT_A_CLOCK_MS,
    }
}
