use std::env;
use std::net::SocketAddr;

use mtg_engine::game::card::{set_write_shape, WriteShape, STORE_CARDS_BY_NAME_ENV_VAR};
use mtg_server_sdk::server::extension::OperationExtensionExt;
use mtg_server_sdk::server::plugin::HttpPlugins;
use mtg_server_sdk::server::AddExtensionLayer;
use mtg_server_sdk::{MtgService, MtgServiceConfig};
use tower::make::Shared;
use tower::Layer;
use tracing::{info, warn};

use crate::body_limit::{BodyLimitLayer, BODY_READ_TIMEOUT, MAX_REQUEST_BODY_BYTES};
use crate::bot::{BotDrivers, BotOpponent, BOT_POLICY_PATH_ENV_VAR, POLICY_LOADER};
use crate::game_seed::{GameSeed, GAME_SEED_ENV_VAR};
use crate::store::GameStore;
use crate::telemetry::TelemetryLayer;

// The mtg-admin binary compiles this module. The server compiles it only to
// run its tests.
#[cfg(test)]
mod admin;
mod body_limit;
mod bot;
mod conversions;
mod db;
mod game_seed;
mod handler_helpers;
mod handlers;
mod player_tokens;
mod reconnect;
mod store;
mod telemetry;
#[cfg(test)]
mod tests_boros_game;
#[cfg(test)]
mod tests_ignored;

const LISTEN_PORT: u16 = 13734;

#[tokio::main]
async fn main() {
    let telemetry = telemetry::init();

    let game_seed = GameSeed::parse(env::var(GAME_SEED_ENV_VAR).ok().as_deref())
        .unwrap_or_else(|e| panic!("{GAME_SEED_ENV_VAR} must be an unsigned 64-bit integer: {e}"));
    if game_seed.is_pinned() {
        warn!("{GAME_SEED_ENV_VAR} is set, so every new game shuffles the same way");
    }

    let write_shape = WriteShape::parse(env::var(STORE_CARDS_BY_NAME_ENV_VAR).ok().as_deref())
        .unwrap_or_else(|e| panic!("{STORE_CARDS_BY_NAME_ENV_VAR}: {e}"));
    set_write_shape(write_shape);
    info!(?write_shape, "shape of the cards in a stored game");

    let db = reconnect::connect()
        .await
        .expect("failed to connect to database");
    let store = GameStore::new(db)
        .await
        .expect("failed to initialize game store");
    store.migrate_card_lookup().await;

    let bot_opponent = BotOpponent::configured(
        env::var(BOT_POLICY_PATH_ENV_VAR).ok().as_deref(),
        POLICY_LOADER,
    );
    if let Some(why) = bot_opponent.unavailable() {
        warn!(reason = why.reason(), "no bot opponent is offered");
    }
    let bots = BotDrivers::new(bot_opponent, game_seed);

    let config = MtgServiceConfig::builder()
        .layer(AddExtensionLayer::new(store))
        .layer(AddExtensionLayer::new(game_seed))
        .layer(AddExtensionLayer::new(bots))
        .http_plugin(HttpPlugins::new().insert_operation_extension())
        .build();

    let app = MtgService::builder(config)
        .ping(handlers::ping)
        .create_game(handlers::create_game)
        .join_game(handlers::join_game)
        .leave_game(handlers::leave_game)
        .list_games(handlers::list_games)
        .set_ready(handlers::set_ready)
        .get_bot_opponent(handlers::get_bot_opponent)
        .get_card_image(handlers::get_card_image)
        .get_card(handlers::get_card)
        .list_implemented_cards(handlers::list_implemented_cards)
        .get_game_state(handlers::get_game_state)
        .submit_action(handlers::submit_action)
        .get_legal_actions(handlers::get_legal_actions)
        .get_match(handlers::get_match)
        .submit_match_deck(handlers::submit_match_deck)
        .choose_play_or_draw(handlers::choose_play_or_draw)
        .concede_match(handlers::concede_match)
        .offer_rematch(handlers::offer_rematch)
        .build()
        .expect("failed to build MtgService");

    let addr = SocketAddr::from(([0, 0, 0, 0], LISTEN_PORT));
    info!(%addr, "starting server");

    let app = BodyLimitLayer::new(MAX_REQUEST_BODY_BYTES, BODY_READ_TIMEOUT).layer(app);
    let app = TelemetryLayer::new(telemetry.clone()).layer(app);
    tokio::spawn(telemetry.report_active_games());
    let server = hyper::Server::bind(&addr).serve(Shared::new(app));

    if let Err(err) = server.await {
        tracing::error!(%err, "server error");
    }
}
