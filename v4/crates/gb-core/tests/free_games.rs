//! Free game alerts read GamerPower's list.

use gb_core::integrations::{free_games_items, free_games_url, resolve_local};
use serde_json::json;

#[test]
fn free_games_become_feed_items() {
    assert_eq!(resolve_local("freegames", "Epic").unwrap(), "epic");
    assert!(resolve_local("freegames", "xbox").is_err());
    assert!(free_games_url("epic").ends_with("giveaways?type=game&platform=epic-games-store"));
    assert!(free_games_url("all").contains("/filter?"));
    let list = json!([{ "id": 3001, "title": "Cool Game Giveaway", "worth": "$19.99", "end_date": "2026-12-24 23:59:00", "open_giveaway_url": "https://www.gamerpower.com/open/cool-game", "platforms": "PC, Epic Games Store" }]);
    let items = free_games_items(&list);
    assert_eq!(items[0].id, "fg-3001");
    assert_eq!(items[0].title, "🎁 Free: Cool Game, worth $19.99, ends 2026-12-24");
    assert!(items[0].author.ends_with("via GamerPower"));
    assert!(free_games_items(&json!({ "status": 0, "status_message": "No active giveaways" })).is_empty());
}
