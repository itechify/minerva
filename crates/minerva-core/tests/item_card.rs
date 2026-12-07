//! The Item Card (ADR 0010): the player hovers an item in the game and presses
//! Ctrl+Shift+I. The shell captures the game's client area with the pointer, the Item
//! Tooltip's name is read, and the card shows at the pointer what the game's tooltip
//! doesn't: what a shop pays for the item, Cozy Markets' Going rate (ADR 0034), and the market
//! prices the player keeps for it on their Market Lines (ADR 0011), with links to its MeowDB
//! page and to its page on Cozy Markets. Failures go to the Owl Bubble.
//!
//! The readings here stand for what the Item Tooltip reader made of a capture. OSMS's item
//! files are made up in their shapes ([`common::items`]).
//!
//! Worked example, as in `item_lookup.rs`: the game's client area at (812,110), 1920x1200
//! physical px, on one 3440x1440 monitor; an expanded panel of 340x72, so at (2376,510); an
//! Item Card of 300x160. The pointer is at (1000,580), with the Item Tooltip's name line
//! read at (1000,600).

mod common;

use common::{FakeSource, ItemSetAnswer, GAME, SAVED_AT, DAY, overlaps, POINTER, NAME, found, requests};
use common::items::{ItemWorld, cash, equip, etc, item_world, scroll, setup, use_item, weapon};
use minerva_core::{
    Action, Minerva, Foreground, Hotkey, ItemCard, ItemHit, ItemCardChoice, ItemCardView, ItemLookup, ItemTooltip,
    Basis, GoingRate, ItemTooltipReading, MarketAnswer, MarketAsk, MarketEdit, MarketImport, MarketPrice, MarketRows, NameProblem, Window, World,
    read_market_answer, OurWindow, PanelSizes, PanelState, Request, SavedMarketLine,
    SavedMarketPrices, ScreenPoint, ScreenRect, ShopPrice, SourceRow, Recognition, Size, SourceError, meowdb,
};
use minerva_core::osms_items::ItemFiles;
use std::sync::atomic::Ordering;
use std::task::Poll;

/// The Item Card's size.
const CARD: Size = Size { width: 300, height: 160 };

/// Made-up item data: a few items of each kind.
fn shop() -> ItemWorld {
    item_world(vec![
        use_item(2_000_000, "Red Potion").sells_for(25),
        etc(4_010_000, "Bronze Ore").sells_for(450),
        equip(1_002_067, "Blue Moon", "Overall").sells_for(11_000),
    ])
}

/// A core over the game window, its windows' sizes known, with `source`'s item data in.
fn started_with(source: FakeSource) -> Minerva {
    let mut minerva = Minerva::new(source);
    minerva.restore(common::set_up());
    minerva.set_panel_sizes(PanelSizes {
        expanded: Size { width: 340, height: 72 },
        collapsed: Size { width: 44, height: 44 },
    });
    minerva.set_item_card_size(CARD);
    minerva.on_game_window(Some(common::window_on_wide_screen(GAME)));
    common::found_title(&mut minerva, common::title_on(GAME), 0);
    minerva.restore_market_prices(a_players_lines());
    minerva.tick(0);
    minerva
}

/// A player's market prices from before maplestory.market's figures (ADR 0030): the one line
/// every player started with then, "Your price", with no prices yet, and chosen as the Deal
/// Line, as it was then. A new player starts with none.
fn a_players_lines() -> SavedMarketPrices {
    let line = SavedMarketLine { id: "1".into(), name: "Your price".into(), prices: Default::default() };
    SavedMarketPrices { lines: vec![line], deal_line: Some("1".into()), ..SavedMarketPrices::default() }
}

/// The made-up item data in.
fn started() -> Minerva {
    started_with(FakeSource::osms_offline().with_items(shop()))
}

/// The Item Tooltip by the pointer read as `name`, after the player pressed Ctrl+Shift+I.
fn press_over(minerva: &mut Minerva, name: &str, at_ms: u64) -> PanelState {
    assert_eq!(minerva.on_hotkey("ctrl+shift+i"), Some(Request::CaptureItemTooltip));
    minerva.on_item_tooltip_reading(found(name, at_ms)).clone()
}

/// The card shown, if it is one card rather than a choice.
fn card(state: &PanelState) -> Option<ItemCard> {
    match state.item_card.as_ref().map(|shown| &shown.view) {
        Some(ItemCardView::Card(card)) => Some(card.clone()),
        _ => None,
    }
}

#[test]
fn ctrl_shift_i_over_an_item_shows_its_card_with_what_a_shop_pays_for_it() {
    let mut minerva = started();

    let state = press_over(&mut minerva, "Bronze Ore", 1_000);

    let card = card(&state).expect("a card");
    assert_eq!(card.name, "Bronze Ore");
    assert_eq!(card.shop, ShopPrice::Sells { mesos: 450 });
}

/// Where the Minimap Title was found on the game window ([`common::title_on`]), and where
/// the EXP figures were found in its Status Bar.
const TITLE_FOUND_AT: ScreenRect = ScreenRect { x: 882, y: 150, width: 620, height: 48 };
const EXP_FIGURES: ScreenRect = ScreenRect { x: 1817, y: 1254, width: 384, height: 32 };

/// The Item Tooltip by `pointer` read as `name`, after the player pressed Ctrl+Shift+I.
fn press_at(minerva: &mut Minerva, pointer: ScreenPoint, name: &str) -> PanelState {
    assert_eq!(minerva.on_hotkey("ctrl+shift+i"), Some(Request::CaptureItemTooltip));
    let tooltip = ItemTooltip::Found { area: ScreenRect { x: pointer.x, y: pointer.y + 20, ..NAME }, name: Some(name.into()) };
    minerva.on_item_tooltip_reading(Some(ItemTooltipReading { tooltip, pointer, at_ms: 1_000 })).clone()
}

#[test]
fn the_card_shows_with_its_corner_just_below_and_right_of_the_pointer() {
    let mut minerva = started();

    let state = press_over(&mut minerva, "Bronze Ore", 1_000);

    assert_eq!(state.item_card_placement, Some(ScreenRect { x: 1008, y: 588, width: 300, height: 160 }));
}

#[test]
fn by_the_game_windows_right_edge_the_card_goes_left_of_the_pointer() {
    let mut minerva = started();

    let state = press_at(&mut minerva, ScreenPoint { x: 2600, y: 580 }, "Bronze Ore");

    assert_eq!(state.item_card_placement, Some(ScreenRect { x: 2292, y: 588, width: 300, height: 160 }));
}

#[test]
fn by_the_game_windows_bottom_edge_the_card_goes_above_the_pointer() {
    let mut minerva = started();

    let state = press_at(&mut minerva, ScreenPoint { x: 1000, y: 1200 }, "Bronze Ore");

    assert_eq!(state.item_card_placement, Some(ScreenRect { x: 1008, y: 1032, width: 300, height: 160 }));
}

#[test]
fn the_card_goes_to_the_pointers_other_side_rather_than_cover_the_exp_figures() {
    let mut minerva = started();
    common::found_exp_figures(&mut minerva, EXP_FIGURES);
    assert_eq!(minerva.panel_state().exp_figures.and_then(|figures| figures.last_found), Some(EXP_FIGURES));

    let state = press_at(&mut minerva, ScreenPoint { x: 1800, y: 1100 }, "Bronze Ore");

    assert_eq!(state.item_card_placement, Some(ScreenRect { x: 1492, y: 1108, width: 300, height: 160 }));
}

#[test]
fn with_no_side_of_the_pointer_clear_of_the_minimap_title_the_card_moves_below_it() {
    let mut minerva = started();

    // Right of the pointer covers the title; left and above leave the game window.
    let state = press_at(&mut minerva, ScreenPoint { x: 1000, y: 130 }, "Bronze Ore");

    assert_eq!(state.item_card_placement, Some(ScreenRect { x: 1008, y: 206, width: 300, height: 160 }));
}

#[test]
fn the_card_hides_while_another_app_is_in_front_and_shows_again_with_the_game() {
    let mut minerva = started();
    minerva.on_foreground(Foreground::Game);
    press_over(&mut minerva, "Bronze Ore", 1_000);

    let state = minerva.on_foreground(Foreground::OtherApp).clone();
    assert_eq!(state.item_card_placement, None);
    assert!(state.item_card.is_some(), "it is still the card the player opened");

    let state = minerva.on_foreground(Foreground::Game).clone();
    assert_eq!(state.item_card_placement, Some(ScreenRect { x: 1008, y: 588, width: 300, height: 160 }));
}

#[test]
fn without_a_card_there_is_nowhere_to_place_one() {
    let minerva = started();

    assert_eq!(minerva.panel_state().item_card, None);
    assert_eq!(minerva.panel_state().item_card_placement, None);
}

/// The card `name`'s Item Tooltip shows, with `items` in.
fn card_of(items: ItemWorld, name: &str) -> ItemCard {
    let mut minerva = started_with(FakeSource::osms_offline().with_items(items));
    card(&press_over(&mut minerva, name, 1_000)).unwrap_or_else(|| panic!("no card for {name}"))
}

#[test]
fn equipment_says_what_a_shop_pays_for_it_too() {
    assert_eq!(card_of(shop(), "Blue Moon").shop, ShopPrice::Sells { mesos: 11_000 });
}

#[test]
fn a_price_osms_writes_as_text_is_still_a_price() {
    let items = shop().with(equip(1_002_107, "Pink Jester", "Hat").sells_for_text("1800"));

    assert_eq!(card_of(items, "Pink Jester").shop, ShopPrice::Sells { mesos: 1_800 });
}

#[test]
fn an_item_a_shop_wont_buy_says_so_not_that_it_pays_1_meso() {
    let items = shop().with(etc(4_031_013, "Dark Marble").not_for_sale());

    assert_eq!(card_of(items, "Dark Marble").shop, ShopPrice::NotSold);
}

#[test]
fn a_cash_item_says_it_is_one() {
    let items = shop().with_cash(cash(5_120_000, "Snowy Snow", "Weather Effect"));

    assert_eq!(card_of(items, "Snowy Snow").shop, ShopPrice::Cash);
}

#[test]
fn a_scroll_or_an_item_osms_gives_no_price_says_no_shop_price_is_known() {
    let items = shop()
        .with_scroll(scroll(2_040_000, "Hat Accuracy Scroll: Lesser"))
        .with(equip(1_040_002, "White Undershirt", "Top"));

    assert_eq!(card_of(items.clone(), "Hat Accuracy Scroll: Lesser").shop, ShopPrice::Unknown);
    assert_eq!(card_of(items, "White Undershirt").shop, ShopPrice::Unknown);
}

#[test]
fn throwing_stars_say_no_shop_price_is_known_until_a_sale_in_the_game_confirms_what_they_pay() {
    let items = shop().with(use_item(2_070_000, "Subi Throwing Stars").sells_for(250).recharged_at(0.3));

    assert_eq!(card_of(items, "Subi Throwing Stars").shop, ShopPrice::Unknown);
}

/// What the owl says of the press, and for which hotkey.
fn owl_says(state: &PanelState) -> Option<(ItemLookup, Hotkey)> {
    state.item_lookup.as_ref().map(|line| (line.outcome.clone(), line.hotkey))
}

fn card_line(outcome: ItemLookup) -> Option<(ItemLookup, Hotkey)> {
    Some((outcome, Hotkey::ItemCard))
}

/// Ores close in name to one another.
fn ores() -> ItemWorld {
    shop()
        .with(etc(4_010_001, "Steel Ore").sells_for(500))
        .with(etc(4_010_002, "Steel Orb").sells_for(600))
        .with(etc(4_010_007, "Bronze Plate").sells_for(1_000))
}

#[test]
fn letters_the_recogniser_confuses_case_and_spacing_still_find_the_item() {
    for read in ["Br0nze 0re", "Bronze 0re", "bronze ore", "Bronze  Ore", " Bronze Ore "] {
        let mut minerva = started();
        let state = press_over(&mut minerva, read, 1_000);
        assert_eq!(card(&state).map(|card| card.name), Some("Bronze Ore".into()), "{read:?}");
    }
    let mut minerva = started_with(FakeSource::osms_offline().with_items(shop().with(use_item(2_000_002, "White Potion"))));
    let state = press_over(&mut minerva, "WhIte Potion", 1_000);
    assert_eq!(card(&state).map(|card| card.name), Some("White Potion".into()), "I for l");
}

#[test]
fn a_scrolled_items_upgrades_are_left_out_of_its_name() {
    let mut minerva = started();

    let state = press_over(&mut minerva, "Blue Moon (+3)", 1_000);

    assert_eq!(card(&state).map(|card| card.name), Some("Blue Moon".into()));
}

#[test]
fn a_name_one_letter_off_finds_the_item_far_closer_than_any_other() {
    let mut minerva = started_with(FakeSource::osms_offline().with_items(ores()));

    let state = press_over(&mut minerva, "Bronze Ora", 1_000);

    assert_eq!(card(&state).map(|card| card.name), Some("Bronze Ore".into()));
}

#[test]
fn a_name_as_close_to_two_items_finds_neither_and_the_owl_says_no_item_has_it() {
    let mut minerva = started_with(FakeSource::osms_offline().with_items(ores()));

    let state = press_over(&mut minerva, "Steel Orx", 1_000);

    assert_eq!(state.item_card, None);
    assert_eq!(owl_says(&state), card_line(ItemLookup::NoSuchItem { read: "Steel Orx".into() }));
}

#[test]
fn a_name_no_item_has_shows_no_card_and_the_owl_says_so() {
    let mut minerva = started();

    let state = press_over(&mut minerva, "Zqxv Nothing", 1_000);

    assert_eq!(state.item_card, None);
    assert_eq!(owl_says(&state), card_line(ItemLookup::NoSuchItem { read: "Zqxv Nothing".into() }));
}

#[test]
fn no_item_tooltip_by_the_pointer_says_so_by_the_owl() {
    let mut minerva = started();
    minerva.on_hotkey("ctrl+shift+i");

    let reading = ItemTooltipReading { tooltip: ItemTooltip::None, pointer: POINTER, at_ms: 1_000 };
    let state = minerva.on_item_tooltip_reading(Some(reading)).clone();

    assert_eq!(state.item_card, None);
    assert_eq!(owl_says(&state), card_line(ItemLookup::NoTooltip));
}

#[test]
fn a_name_that_cant_be_read_or_a_capture_that_failed_says_so_by_the_owl() {
    let mut minerva = started();
    minerva.on_hotkey("ctrl+shift+i");
    let tooltip = ItemTooltip::Found { area: NAME, name: None };
    let state = minerva.on_item_tooltip_reading(Some(ItemTooltipReading { tooltip, pointer: POINTER, at_ms: 1_000 })).clone();
    assert_eq!(owl_says(&state), card_line(ItemLookup::Unreadable));

    minerva.on_hotkey("ctrl+shift+i");
    let state = minerva.on_item_tooltip_reading(None).clone();
    assert_eq!(owl_says(&state), card_line(ItemLookup::Unreadable));
    assert_eq!(state.item_card, None);
}

#[test]
fn the_panel_over_the_items_name_says_so_by_the_owl_as_it_would_be_read_instead() {
    let mut minerva = started();
    let panel = minerva.panel_state().placement.expect("the panel shows");
    minerva.on_hotkey("ctrl+shift+i");

    let tooltip = ItemTooltip::Found { area: ScreenRect { x: panel.x - 50, y: panel.y + 10, ..NAME }, name: Some("Bronze Or".into()) };
    let state = minerva.on_item_tooltip_reading(Some(ItemTooltipReading { tooltip, pointer: POINTER, at_ms: 1_000 })).clone();

    assert_eq!(state.item_card, None);
    assert_eq!(owl_says(&state), card_line(ItemLookup::Covered { by: OurWindow::Panel }));
}

#[test]
fn a_press_while_the_last_capture_is_still_being_read_is_ignored_whichever_hotkey_asked() {
    let mut minerva = started();
    minerva.on_hotkey("ctrl+shift+i");

    assert_eq!(minerva.on_hotkey("ctrl+shift+i"), None, "the card's capture is still being read");
    assert_eq!(minerva.on_hotkey("ctrl+shift+u"), None, "Item Lookup waits for it too");

    minerva.on_item_tooltip_reading(found("Bronze Ore", 1_000));
    assert_eq!(minerva.on_hotkey("ctrl+shift+i"), Some(Request::CaptureItemTooltip));
}

#[test]
fn without_a_game_window_ctrl_shift_i_does_nothing() {
    let mut minerva = Minerva::new(FakeSource::osms_offline().with_items(shop()));

    assert_eq!(minerva.on_hotkey("ctrl+shift+i"), None);
}

#[test]
fn the_card_stays_until_the_player_closes_it() {
    let mut minerva = started();
    press_over(&mut minerva, "Bronze Ore", 1_000);

    let state = minerva.tick(60 * 60_000).clone();
    assert_eq!(card(&state).map(|card| card.name), Some("Bronze Ore".into()), "still there an hour on");

    let state = minerva.close_item_card().clone();
    assert_eq!(state.item_card, None);
    assert_eq!(state.item_card_placement, None);
}

#[test]
fn pressing_over_another_item_shows_its_card_in_place_of_the_last() {
    let mut minerva = started();
    let first = press_over(&mut minerva, "Bronze Ore", 1_000).item_card.expect("a card");

    let state = press_at(&mut minerva, ScreenPoint { x: 1200, y: 700 }, "Red Potion");

    let second = state.item_card.as_ref().expect("a card");
    assert_eq!(card(&state).map(|card| card.name), Some("Red Potion".into()));
    assert_ne!(second.card, first.card, "a new card");
    assert_eq!(state.item_card_placement, Some(ScreenRect { x: 1208, y: 708, width: 300, height: 160 }));
}

#[test]
fn pressing_the_same_item_again_shows_its_card_afresh() {
    let mut minerva = started();
    let first = press_over(&mut minerva, "Bronze Ore", 1_000).item_card.expect("a card");

    let second = press_over(&mut minerva, "Bronze Ore", 2_000).item_card.expect("a card");

    assert_eq!(second.view, first.view);
    assert_ne!(second.card, first.card, "a new card, which the window shows afresh");
}

#[test]
fn pressing_away_from_any_item_closes_the_card_and_says_nothing() {
    let mut minerva = started();
    press_over(&mut minerva, "Bronze Ore", 1_000);
    minerva.on_hotkey("ctrl+shift+i");

    let reading = ItemTooltipReading { tooltip: ItemTooltip::None, pointer: POINTER, at_ms: 2_000 };
    let state = minerva.on_item_tooltip_reading(Some(reading)).clone();

    assert_eq!(state.item_card, None);
    assert_eq!(state.item_lookup, None, "nothing for the owl to say: the press closed the card");
}

#[test]
fn a_press_over_an_item_without_a_card_closes_the_last_card_and_says_why_by_the_owl() {
    let mut minerva = started();
    press_over(&mut minerva, "Bronze Ore", 1_000);

    let state = press_over(&mut minerva, "Zqxv Nothing", 2_000);

    assert_eq!(state.item_card, None);
    assert_eq!(owl_says(&state), card_line(ItemLookup::NoSuchItem { read: "Zqxv Nothing".into() }));
}

#[test]
fn a_card_showing_takes_the_place_of_what_the_owl_says_of_the_last_press() {
    let mut minerva = started();
    press_over(&mut minerva, "Zqxv Nothing", 1_000);

    let state = press_over(&mut minerva, "Bronze Ore", 2_000);

    assert!(state.item_card.is_some());
    assert_eq!(state.item_lookup, None);
}

#[test]
fn the_card_hides_while_the_next_press_is_read_so_it_is_never_read_in_place_of_the_items_name() {
    let mut minerva = started();
    let placed = press_over(&mut minerva, "Bronze Ore", 1_000).item_card_placement.expect("the card shows");

    assert_eq!(minerva.on_hotkey("ctrl+shift+i"), Some(Request::CaptureItemTooltip));
    assert_eq!(minerva.panel_state().item_card_placement, None, "hidden for the capture");

    // The next tooltip's name lies where the card was.
    let tooltip = ItemTooltip::Found { area: ScreenRect { x: placed.x + 10, y: placed.y + 10, ..NAME }, name: Some("Red Potion".into()) };
    let state = minerva.on_item_tooltip_reading(Some(ItemTooltipReading { tooltip, pointer: POINTER, at_ms: 2_000 })).clone();

    assert_eq!(card(&state).map(|card| card.name), Some("Red Potion".into()));
}

/// Items that share a name: two Blue Moons that differ, and two Red Potions that don't.
fn namesakes() -> ItemWorld {
    shop()
        .with(equip(1_032_001, "Blue Moon", "Earring").sells_for(10_500))
        .with(use_item(2_000_007, "Red Potion").sells_for(25))
        .with(weapon(1_302_010, "Hero's Gladius", "1H Sword").sells_for(11_500))
        .with(etc(4_031_002, "Hero's Gladius"))
}

fn choice(state: &PanelState) -> Option<(String, Vec<ItemCardChoice>)> {
    match state.item_card.as_ref().map(|shown| &shown.view) {
        Some(ItemCardView::Choose { name, items }) => Some((name.clone(), items.clone())),
        _ => None,
    }
}

fn kinds(items: &[ItemCardChoice]) -> Vec<(&str, &str)> {
    items.iter().map(|item| (item.id.as_str(), item.kind.as_str())).collect()
}

#[test]
fn items_sharing_a_name_whose_cards_differ_are_listed_by_kind_for_the_player_to_pick() {
    let mut minerva = started_with(FakeSource::osms_offline().with_items(namesakes()));

    let state = press_over(&mut minerva, "Blue Moon", 1_000);

    let (name, items) = choice(&state).expect("a choice");
    assert_eq!(name, "Blue Moon");
    assert_eq!(kinds(&items), [("01002067", "Overall"), ("01032001", "Earring")]);
    assert!(state.item_card_placement.is_some(), "the choice shows at the pointer, as the card would");
}

#[test]
fn picking_one_shows_its_card() {
    let mut minerva = started_with(FakeSource::osms_offline().with_items(namesakes()));
    let listed = press_over(&mut minerva, "Blue Moon", 1_000).item_card.expect("a choice");

    let state = minerva.pick_card_item("01032001").clone();

    let card = card(&state).expect("a card");
    assert_eq!((card.id.as_str(), card.shop), ("01032001", ShopPrice::Sells { mesos: 10_500 }));
    assert_eq!(state.item_card.as_ref().map(|shown| shown.card), Some(listed.card), "the same card, settled");
}

#[test]
fn picking_an_item_the_card_doesnt_list_changes_nothing() {
    let mut minerva = started_with(FakeSource::osms_offline().with_items(namesakes()));
    let listed = press_over(&mut minerva, "Blue Moon", 1_000).item_card;

    let state = minerva.pick_card_item("02000000").clone();

    assert_eq!(state.item_card, listed);
}

#[test]
fn items_sharing_a_name_whose_cards_would_be_the_same_show_the_card_without_asking() {
    let mut minerva = started_with(FakeSource::osms_offline().with_items(namesakes()));

    let state = press_over(&mut minerva, "Red Potion", 1_000);

    assert_eq!(card(&state).map(|card| card.shop), Some(ShopPrice::Sells { mesos: 25 }));
}

#[test]
fn weapons_are_listed_by_their_kind_of_weapon_and_the_rest_by_their_inventory_tab() {
    let items = namesakes()
        .with(use_item(2_000_100, "Hero's Gladius").sells_for(1))
        .with(setup(3_010_000, "Hero's Gladius").sells_for(1))
        .with_scroll(scroll(2_040_100, "Hero's Gladius"))
        .with_cash(cash(5_000_100, "Hero's Gladius", "Pet"));
    let mut minerva = started_with(FakeSource::osms_offline().with_items(items));

    let state = press_over(&mut minerva, "Hero's Gladius", 1_000);

    let (_, items) = choice(&state).expect("a choice");
    assert_eq!(
        kinds(&items),
        [
            ("01302010", "One-Handed Sword"),
            ("04031002", "Etc"),
            ("02000100", "Use"),
            ("03010000", "Setup"),
            ("02040100", "Scroll"),
            ("05000100", "Cash"),
        ]
    );
}

#[test]
fn each_listed_item_shows_its_picture_once_it_is_in() {
    let source = FakeSource::osms_offline().with_items(namesakes());
    let asked = source.picture_requests.clone();
    let mut minerva = started_with(source);
    press_over(&mut minerva, "Blue Moon", 1_000);

    let state = minerva.tick(1_100).clone();

    let (_, items) = choice(&state).expect("a choice");
    let icons: Vec<Option<&str>> = items.iter().map(|item| item.icon.as_deref()).collect();
    assert_eq!(
        icons,
        [Some("picture:current/images/items/01002067.png"), Some("picture:current/images/items/01032001.png")]
    );
    assert_eq!(*asked.lock().unwrap(), ["current/images/items/01002067.png", "current/images/items/01032001.png"]);
}

#[test]
fn the_card_shows_its_items_picture_once_it_is_in() {
    let source = FakeSource::osms_offline().with_items(shop());
    let asked = source.picture_requests.clone();
    let mut minerva = started_with(source);

    let pressed = press_over(&mut minerva, "Bronze Ore", 1_000);
    let state = minerva.tick(1_100).clone();

    assert_eq!(card(&pressed).expect("a card").icon, None, "not in yet");
    assert_eq!(card(&state).expect("a card").icon.as_deref(), Some("picture:current/images/items/04010000.png"));
    assert_eq!(*asked.lock().unwrap(), ["current/images/items/04010000.png"]);
}

#[test]
fn the_picked_items_card_shows_the_picture_it_was_listed_with() {
    let mut minerva = started_with(FakeSource::osms_offline().with_items(namesakes()));
    press_over(&mut minerva, "Blue Moon", 1_000);
    minerva.tick(1_100);

    let state = minerva.pick_card_item("01032001").clone();

    assert_eq!(card(&state).expect("a card").icon.as_deref(), Some("picture:current/images/items/01032001.png"));
}

/// Item files that don't read.
fn changed_format() -> ItemSetAnswer {
    Poll::Ready(Ok(ItemFiles { items: "<html>".into(), ..shop().files() }))
}

/// The made-up item data, but Bronze Ore sells for `mesos`.
fn bronze_ore_at(mesos: u64) -> ItemWorld {
    let mut items = shop();
    items.items.retain(|item| item.name != "Bronze Ore");
    items.with(etc(4_010_000, "Bronze Ore").sells_for(mesos))
}

/// As [`started_with`], with the wall clock at `now_unix_ms` from the start.
fn started_at(source: FakeSource, now_unix_ms: u64) -> Minerva {
    let mut minerva = Minerva::new(source);
    minerva.on_wall_clock(now_unix_ms);
    minerva.restore(common::set_up());
    minerva.set_item_card_size(CARD);
    minerva.on_game_window(Some(common::window_on_wide_screen(GAME)));
    common::found_title(&mut minerva, common::title_on(GAME), 0);
    minerva.restore_market_prices(a_players_lines());
    minerva.tick(0);
    minerva
}

fn bronze_ore_price(minerva: &mut Minerva, at_ms: u64) -> Option<ShopPrice> {
    card(&press_over(minerva, "Bronze Ore", at_ms)).map(|card| card.shop)
}

#[test]
fn until_osmss_item_files_arrive_the_owl_says_they_are_loading() {
    let mut minerva = started_with(FakeSource::osms_offline().answering_item_set(vec![Poll::Pending]));

    let state = press_over(&mut minerva, "Bronze Ore", 1_000);

    assert_eq!(state.item_card, None);
    assert_eq!(owl_says(&state), card_line(ItemLookup::ItemsLoading));
}

#[test]
fn with_osms_unreachable_and_no_item_files_saved_the_owl_says_so_and_they_are_asked_for_a_minute_on() {
    let source = FakeSource::osms_offline();
    let asked = source.item_set_requests.clone();
    let mut minerva = started_with(source);
    assert_eq!(asked.load(Ordering::SeqCst), 1);

    let state = press_over(&mut minerva, "Bronze Ore", 1_000);
    assert_eq!(owl_says(&state), card_line(ItemLookup::ItemsUnavailable));

    minerva.tick(59_000);
    assert_eq!(asked.load(Ordering::SeqCst), 1, "not on every tick");
    minerva.tick(60_000);
    assert_eq!(asked.load(Ordering::SeqCst), 2);
}

#[test]
fn item_files_that_dont_read_with_none_saved_say_the_card_needs_an_update() {
    let mut minerva = started_with(FakeSource::osms_offline().answering_item_set(vec![changed_format()]));

    let state = press_over(&mut minerva, "Bronze Ore", 1_000);

    assert_eq!(owl_says(&state), card_line(ItemLookup::ItemsFormatChanged));
}

#[test]
fn item_files_that_dont_read_leave_the_map_set_as_it_is() {
    let mut minerva = started_with(FakeSource::osms().answering_item_set(vec![changed_format()]));

    assert_eq!(minerva.tick(1_000).recognition, Recognition::Ready);
}

#[test]
fn item_files_saved_under_a_day_ago_are_used_at_launch_without_fetching_them() {
    let source = FakeSource::osms_offline().with_items(bronze_ore_at(500)).with_saved_items(bronze_ore_at(450), SAVED_AT);
    let asked = source.item_set_requests.clone();
    let mut minerva = started_at(source, SAVED_AT + DAY - 60_000);

    assert_eq!(bronze_ore_price(&mut minerva, 1_000), Some(ShopPrice::Sells { mesos: 450 }));
    assert_eq!(asked.load(Ordering::SeqCst), 0);
}

#[test]
fn item_files_saved_over_a_day_ago_are_fetched_afresh_at_launch() {
    let source = FakeSource::osms_offline().with_items(bronze_ore_at(500)).with_saved_items(bronze_ore_at(450), SAVED_AT);
    let mut minerva = started_at(source, SAVED_AT + DAY + 60_000);

    assert_eq!(bronze_ore_price(&mut minerva, 1_000), Some(ShopPrice::Sells { mesos: 500 }));
}

#[test]
fn with_osms_unreachable_the_item_files_saved_are_used_however_old() {
    let source = FakeSource::osms_offline().with_saved_items(bronze_ore_at(450), SAVED_AT);
    let mut minerva = started_at(source, SAVED_AT + 30 * DAY);

    assert_eq!(bronze_ore_price(&mut minerva, 1_000), Some(ShopPrice::Sells { mesos: 450 }));
}

/// Minerva was updated since: the item files the old version saved are fetched afresh at
/// launch however young, as the new one may read files the old one couldn't.
#[test]
fn item_files_another_version_saved_are_fetched_afresh_at_launch() {
    for version in [Some("0.0.1"), None] {
        let source = FakeSource::osms_offline()
            .with_items(bronze_ore_at(500))
            .with_saved_items(bronze_ore_at(450), SAVED_AT)
            .saved_by(version);
        let mut minerva = started_at(source, SAVED_AT + 60_000);

        assert_eq!(bronze_ore_price(&mut minerva, 1_000), Some(ShopPrice::Sells { mesos: 500 }), "{version:?}");
    }
}

#[test]
fn with_osms_unreachable_item_files_another_version_saved_are_used() {
    let source = FakeSource::osms_offline().with_saved_items(bronze_ore_at(450), SAVED_AT).saved_by(Some("0.0.1"));
    let mut minerva = started_at(source, SAVED_AT + 60_000);

    assert_eq!(bronze_ore_price(&mut minerva, 1_000), Some(ShopPrice::Sells { mesos: 450 }));
}

#[test]
fn item_files_are_fetched_afresh_every_day_and_swapped_in_once_they_read() {
    let answers = vec![Poll::Ready(Ok(bronze_ore_at(450).files())), changed_format(), Poll::Ready(Ok(bronze_ore_at(500).files()))];
    let source = FakeSource::osms_offline().answering_item_set(answers);
    let asked = source.item_set_requests.clone();
    let mut minerva = started_at(source, SAVED_AT);

    minerva.tick(DAY - 1_000);
    assert_eq!(asked.load(Ordering::SeqCst), 1);
    minerva.tick(DAY);
    assert_eq!(asked.load(Ordering::SeqCst), 2);
    assert_eq!(bronze_ore_price(&mut minerva, DAY + 1_000), Some(ShopPrice::Sells { mesos: 450 }), "kept: the new ones didn't read");

    minerva.tick(2 * DAY);
    assert_eq!(bronze_ore_price(&mut minerva, 2 * DAY + 1_000), Some(ShopPrice::Sells { mesos: 500 }));
}

#[test]
fn a_card_from_item_files_saved_over_7_days_ago_says_it_is_a_saved_copy_from_then() {
    let source = FakeSource::osms_offline().with_saved_items(shop(), SAVED_AT);
    let mut minerva = started_at(source, SAVED_AT + 7 * DAY + 60_000);

    let card = card(&press_over(&mut minerva, "Bronze Ore", 1_000)).expect("a card");

    assert_eq!(card.saved_copy_from_unix_ms, Some(SAVED_AT));
}

#[test]
fn a_card_from_item_files_saved_under_7_days_ago_says_nothing_of_it() {
    let source = FakeSource::osms_offline().with_saved_items(shop(), SAVED_AT);
    let mut minerva = started_at(source, SAVED_AT + 7 * DAY - 60_000);

    let card = card(&press_over(&mut minerva, "Bronze Ore", 1_000)).expect("a card");

    assert_eq!(card.saved_copy_from_unix_ms, None);
}

/// MeowDB's search, made up in its shape: Bronze Ore, and the two Blue Moons.
fn made_up_search(query: &str) -> Result<Vec<ItemHit>, SourceError> {
    let answer = match query {
        "Bronze Ore" => r#"{"items":[{"id":105,"name":"Bronze Ore","sub":"Ore"},{"id":106,"name":"Bronze Plate","sub":"Ore"}]}"#,
        "Blue Moon" => {
            r#"{"items":[{"id":901,"name":"Blue Moon","sub":"Overall"},{"id":902,"name":"Blue Moon","sub":"Earring"}]}"#
        }
        "Red Potion" => {
            r#"{"items":[{"id":801,"name":"Red Potion","sub":"Potion"},{"id":802,"name":"Red Potion","sub":"Potion"}]}"#
        }
        _ => return Err(SourceError::Unreachable(format!("no made-up answer for {query:?}"))),
    };
    meowdb::read_item_search(answer)
}

fn with_meowdb() -> Minerva {
    started_with(FakeSource::osms_offline().with_items(namesakes()).with_item_searches(made_up_search))
}

#[test]
fn clicking_the_cards_name_opens_the_items_meowdb_page_through_meowdbs_search() {
    let mut minerva = with_meowdb();
    press_over(&mut minerva, "Bronze Ore", 1_000);

    minerva.open_card_meowdb_page(2_000);

    assert_eq!(requests(&mut minerva), [Request::OpenInBrowser { url: meowdb::item_url("105") }]);
}

#[test]
fn of_meowdb_items_sharing_the_name_the_one_of_the_cards_kind_opens() {
    let mut minerva = with_meowdb();
    press_over(&mut minerva, "Blue Moon", 1_000);
    minerva.pick_card_item("01032001");

    minerva.open_card_meowdb_page(2_000);

    assert_eq!(requests(&mut minerva), [Request::OpenInBrowser { url: meowdb::item_url("902") }]);
}

#[test]
fn of_meowdb_items_sharing_the_name_none_of_the_cards_kind_are_listed_by_the_owl_to_pick() {
    let mut minerva = with_meowdb();
    press_over(&mut minerva, "Red Potion", 1_000);

    let state = minerva.open_card_meowdb_page(2_000).clone();

    assert!(requests(&mut minerva).is_empty());
    assert!(matches!(owl_says(&state), Some((ItemLookup::Choose { .. }, Hotkey::ItemLookup))), "{:?}", state.item_lookup);
}

/// What the market section's buttons open for the card showing.
fn market_page(minerva: &Minerva) -> Option<String> {
    minerva.open_card_market().map(|request| match request {
        Request::OpenInBrowser { url } => url,
        other => panic!("{other:?}"),
    })
}

#[test]
fn the_cards_market_section_opens_the_items_page_on_cozy_markets_in_the_players_world() {
    let mut minerva = started();
    assert_eq!(market_page(&minerva), None, "no card");

    press_over(&mut minerva, "Bronze Ore", 1_000);
    // Through the site, which knows Cozy Markets' number for the item.
    assert_eq!(market_page(&minerva).as_deref(), Some("https://owlofminerva.app/api/market-page/4010000"));

    minerva.act(Action::SetMarketWorld { world: World::Zenith });
    assert_eq!(market_page(&minerva).as_deref(), Some("https://owlofminerva.app/api/market-page/4010000?world=zenith"));
}

#[test]
fn of_items_that_look_alike_the_market_page_is_the_first_ones_whose_prices_the_card_keeps() {
    let mut minerva = started_with(FakeSource::osms_offline().with_items(namesakes()));

    press_over(&mut minerva, "Red Potion", 1_000);

    assert_eq!(market_page(&minerva).as_deref(), Some("https://owlofminerva.app/api/market-page/2000000"));
}

#[test]
fn of_items_sharing_a_name_the_market_page_is_the_picked_ones_and_none_before_the_pick() {
    let mut minerva = started_with(FakeSource::osms_offline().with_items(namesakes()));
    press_over(&mut minerva, "Blue Moon", 1_000);
    assert_eq!(market_page(&minerva), None, "the player hasn't picked one");

    minerva.pick_card_item("01032001");

    assert_eq!(market_page(&minerva).as_deref(), Some("https://owlofminerva.app/api/market-page/1032001"));
}

#[test]
fn the_card_credits_osms_for_its_data_and_the_sites_it_links_to() {
    let card = card_of(shop(), "Bronze Ore");

    assert_eq!(card.credit, "Data: OSMS Data Explorer · Pages: NiaMeowDB, Cozy Markets");
}

#[test]
fn a_card_dragged_by_its_bar_stays_where_the_player_left_it() {
    let mut minerva = started();
    press_over(&mut minerva, "Bronze Ore", 1_000);

    minerva.act(Action::ItemCardMoved { x: 1500, y: 300 });
    let state = minerva.tick(60_000).clone();

    assert_eq!(state.item_card_placement, Some(ScreenRect { x: 1500, y: 300, width: 300, height: 160 }));
}

#[test]
fn a_card_dragged_over_the_minimap_title_moves_off_it() {
    let mut minerva = started();
    press_over(&mut minerva, "Bronze Ore", 1_000);

    let state = minerva.act(Action::ItemCardMoved { x: 1000, y: 140 }).clone();

    let placed = state.item_card_placement.expect("the card shows");
    assert!(!overlaps(placed, TITLE_FOUND_AT), "{placed:?}");
}

#[test]
fn a_dragged_card_moves_with_the_game_window() {
    let mut minerva = started();
    press_over(&mut minerva, "Bronze Ore", 1_000);
    minerva.act(Action::ItemCardMoved { x: 1500, y: 300 });

    let moved = ScreenRect { x: GAME.x + 100, ..GAME };
    let state = minerva.on_game_window(Some(common::window_on_wide_screen(moved))).clone();

    assert_eq!(state.item_card_placement.map(|at| (at.x, at.y)), Some((1600, 300)));
}

#[test]
fn the_next_card_opens_at_the_pointer_again() {
    let mut minerva = started();
    press_over(&mut minerva, "Bronze Ore", 1_000);
    minerva.act(Action::ItemCardMoved { x: 1500, y: 300 });

    let state = press_over(&mut minerva, "Red Potion", 2_000);

    assert_eq!(state.item_card_placement, Some(ScreenRect { x: 1008, y: 588, width: 300, height: 160 }));
}

/// The Market Lines on the card showing, each as its name and the mesos on it.
fn market(state: &PanelState) -> Vec<(String, Option<u64>)> {
    let card = card(state).expect("a card");
    card.market.into_iter().map(|line| (line.name, line.price.map(|price| price.mesos))).collect()
}

/// What the card's market section has open.
fn editing(state: &PanelState) -> Option<MarketEdit> {
    card(state).expect("a card").market_edit
}

/// The ID of the card's Market Line named `name`.
fn line(state: &PanelState, name: &str) -> String {
    let card = card(state).expect("a card");
    card.market.into_iter().find(|line| line.name == name).map(|line| line.id).unwrap_or_else(|| panic!("no line {name:?}"))
}

/// The player clicked the price on the card's line named `name` and typed `typed`, then
/// Enter.
fn set_price(minerva: &mut Minerva, state: &PanelState, name: &str, typed: &str) -> PanelState {
    minerva.edit_card_market_price(&line(state, name));
    minerva.enter_card_market(typed).clone()
}

/// The player clicked the + on the card's market heading and named the new line `name`.
fn add_line(minerva: &mut Minerva, name: &str) -> PanelState {
    minerva.act(Action::AddCardMarketLine);
    minerva.enter_card_market_line(name).clone()
}

fn not_set(names: &[&str]) -> Vec<(String, Option<u64>)> {
    names.iter().map(|name| (name.to_string(), None)).collect()
}

#[test]
fn a_new_players_card_has_cozy_markets_going_rate_and_no_lines_of_their_own() {
    let mut minerva = started();
    minerva.restore_market_prices(SavedMarketPrices::default());

    let state = press_over(&mut minerva, "Bronze Ore", 1_000);

    assert!(market(&state).is_empty());
    let loading = MarketRows { going_rate: SourceRow::Loading, any_roll: false, world: World::Windia };
    assert_eq!(card(&state).expect("a card").market_rows, Some(Box::new(loading)));
    assert_eq!(editing(&state), None);
}

#[test]
fn clicking_a_lines_price_opens_its_field_for_the_player_to_type_in() {
    let mut minerva = started();
    let state = press_over(&mut minerva, "Bronze Ore", 1_000);
    let id = line(&state, "Your price");
    assert!(!state.item_card_takes_keyboard, "a click on the card leaves the keyboard with the game");

    let state = minerva.edit_card_market_price(&id).clone();

    assert_eq!(editing(&state), Some(MarketEdit::Price { line: id, not_a_price: None }));
    assert!(state.item_card_takes_keyboard, "the field takes the typing");
}

#[test]
fn the_price_the_player_types_is_kept_with_the_day_they_set_it() {
    let mut minerva = started_at(FakeSource::osms_offline().with_items(shop()), SAVED_AT);
    let state = press_over(&mut minerva, "Bronze Ore", 1_000);

    let state = set_price(&mut minerva, &state, "Your price", "450,000");

    let card = card(&state).expect("a card");
    assert_eq!(card.market[0].price, Some(MarketPrice { mesos: 450_000, set_at_unix_ms: Some(SAVED_AT) }));
    assert_eq!(card.market_edit, None);
}

#[test]
fn prices_are_typed_as_players_write_them() {
    for (typed, mesos) in [
        ("450000", 450_000),
        ("450k", 450_000),
        ("450K", 450_000),
        ("1.2m", 1_200_000),
        ("1.25M", 1_250_000),
        ("2b", 2_000_000_000),
        (" 1 200 000 mesos ", 1_200_000),
        ("999", 999),
        ("0", 0),
    ] {
        let mut minerva = started();
        let state = press_over(&mut minerva, "Bronze Ore", 1_000);
        let state = set_price(&mut minerva, &state, "Your price", typed);
        assert_eq!(market(&state)[0].1, Some(mesos), "{typed:?}");
    }
}

#[test]
fn what_isnt_a_price_keeps_the_field_open_saying_so_and_the_price_as_it_was() {
    let mut minerva = started();
    let state = press_over(&mut minerva, "Bronze Ore", 1_000);
    let state = set_price(&mut minerva, &state, "Your price", "450k");
    let id = line(&state, "Your price");

    for typed in ["lots", "4.5.6k", "12x", "k", "-5"] {
        let state = set_price(&mut minerva, &state, "Your price", typed);
        assert_eq!(market(&state)[0].1, Some(450_000), "{typed:?}");
        assert_eq!(editing(&state), Some(MarketEdit::Price { line: id.clone(), not_a_price: Some(typed.into()) }), "{typed:?}");
    }
}

#[test]
fn an_empty_field_clears_the_price() {
    let mut minerva = started();
    let state = press_over(&mut minerva, "Bronze Ore", 1_000);
    let state = set_price(&mut minerva, &state, "Your price", "450k");

    let state = set_price(&mut minerva, &state, "Your price", "  ");

    assert_eq!(market(&state), not_set(&["Your price"]));
    assert_eq!(editing(&state), None);
}

#[test]
fn cancelling_closes_the_field_and_keeps_the_price_as_it_was() {
    let mut minerva = started();
    let state = press_over(&mut minerva, "Bronze Ore", 1_000);
    let state = set_price(&mut minerva, &state, "Your price", "450k");
    minerva.edit_card_market_price(&line(&state, "Your price"));

    let state = minerva.act(Action::CancelCardMarket).clone();

    assert_eq!(market(&state), [("Your price".to_string(), Some(450_000))]);
    assert_eq!(editing(&state), None);
}

#[test]
fn each_item_keeps_its_own_price_and_shows_it_on_its_next_card() {
    let mut minerva = started();
    let state = press_over(&mut minerva, "Bronze Ore", 1_000);
    set_price(&mut minerva, &state, "Your price", "450k");

    let other = press_over(&mut minerva, "Red Potion", 2_000);
    assert_eq!(market(&other), not_set(&["Your price"]));

    let again = press_over(&mut minerva, "Bronze Ore", 3_000);
    assert_eq!(market(&again), [("Your price".to_string(), Some(450_000))]);
}

#[test]
fn items_that_look_alike_keep_one_price() {
    let mut minerva = started_with(FakeSource::osms_offline().with_items(namesakes()));
    let state = press_over(&mut minerva, "Red Potion", 1_000);
    set_price(&mut minerva, &state, "Your price", "40");

    let state = press_over(&mut minerva, "Red Potion", 2_000);

    assert_eq!(market(&state), [("Your price".to_string(), Some(40))]);
}

#[test]
fn the_prices_and_lines_are_saved_and_restored_at_the_next_launch() {
    let mut minerva = started_at(FakeSource::osms_offline().with_items(shop()), SAVED_AT);
    let before = minerva.market_prices_revision();
    press_over(&mut minerva, "Bronze Ore", 1_000);
    let state = add_line(&mut minerva, "Lowest ask");
    let state = set_price(&mut minerva, &state, "Lowest ask", "450k");
    assert_ne!(minerva.market_prices_revision(), before, "a change to save");

    let saved = serde_json::to_string(&minerva.market_prices()).expect("saves as JSON");
    let mut next = started_at(FakeSource::osms_offline().with_items(shop()), SAVED_AT + DAY);
    next.restore_market_prices(serde_json::from_str(&saved).expect("reads back"));
    let restored = press_over(&mut next, "Bronze Ore", 1_000);

    assert_eq!(card(&restored).expect("a card").market, card(&state).expect("a card").market);
    assert_eq!(market(&restored), [("Your price".to_string(), None), ("Lowest ask".to_string(), Some(450_000))]);
}

#[test]
fn a_price_kept_before_there_were_lines_is_on_the_first_line() {
    let mut minerva = started();
    // As Minerva 0.8.0 saved them: one price per item.
    let kept = r#"{"version":1,"items":{"04010000":{"mesos":450000,"setAtUnixMs":1790812800000}}}"#;
    minerva.restore_market_prices(serde_json::from_str(kept).expect("reads"));

    let state = press_over(&mut minerva, "Bronze Ore", 1_000);

    assert_eq!(market(&state), [("Your price".to_string(), Some(450_000))]);
    assert_eq!(minerva.market_prices().version, 3, "saved in the shape with lines from then on");
}

#[test]
fn the_first_lines_field_opens_as_the_one_price_did_in_older_bug_reports() {
    let mut minerva = started();
    press_over(&mut minerva, "Bronze Ore", 1_000);

    let state = minerva.act(Action::EditCardMarket).clone();

    assert_eq!(editing(&state), Some(MarketEdit::Price { line: line(&state, "Your price"), not_a_price: None }));
}

#[test]
fn a_new_card_or_closing_the_card_closes_its_field() {
    let mut minerva = started();
    let state = press_over(&mut minerva, "Bronze Ore", 1_000);
    let id = line(&state, "Your price");
    minerva.edit_card_market_price(&id);

    let state = press_over(&mut minerva, "Bronze Ore", 2_000);
    assert_eq!(editing(&state), None, "a new card");

    minerva.edit_card_market_price(&id);
    let state = minerva.close_item_card().clone();
    assert_eq!(state.item_card, None);
    minerva.enter_card_market("450k");
    let state = press_over(&mut minerva, "Bronze Ore", 3_000);
    assert_eq!(market(&state), not_set(&["Your price"]), "nothing was being typed once it closed");
}

#[test]
fn without_a_card_there_is_no_price_to_type() {
    let mut minerva = started();
    minerva.edit_card_market_price("1");
    minerva.enter_card_market("450k");

    let state = press_over(&mut minerva, "Bronze Ore", 1_000);

    assert_eq!(market(&state), not_set(&["Your price"]));
}

#[test]
fn a_choice_has_no_market_section_to_open() {
    let mut minerva = started_with(FakeSource::osms_offline().with_items(namesakes()));
    press_over(&mut minerva, "Blue Moon", 1_000);

    minerva.edit_card_market_price("1");
    minerva.act(Action::AddCardMarketLine);
    let state = minerva.pick_card_item("01002067").clone();

    assert_eq!(editing(&state), None);
}

#[test]
fn the_plus_opens_a_new_lines_name_field() {
    let mut minerva = started();
    press_over(&mut minerva, "Bronze Ore", 1_000);

    let state = minerva.act(Action::AddCardMarketLine).clone();

    assert_eq!(editing(&state), Some(MarketEdit::Name { line: None, problem: None }));
}

#[test]
fn a_line_added_shows_last_on_every_card_with_no_prices_yet() {
    let mut minerva = started();
    press_over(&mut minerva, "Bronze Ore", 1_000);

    let state = add_line(&mut minerva, "  Lowest ask ");
    assert_eq!(market(&state), not_set(&["Your price", "Lowest ask"]));
    assert_eq!(editing(&state), None);

    let other = press_over(&mut minerva, "Red Potion", 2_000);
    assert_eq!(market(&other), not_set(&["Your price", "Lowest ask"]));
}

#[test]
fn each_line_keeps_its_own_price_for_the_item() {
    let mut minerva = started();
    press_over(&mut minerva, "Bronze Ore", 1_000);
    add_line(&mut minerva, "Typical");
    let state = add_line(&mut minerva, "Lowest ask");

    let state = set_price(&mut minerva, &state, "Typical", "500k");
    let state = set_price(&mut minerva, &state, "Lowest ask", "450k");

    assert_eq!(
        market(&state),
        [("Your price".to_string(), None), ("Typical".to_string(), Some(500_000)), ("Lowest ask".to_string(), Some(450_000))]
    );
}

#[test]
fn a_line_needs_a_name_no_other_line_has() {
    let mut minerva = started();
    press_over(&mut minerva, "Bronze Ore", 1_000);
    minerva.act(Action::AddCardMarketLine);

    let state = minerva.enter_card_market_line("   ").clone();
    assert_eq!(editing(&state), Some(MarketEdit::Name { line: None, problem: Some(NameProblem::Empty) }));

    let state = minerva.enter_card_market_line("YOUR PRICE").clone();
    let taken = NameProblem::Taken { name: "YOUR PRICE".into() };
    assert_eq!(editing(&state), Some(MarketEdit::Name { line: None, problem: Some(taken) }));
    assert_eq!(market(&state), not_set(&["Your price"]), "nothing added");
}

#[test]
fn clicking_a_lines_name_opens_its_name_field() {
    let mut minerva = started();
    let state = press_over(&mut minerva, "Bronze Ore", 1_000);
    let id = line(&state, "Your price");

    let state = minerva.edit_card_market_line(&id).clone();

    assert_eq!(editing(&state), Some(MarketEdit::Name { line: Some(id), problem: None }));
}

#[test]
fn a_line_renamed_keeps_its_prices_and_may_change_only_its_case() {
    let mut minerva = started();
    let state = press_over(&mut minerva, "Bronze Ore", 1_000);
    let state = set_price(&mut minerva, &state, "Your price", "450k");
    let id = line(&state, "Your price");

    minerva.edit_card_market_line(&id);
    let state = minerva.enter_card_market_line("Typical").clone();
    assert_eq!(market(&state), [("Typical".to_string(), Some(450_000))]);
    assert_eq!(line(&state, "Typical"), id, "the same line");

    minerva.edit_card_market_line(&id);
    let state = minerva.enter_card_market_line("TYPICAL").clone();
    assert_eq!(market(&state), [("TYPICAL".to_string(), Some(450_000))]);
    assert_eq!(editing(&state), None);
}

#[test]
fn a_line_cant_take_another_lines_name() {
    let mut minerva = started();
    press_over(&mut minerva, "Bronze Ore", 1_000);
    let state = add_line(&mut minerva, "Typical");
    let id = line(&state, "Typical");

    minerva.edit_card_market_line(&id);
    let state = minerva.enter_card_market_line("your price").clone();

    let taken = NameProblem::Taken { name: "your price".into() };
    assert_eq!(editing(&state), Some(MarketEdit::Name { line: Some(id), problem: Some(taken) }));
    assert_eq!(market(&state), not_set(&["Your price", "Typical"]));
}

#[test]
fn removing_a_line_asks_first_saying_how_many_prices_go_with_it() {
    let mut minerva = started();
    press_over(&mut minerva, "Bronze Ore", 1_000);
    let state = add_line(&mut minerva, "Typical");
    set_price(&mut minerva, &state, "Typical", "500k");
    let state = press_over(&mut minerva, "Red Potion", 2_000);
    set_price(&mut minerva, &state, "Typical", "30");
    let id = line(&state, "Typical");

    minerva.edit_card_market_line(&id);
    let state = minerva.act(Action::AskRemoveCardMarketLine).clone();

    assert_eq!(editing(&state), Some(MarketEdit::Remove { line: id, prices: 2 }));
    assert_eq!(market(&state), [("Your price".to_string(), None), ("Typical".to_string(), Some(30))], "nothing gone yet");
}

#[test]
fn keep_leaves_the_line_as_it_was() {
    let mut minerva = started();
    let state = press_over(&mut minerva, "Bronze Ore", 1_000);
    let state = set_price(&mut minerva, &state, "Your price", "450k");
    minerva.edit_card_market_line(&line(&state, "Your price"));
    minerva.act(Action::AskRemoveCardMarketLine);

    let state = minerva.act(Action::CancelCardMarket).clone();

    assert_eq!(market(&state), [("Your price".to_string(), Some(450_000))]);
    assert_eq!(editing(&state), None);
}

#[test]
fn a_line_removed_goes_from_every_card_with_its_prices() {
    let mut minerva = started();
    press_over(&mut minerva, "Bronze Ore", 1_000);
    let state = add_line(&mut minerva, "Typical");
    let state = set_price(&mut minerva, &state, "Typical", "500k");
    minerva.edit_card_market_line(&line(&state, "Typical"));
    minerva.act(Action::AskRemoveCardMarketLine);

    let state = minerva.act(Action::RemoveCardMarketLine).clone();
    assert_eq!(market(&state), not_set(&["Your price"]));
    assert_eq!(editing(&state), None);

    let state = add_line(&mut minerva, "Typical");
    assert_eq!(market(&state), not_set(&["Your price", "Typical"]), "a line of that name again starts with no prices");
}

#[test]
fn only_a_lines_own_name_field_asks_to_remove_it() {
    let mut minerva = started();
    let state = press_over(&mut minerva, "Bronze Ore", 1_000);
    let id = line(&state, "Your price");

    let state = minerva.act(Action::RemoveCardMarketLine).clone();
    assert_eq!(market(&state), not_set(&["Your price"]), "never without asking");

    minerva.edit_card_market_price(&id);
    let state = minerva.act(Action::AskRemoveCardMarketLine).clone();
    assert_eq!(editing(&state), Some(MarketEdit::Price { line: id, not_a_price: None }), "not from its price field");

    minerva.act(Action::AddCardMarketLine);
    let state = minerva.act(Action::AskRemoveCardMarketLine).clone();
    assert_eq!(editing(&state), Some(MarketEdit::Name { line: None, problem: None }), "not from a new line's");
}

#[test]
fn with_every_line_removed_the_card_has_none_until_the_player_adds_one() {
    let mut minerva = started();
    let state = press_over(&mut minerva, "Bronze Ore", 1_000);
    minerva.edit_card_market_line(&line(&state, "Your price"));
    minerva.act(Action::AskRemoveCardMarketLine);

    let state = minerva.act(Action::RemoveCardMarketLine).clone();
    assert_eq!(market(&state), []);
    let saved = serde_json::to_string(&minerva.market_prices()).expect("saves as JSON");
    let mut next = started();
    next.restore_market_prices(serde_json::from_str(&saved).expect("reads back"));
    assert_eq!(market(&press_over(&mut next, "Bronze Ore", 1_000)), [], "and none at the next launch");

    let state = add_line(&mut minerva, "Typical");
    assert_eq!(market(&state), not_set(&["Typical"]));
}

#[test]
fn a_line_keeps_the_id_it_was_saved_with_and_a_new_line_takes_none_of_theirs() {
    let mut minerva = started();
    // Lines as a tool of the player's own might write them, beside the player's.
    let kept = r#"{"version":3,"lines":[
        {"id":"1","name":"Your price","prices":{}},
        {"id":"tool-typical","name":"Typical","prices":{"04010000":{"mesos":500000}}},
        {"id":"4","name":"Mine","prices":{}}]}"#;
    minerva.restore_market_prices(serde_json::from_str(kept).expect("reads"));
    let state = press_over(&mut minerva, "Bronze Ore", 1_000);
    assert_eq!(line(&state, "Typical"), "tool-typical");

    let state = add_line(&mut minerva, "Lowest ask");

    let ids: Vec<String> = card(&state).expect("a card").market.into_iter().map(|line| line.id).collect();
    assert_eq!(ids, ["1", "tool-typical", "4", "5"]);
    assert_eq!(market(&state)[1], ("Typical".to_string(), Some(500_000)));
}

#[test]
fn a_field_left_open_on_a_line_that_goes_closes() {
    let mut minerva = started();
    let state = press_over(&mut minerva, "Bronze Ore", 1_000);
    minerva.edit_card_market_price(&line(&state, "Your price"));

    let state = minerva.restore_market_prices(serde_json::from_str(r#"{"version":2,"lines":[]}"#).unwrap()).clone();

    assert_eq!(editing(&state), None);
}

/// What a tool of the player's own leaves in `market-imports` (ADR 0013), as it writes it.
fn import(json: &str) -> MarketImport {
    serde_json::from_str(json).expect("reads")
}

/// A tool's "Typical" line, pricing Bronze Ore at `mesos` as of `at`.
fn typical(mesos: u64, at: u64) -> MarketImport {
    import(&format!(
        r#"{{"version":2,"lines":[{{"id":"tool-typical","name":"Typical","prices":{{"04010000":{{"mesos":{mesos},"setAtUnixMs":{at}}}}}}}]}}"#
    ))
}

#[test]
fn prices_a_tool_leaves_show_on_its_own_line_at_the_end_while_minerva_runs() {
    let mut minerva = started();
    let state = press_over(&mut minerva, "Bronze Ore", 1_000);
    set_price(&mut minerva, &state, "Your price", "450k");
    let before = minerva.market_prices_revision();

    let state = minerva.import_market_prices(typical(500_000, SAVED_AT)).clone();

    assert_eq!(market(&state), [("Your price".to_string(), Some(450_000)), ("Typical".to_string(), Some(500_000))]);
    assert_eq!(line(&state, "Typical"), "tool-typical");
    assert_eq!(card(&state).expect("a card").market[1].price, Some(MarketPrice { mesos: 500_000, set_at_unix_ms: Some(SAVED_AT) }));
    assert_ne!(minerva.market_prices_revision(), before, "a change to save");
}

#[test]
fn an_imported_price_takes_the_place_of_an_older_one_on_its_line() {
    let mut minerva = started();
    minerva.import_market_prices(typical(500_000, SAVED_AT));

    minerva.import_market_prices(typical(520_000, SAVED_AT + DAY));
    let state = press_over(&mut minerva, "Bronze Ore", 1_000);

    assert_eq!(market(&state), [("Your price".to_string(), None), ("Typical".to_string(), Some(520_000))]);
}

#[test]
fn a_price_the_player_typed_after_the_imported_one_was_set_stays() {
    let mut minerva = started_at(FakeSource::osms_offline().with_items(shop()), SAVED_AT);
    minerva.import_market_prices(typical(500_000, SAVED_AT - DAY));
    let state = press_over(&mut minerva, "Bronze Ore", 1_000);
    set_price(&mut minerva, &state, "Typical", "480k");
    let before = minerva.market_prices_revision();

    let state = minerva.import_market_prices(typical(500_000, SAVED_AT - DAY)).clone();
    assert_eq!(market(&state)[1], ("Typical".to_string(), Some(480_000)));
    assert_eq!(minerva.market_prices_revision(), before, "nothing to save");

    let state = minerva.import_market_prices(typical(510_000, SAVED_AT + DAY)).clone();
    assert_eq!(market(&state)[1], ("Typical".to_string(), Some(510_000)), "set since the player typed theirs");
}

#[test]
fn an_import_leaves_the_prices_it_doesnt_name_and_removes_nothing() {
    let mut minerva = started();
    let state = press_over(&mut minerva, "Red Potion", 1_000);
    set_price(&mut minerva, &state, "Your price", "30");
    minerva.import_market_prices(import(
        r#"{"version":2,"lines":[{"id":"tool-typical","name":"Typical","prices":{"02000000":{"mesos":40,"setAtUnixMs":1}}}]}"#,
    ));

    minerva.import_market_prices(typical(500_000, SAVED_AT));
    minerva.import_market_prices(import(r#"{"version":2,"lines":[]}"#));

    let potion = press_over(&mut minerva, "Red Potion", 2_000);
    assert_eq!(market(&potion), [("Your price".to_string(), Some(30)), ("Typical".to_string(), Some(40))]);
    let ore = press_over(&mut minerva, "Bronze Ore", 3_000);
    assert_eq!(market(&ore), [("Your price".to_string(), None), ("Typical".to_string(), Some(500_000))]);
}

#[test]
fn an_imported_line_keeps_the_name_and_place_the_player_gave_it() {
    let mut minerva = started();
    minerva.import_market_prices(typical(500_000, SAVED_AT));
    press_over(&mut minerva, "Bronze Ore", 1_000);
    minerva.edit_card_market_line("tool-typical");
    minerva.enter_card_market_line("Median");
    let state = add_line(&mut minerva, "Mine");
    assert_eq!(market(&state), [("Your price".to_string(), None), ("Median".to_string(), Some(500_000)), ("Mine".to_string(), None)]);

    let state = minerva.import_market_prices(typical(520_000, SAVED_AT + DAY)).clone();

    assert_eq!(market(&state), [("Your price".to_string(), None), ("Median".to_string(), Some(520_000)), ("Mine".to_string(), None)]);
}

#[test]
fn an_imported_line_named_as_another_line_is_numbered() {
    let mut minerva = started();
    press_over(&mut minerva, "Bronze Ore", 1_000);
    add_line(&mut minerva, "Typical");
    add_line(&mut minerva, "typical 2");

    let state = minerva.import_market_prices(typical(500_000, SAVED_AT)).clone();

    assert_eq!(market(&state)[3], ("Typical 3".to_string(), Some(500_000)));
    assert_eq!(line(&state, "Typical 3"), "tool-typical");
}

#[test]
fn an_imported_line_named_only_with_spaces_is_named_by_its_id() {
    let mut minerva = started();

    minerva.import_market_prices(import(r#"{"version":2,"lines":[{"id":"tool-ask","name":"  ","prices":{}}]}"#));

    let state = press_over(&mut minerva, "Bronze Ore", 1_000);
    assert_eq!(market(&state), not_set(&["Your price", "tool-ask"]));
}

#[test]
fn a_line_the_player_removed_comes_back_with_the_next_import_that_names_it() {
    let mut minerva = started();
    minerva.import_market_prices(typical(500_000, SAVED_AT));
    press_over(&mut minerva, "Bronze Ore", 1_000);
    minerva.edit_card_market_line("tool-typical");
    minerva.act(Action::AskRemoveCardMarketLine);
    let state = minerva.act(Action::RemoveCardMarketLine).clone();
    assert_eq!(market(&state), not_set(&["Your price"]));

    let state = minerva.import_market_prices(typical(500_000, SAVED_AT)).clone();

    assert_eq!(market(&state), [("Your price".to_string(), None), ("Typical".to_string(), Some(500_000))]);
}

#[test]
fn a_field_left_open_stays_open_through_an_import() {
    let mut minerva = started();
    let state = press_over(&mut minerva, "Bronze Ore", 1_000);
    let id = line(&state, "Your price");
    minerva.edit_card_market_price(&id);

    let state = minerva.import_market_prices(typical(500_000, SAVED_AT)).clone();

    assert_eq!(editing(&state), Some(MarketEdit::Price { line: id, not_a_price: None }));
}

#[test]
fn imported_prices_are_saved_with_the_rest_and_restored_at_the_next_launch() {
    let mut minerva = started();
    minerva.import_market_prices(typical(500_000, SAVED_AT));

    let saved = serde_json::to_string(&minerva.market_prices()).expect("saves as JSON");
    let mut next = started();
    next.restore_market_prices(serde_json::from_str(&saved).expect("reads back"));

    let state = press_over(&mut next, "Bronze Ore", 1_000);
    assert_eq!(market(&state), [("Your price".to_string(), None), ("Typical".to_string(), Some(500_000))]);
}

// Cozy Markets' Going rate on the card (ADR 0034): the site's Worker answers in its shape, made
// up here; nothing real from Cozy Markets is in the tests.

/// When Cozy Markets made the made-up file: a little before `SAVED_AT`. Its next is due 6 hours
/// after that.
const MADE: u64 = SAVED_AT - 10 * 60_000;
const NEXT: u64 = MADE + 6 * 60 * 60_000;

/// The made-up Worker's answer, in its shape, for `world`: when the file was made and its next
/// is due (`null` both while it has none), and the items given.
fn worker_in(world: &str, items: Option<&str>) -> MarketAnswer {
    let body = match items {
        Some(items) => format!(r#"{{"world":"{world}","updatedAt":{MADE},"nextAt":{NEXT},"items":{{{items}}}}}"#),
        None => format!(r#"{{"world":"{world}","updatedAt":null,"nextAt":null,"items":{{}}}}"#),
    };
    read_market_answer(200, &body)
}

fn worker(items: Option<&str>) -> MarketAnswer {
    worker_in("windia", items)
}

/// A made-up item in the Worker's answer, by the game's item ID as a number: usually `usual`,
/// the middle of what it sold for in the last day.
fn priced(id: &str, usual: u64) -> String {
    format!(r#""{id}":{{"usual":{usual},"basis":"sold","window":"day","listings":30,"sales":12}}"#)
}

/// The ask the card made at the tick after its press, answered with `answer`.
fn answer_the_ask(minerva: &mut Minerva, at_ms: u64, answer: MarketAnswer) -> PanelState {
    let asks = minerva.tick(at_ms).market_asks.clone();
    assert_eq!(asks.len(), 1, "{asks:?}");
    minerva.on_market_answer(asks[0].id, answer).clone()
}

fn rows(state: &PanelState) -> MarketRows {
    *card(state).expect("a card").market_rows.expect("Cozy Markets' row")
}

#[test]
fn a_cards_item_is_asked_of_the_site_and_its_going_rate_shown() {
    let mut minerva = started();
    press_over(&mut minerva, "Bronze Ore", 1_000);
    assert_eq!(rows(minerva.panel_state()).going_rate, SourceRow::Loading, "until the site answers");

    let asks = minerva.tick(1_100).market_asks.clone();
    assert_eq!(asks.iter().map(MarketAsk::path).collect::<Vec<_>>(), ["api/prices?world=windia&ids=4010000"]);
    let state = minerva.on_market_answer(asks[0].id, worker(Some(&priced("4010000", 120)))).clone();

    let going_rate = GoingRate { mesos: 120, basis: Basis::Sold, window: Window::Day, listings: 30, sales: 12 };
    assert_eq!(
        rows(&state),
        MarketRows { going_rate: SourceRow::GoingRate { going_rate, as_of_unix_ms: MADE }, any_roll: false, world: World::Windia }
    );
    assert!(state.market_asks.is_empty());
    assert_eq!(market(&state), not_set(&["Your price"]), "the player's lines below");
}

#[test]
fn the_row_says_when_cozy_markets_has_no_going_rate_for_the_item() {
    let mut minerva = started();
    // Too few listings and sales lately: not in the file.
    press_over(&mut minerva, "Bronze Ore", 1_000);
    let state = answer_the_ask(&mut minerva, 1_100, worker(Some("")));
    assert_eq!(rows(&state).going_rate, SourceRow::NoPrice);

    // Equipment: of every copy, whatever its stats.
    press_over(&mut minerva, "Blue Moon", 2_000);
    let state = answer_the_ask(&mut minerva, 2_100, worker(Some("")));
    assert_eq!(rows(&state), MarketRows { going_rate: SourceRow::NoPrice, any_roll: true, world: World::Windia });

    // The site has never pulled a file (it has no key).
    press_over(&mut minerva, "Red Potion", 3_000);
    let state = answer_the_ask(&mut minerva, 3_100, worker(None));
    assert_eq!(rows(&state).going_rate, SourceRow::NotAvailable);
}

#[test]
fn with_the_site_unreachable_the_row_says_so_and_it_is_asked_again_a_minute_on() {
    let mut minerva = started();
    press_over(&mut minerva, "Bronze Ore", 1_000);

    let state = answer_the_ask(&mut minerva, 1_100, MarketAnswer::Failed { why: "the site couldn't be reached".into() });
    assert_eq!(rows(&state).going_rate, SourceRow::NotAvailable);
    assert!(minerva.tick(30_000).market_asks.is_empty(), "not again within a minute");

    let state = answer_the_ask(&mut minerva, 61_200, worker(Some(&priced("4010000", 95))));
    assert!(matches!(rows(&state).going_rate, SourceRow::GoingRate { going_rate: GoingRate { mesos: 95, .. }, .. }));
}

#[test]
fn an_items_going_rate_is_asked_again_only_once_cozy_markets_next_file_is_due() {
    let mut minerva = started_at(FakeSource::osms_offline().with_items(shop()), SAVED_AT);
    press_over(&mut minerva, "Bronze Ore", 1_000);
    answer_the_ask(&mut minerva, 1_100, worker(Some(&priced("4010000", 95))));

    // Hours on, but the next file isn't due yet.
    minerva.on_wall_clock(NEXT - 60_000);
    press_over(&mut minerva, "Bronze Ore", 3 * 60 * 60_000);
    assert!(minerva.tick(3 * 60 * 60_000 + 100).market_asks.is_empty(), "held");

    // Due, and the Worker will have pulled it: 10 minutes after.
    minerva.on_wall_clock(NEXT + 10 * 60_000);
    let state = minerva.tick(3 * 60 * 60_000 + 200).clone();
    assert_eq!(state.market_asks.len(), 1, "asked again");
    assert!(matches!(rows(&state).going_rate, SourceRow::GoingRate { .. }), "what is held shows meanwhile");

    // The file was late: the Worker still has the one before. Not asked again for 5 minutes.
    let ask = state.market_asks[0].id;
    minerva.on_market_answer(ask, worker(Some(&priced("4010000", 95))));
    assert!(minerva.tick(3 * 60 * 60_000 + 4 * 60_000).market_asks.is_empty(), "not again within 5 minutes");
    let ask = minerva.tick(3 * 60 * 60_000 + 6 * 60_000).market_asks.clone();
    assert_eq!(ask.len(), 1);

    // An hour late (Cozy Markets stalled): asked again only hourly.
    minerva.on_market_answer(ask[0].id, worker(Some(&priced("4010000", 95))));
    minerva.on_wall_clock(NEXT + 61 * 60_000);
    assert!(minerva.tick(3 * 60 * 60_000 + 30 * 60_000).market_asks.is_empty(), "not within the hour");
    assert_eq!(minerva.tick(3 * 60 * 60_000 + 67 * 60_000).market_asks.len(), 1);
}

#[test]
fn the_world_picked_in_settings_is_asked_for_and_what_is_held_from_another_goes() {
    let mut minerva = started();
    assert_eq!(minerva.settings().market_world, World::Windia, "Windia unless the player picks another");
    press_over(&mut minerva, "Bronze Ore", 1_000);
    answer_the_ask(&mut minerva, 1_100, worker(Some(&priced("4010000", 95))));

    let state = minerva.act(Action::SetMarketWorld { world: World::Zenith }).clone();
    assert_eq!(state.deal_finder.market_world, World::Zenith);
    assert_eq!(rows(&state).going_rate, SourceRow::Loading, "Windia's gone at once");
    assert_eq!(minerva.settings().market_world, World::Zenith, "saved with the settings");
    let asks = minerva.tick(2_000).market_asks.clone();
    assert_eq!(asks.iter().map(MarketAsk::path).collect::<Vec<_>>(), ["api/prices?world=zenith&ids=4010000"]);
    assert_eq!(rows(minerva.panel_state()).going_rate, SourceRow::Loading, "Windia's no more");

    let state = minerva.on_market_answer(asks[0].id, worker_in("zenith", Some(&priced("4010000", 150)))).clone();
    assert!(matches!(rows(&state).going_rate, SourceRow::GoingRate { going_rate: GoingRate { mesos: 150, .. }, .. }));
    assert_eq!(rows(&state).world, World::Zenith);
}

#[test]
fn turned_off_nothing_is_asked_and_the_card_shows_none_of_it() {
    let mut minerva = started();
    press_over(&mut minerva, "Bronze Ore", 1_000);
    let asks = minerva.tick(1_100).market_asks.clone();

    let state = minerva.act(Action::SetMarketPrices { on: false }).clone();
    assert_eq!(card(&state).expect("a card").market_rows, None);
    assert!(state.market_asks.is_empty(), "the ask under way dropped");
    let state = minerva.on_market_answer(asks[0].id, worker(Some(""))).clone();
    assert_eq!(card(&state).expect("a card").market_rows, None);
    assert!(minerva.tick(120_000).market_asks.is_empty());
    assert!(!minerva.settings().market_prices, "saved with the settings");

    minerva.act(Action::SetMarketPrices { on: true });
    assert_eq!(minerva.tick(120_100).market_asks.len(), 1, "asked once on again");
}
