//! The launcher: one window that sets Good Boy up, runs the bot inside this same program and is its dashboard.
//! There is no web server and no browser tab. The screens (launcher/ui) ask for things by name and this file
//! passes each request to the desk (gb-host), which holds all the rules and is tested without a window.
//!
//! The bot token and client secret only ever travel one way: from the screen to the operating system's
//! credential store. No command here hands one back.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use gb_host::{Bots, Desk};
use serde_json::Value;
use std::sync::Arc;
use tauri::{Manager, State};

/// Every bot the app runs; each command works on the one the app is showing.
type Held<'a> = State<'a, Arc<Bots>>;

#[tauri::command]
fn update_status(bots: Held) -> Value {
    // updates are for the whole program, so they belong to the first bot whichever one is showing
    let desk = bots.first();
    desk.update_status()
}
#[tauri::command]
async fn update_check(bots: Held<'_>) -> Result<Value, String> {
    let desk = bots.first();
    desk.update_check().await
}
/// Downloads and checks the update beside this version, then closes the program so the new version opens.
#[tauri::command]
async fn update_install(app: tauri::AppHandle, bots: Held<'_>) -> Result<Value, String> {
    let desk = bots.first();
    let out = desk.update_install().await?;
    app.exit(out["exit"].as_i64().unwrap_or(0) as i32);
    Ok(out)
}
/// Goes back to the version before this one (Updates page), then closes the program so it opens.
#[tauri::command]
async fn update_roll_back(app: tauri::AppHandle, bots: Held<'_>) -> Result<Value, String> {
    let desk = bots.first();
    let out = desk.update_roll_back("the owner went back").await?;
    app.exit(out["exit"].as_i64().unwrap_or(0) as i32);
    Ok(out)
}
/// An automatic roll back the owner hasn't been told about yet (shown once).
#[tauri::command]
fn update_notice() -> Value {
    gb_host::update::get().rollback_notice().unwrap_or(Value::Null)
}
#[tauri::command]
fn overview(bots: Held) -> Value {
    let desk = bots.current();
    desk.overview()
}
#[tauri::command]
fn licence_set(bots: Held, key: String) -> Result<Value, String> {
    let desk = bots.current();
    desk.licence_set(&key)
}
#[tauri::command]
async fn licence_refresh(bots: Held<'_>) -> Result<Value, String> {
    let desk = bots.current();
    // a list or website that cannot be reached is not an error worth showing: the saved key keeps working
    let _ = desk.licence_refresh().await;
    Ok(desk.licence_view())
}
#[tauri::command]
fn prefs_set(bots: Held, patch: Value) -> Result<Value, String> {
    // installing updates by themselves is the whole program's choice (the first bot's), whichever bot is showing
    if let Some(on) = patch.get("auto_update").cloned() {
        let first = bots.first();
        if first.bot_id != bots.current().bot_id {
            first.prefs_set(&serde_json::json!({ "auto_update": on }))?;
        }
    }
    let desk = bots.current();
    let out = desk.prefs_set(&patch).map(|p| serde_json::to_value(p).unwrap_or_default())?;
    // choices about the web app take effect at once
    if patch.as_object().is_some_and(|o| o.keys().any(|k| k.starts_with("web_"))) {
        desk.web_apply();
    }
    // the hub learns the dashboard's link when the bot starts, so a new link needs a quick restart
    if desk.runner.is_running()
        && patch.as_object().is_some_and(|o| ["web_on", "web_link", "web_address"].iter().any(|k| o.contains_key(*k)))
    {
        let d = desk.clone();
        tauri::async_runtime::spawn(async move {
            let _ = d.restart().await;
        });
    }
    Ok(out)
}
#[tauri::command]
async fn setup_data(bots: Held<'_>, copy: bool) -> Result<Value, String> {
    let desk = bots.current();
    let desk = desk.clone();
    // copying a large Good Boy 3 database takes a moment, so it is kept off the window's own thread
    tauri::async_runtime::spawn_blocking(move || desk.setup_data(copy)).await.map_err(|e| e.to_string())?
}
#[tauri::command]
fn health(bots: Held) -> Value {
    let desk = bots.current();
    desk.health()
}
#[tauri::command]
fn v3_folder_set(bots: Held, path: String) -> Result<Value, String> {
    let desk = bots.current();
    desk.v3_folder_set(&path)
}
#[tauri::command]
fn v3_status(bots: Held) -> Value {
    let desk = bots.current();
    desk.v3_status()
}
#[tauri::command]
async fn v3_recopy(bots: Held<'_>) -> Result<Value, String> {
    let desk = bots.current();
    let desk = desk.clone();
    tauri::async_runtime::spawn_blocking(move || desk.v3_recopy()).await.map_err(|e| e.to_string())?
}
#[tauri::command]
async fn v3_check(bots: Held<'_>) -> Result<Value, String> {
    let desk = bots.current();
    let desk = desk.clone();
    tauri::async_runtime::spawn_blocking(move || desk.v3_check()).await.map_err(|e| e.to_string())?
}
#[tauri::command]
async fn token_test(bots: Held<'_>, token: Option<String>) -> Result<Value, String> {
    let desk = bots.current();
    desk.token_test(token).await
}
#[tauri::command]
async fn token_save(bots: Held<'_>, token: String) -> Result<Value, String> {
    let desk = bots.current();
    desk.token_save(&token).await
}
#[tauri::command]
async fn helpers_list(bots: Held<'_>) -> Result<Value, String> {
    let desk = bots.current();
    desk.helpers_list().await
}
#[tauri::command]
async fn helper_add(bots: Held<'_>, token: String) -> Result<Value, String> {
    let desk = bots.current();
    desk.helper_add(&token).await
}
#[tauri::command]
async fn helper_remove(bots: Held<'_>, slot: usize) -> Result<(), String> {
    let desk = bots.current();
    desk.helper_remove(slot).await
}
#[tauri::command]
async fn token_forget(bots: Held<'_>) -> Result<(), String> {
    let desk = bots.current();
    desk.token_forget().await
}
#[tauri::command]
async fn secret_save(bots: Held<'_>, secret: String) -> Result<(), String> {
    let desk = bots.current();
    desk.secret_save(&secret).await
}
#[tauri::command]
async fn signin_check(bots: Held<'_>) -> Result<Value, String> {
    let desk = bots.current();
    Ok(desk.signin_check().await)
}
#[tauri::command]
fn secret_forget(bots: Held) -> Result<(), String> {
    let desk = bots.current();
    desk.secret_forget()
}
#[tauri::command]
async fn bot_start(bots: Held<'_>) -> Result<(), String> {
    let desk = bots.current();
    desk.start()
}
#[tauri::command]
async fn bot_stop(bots: Held<'_>) -> Result<(), String> {
    let desk = bots.current();
    desk.stop().await;
    Ok(())
}
#[tauri::command]
async fn bot_restart(bots: Held<'_>) -> Result<(), String> {
    let desk = bots.current();
    desk.restart().await
}
#[tauri::command]
fn servers(bots: Held) -> Result<Value, String> {
    let desk = bots.current();
    desk.servers()
}
#[tauri::command]
fn module_set(bots: Held, guild: String, module: String, on: bool) -> Result<(), String> {
    let desk = bots.current();
    desk.module_set(&guild, &module, on)
}
#[tauri::command]
fn settings(bots: Held, guild: String, module: String) -> Result<Value, String> {
    let desk = bots.current();
    desk.settings(&guild, &module)
}
#[tauri::command]
fn off_channels_set(bots: Held, guild: String, module: String, channels: Vec<String>) -> Result<Vec<String>, String> {
    let desk = bots.current();
    desk.off_channels_set(&guild, &module, &channels)
}
#[tauri::command]
fn commands_view(bots: Held) -> Result<Value, String> {
    let desk = bots.current();
    desk.commands_view()
}
#[tauri::command]
fn custom_commands(bots: Held, guild: String) -> Result<Value, String> {
    let desk = bots.current();
    desk.custom_commands(&guild)
}
#[tauri::command]
fn members_list(
    bots: Held,
    guild: String,
    q: Option<String>,
    rank: Option<String>,
    cursor: Option<i64>,
) -> Result<Value, String> {
    let desk = bots.current();
    desk.members_list(
        &guild,
        q.as_deref().unwrap_or(""),
        rank.as_deref().unwrap_or("all"),
        cursor.unwrap_or(0).max(0) as usize,
        None,
    )
}
#[tauri::command]
fn member_nick(bots: Held, guild: String, user: String, nick: Option<String>) -> Result<Value, String> {
    bots.current().member_change(&guild, None, "nick", &user, nick.as_deref().unwrap_or(""), "", false, 0, 0)
}
#[tauri::command]
fn member_role(bots: Held, guild: String, user: String, role: String, add: bool) -> Result<Value, String> {
    bots.current().member_change(&guild, None, "role", &user, "", &role, add, 0, 0)
}
#[tauri::command]
fn member_timeout(
    bots: Held,
    guild: String,
    user: String,
    minutes: i64,
    reason: Option<String>,
) -> Result<Value, String> {
    bots.current().member_change(&guild, None, "timeout", &user, reason.as_deref().unwrap_or(""), "", false, minutes, 0)
}
#[tauri::command]
fn member_kick(bots: Held, guild: String, user: String, reason: Option<String>) -> Result<Value, String> {
    bots.current().member_change(&guild, None, "kick", &user, reason.as_deref().unwrap_or(""), "", false, 0, 0)
}
#[tauri::command(rename_all = "snake_case")]
fn member_ban(
    bots: Held,
    guild: String,
    user: String,
    reason: Option<String>,
    delete_days: Option<i64>,
) -> Result<Value, String> {
    bots.current().member_change(
        &guild,
        None,
        "ban",
        &user,
        reason.as_deref().unwrap_or(""),
        "",
        false,
        0,
        delete_days.unwrap_or(0),
    )
}
#[tauri::command]
fn directory(bots: Held, guild: String) -> Result<Value, String> {
    let desk = bots.current();
    desk.directory_view(&guild)
}
#[tauri::command]
fn command_run(
    bots: Held,
    guild: String,
    name: String,
    sub: Option<String>,
    values: std::collections::BTreeMap<String, String>,
) -> Result<Value, String> {
    let desk = bots.current();
    desk.command_run(&guild, &name, sub.as_deref(), &values)
}
#[tauri::command]
fn images_view(bots: Held, guild: String) -> Result<Value, String> {
    let desk = bots.current();
    desk.images_view(&guild)
}
#[tauri::command]
async fn greeting_preview(bots: Held<'_>, guild: String, kind: String, tried: Value) -> Result<Value, String> {
    let desk = bots.current();
    // drawing a picture takes a moment, so it is kept off the window's own thread
    let desk = desk.clone();
    tauri::async_runtime::spawn_blocking(move || desk.greeting_preview(&guild, &kind, &tried))
        .await
        .map_err(|e| e.to_string())?
}
#[tauri::command]
fn setup_view(bots: Held, guild: String) -> Result<Value, String> {
    let desk = bots.current();
    desk.setup_view(&guild)
}
#[tauri::command]
fn setup_run(bots: Held, guild: String, step: String, what: Option<String>) -> Result<(), String> {
    let desk = bots.current();
    desk.setup_run(&guild, &step, &what.unwrap_or_default())
}
#[tauri::command]
fn eclipse_view(bots: Held, guild: String) -> Result<Value, String> {
    let desk = bots.current();
    desk.eclipse_view(&guild)
}
#[tauri::command]
fn commands_guide(bots: Held) -> Value {
    let desk = bots.current();
    desk.commands_guide()
}
#[tauri::command]
async fn gallery_view(bots: Held<'_>, guild: String) -> Result<Value, String> {
    let desk = bots.current();
    // small previews are drawn the first time, so it is kept off the window's own thread
    let desk = desk.clone();
    tauri::async_runtime::spawn_blocking(move || desk.gallery_view(&guild)).await.map_err(|e| e.to_string())?
}
#[tauri::command]
fn gallery_add(bots: Held, guild: String, name: String, data: String) -> Result<String, String> {
    let desk = bots.current();
    desk.gallery_add(&guild, &name, &data)
}
#[tauri::command]
fn gallery_rename(bots: Held, guild: String, id: String, name: String) -> Result<(), String> {
    let desk = bots.current();
    desk.gallery_rename(&guild, &id, &name)
}
#[tauri::command]
fn gallery_remove(bots: Held, guild: String, id: String) -> Result<(), String> {
    let desk = bots.current();
    desk.gallery_remove(&guild, &id)
}
#[tauri::command]
fn gallery_use(bots: Held, guild: String, id: String, slot: String) -> Result<(), String> {
    let desk = bots.current();
    desk.gallery_use(&guild, &id, &slot)
}
#[tauri::command]
fn gallery_stop(bots: Held, guild: String, slot: String) -> Result<(), String> {
    let desk = bots.current();
    desk.gallery_stop(&guild, &slot)
}
#[tauri::command]
fn greeting_image_set(bots: Held, guild: String, kind: String, name: String, data: String) -> Result<(), String> {
    let desk = bots.current();
    desk.greeting_image_set(&guild, &kind, &name, &data)
}
#[tauri::command]
fn greeting_image_clear(bots: Held, guild: String, kind: String) -> Result<(), String> {
    let desk = bots.current();
    desk.greeting_image_clear(&guild, &kind)
}
#[tauri::command]
fn critters_view(bots: Held, guild: String) -> Result<Value, String> {
    let desk = bots.current();
    desk.critters_view(&guild)
}
#[tauri::command]
#[allow(clippy::too_many_arguments)]
fn critter_save(
    bots: Held,
    guild: String,
    editing: Option<String>,
    name: String,
    element: String,
    rarity: String,
    hp: i64,
    atk: i64,
    def: i64,
    spd: i64,
    picture: Option<String>,
    link: Option<String>,
    file_name: Option<String>,
    data: Option<String>,
) -> Result<String, String> {
    let desk = bots.current();
    desk.critter_save(
        &guild,
        editing.as_deref(),
        &name,
        &element,
        &rarity,
        [hp, atk, def, spd],
        picture.as_deref().unwrap_or("keep"),
        link.as_deref().unwrap_or(""),
        file_name.as_deref().unwrap_or(""),
        data.as_deref().unwrap_or(""),
    )
}
#[tauri::command]
fn critter_remove(bots: Held, guild: String, id: String) -> Result<String, String> {
    let desk = bots.current();
    desk.critter_remove(&guild, &id)
}
#[tauri::command]
fn setting_set(bots: Held, guild: String, module: String, key: String, value: Value) -> Result<Value, String> {
    let desk = bots.current();
    desk.setting_set(&guild, &module, &key, &value)
}
#[tauri::command]
fn dashboard(bots: Held, guild: String) -> Result<Value, String> {
    let desk = bots.current();
    desk.dashboard(&guild)
}
#[tauri::command]
fn cases(bots: Held, guild: String, limit: Option<usize>) -> Result<Value, String> {
    let desk = bots.current();
    desk.cases(&guild, limit.unwrap_or(50))
}
#[tauri::command]
fn tickets(bots: Held, guild: String, limit: Option<usize>, find: Option<String>) -> Result<Value, String> {
    let desk = bots.current();
    desk.tickets_find(&guild, limit.unwrap_or(100), find.as_deref())
}
#[tauri::command]
async fn music_api(
    bots: Held<'_>,
    guild: String,
    kind: String,
    name: String,
    args: Option<Value>,
) -> Result<Value, String> {
    let desk = bots.current();
    let desk = desk.clone();
    desk.music_api(&guild, &kind, &name, &args.unwrap_or(Value::Null), None).await
}
#[tauri::command]
fn inactive_scan(bots: Held, guild: String, days: Option<i64>) -> Result<(), String> {
    let desk = bots.current();
    desk.inactive_scan(&guild, days)
}
#[tauri::command]
fn inactive_view(bots: Held, guild: String) -> Result<Value, String> {
    let desk = bots.current();
    desk.inactive_view(&guild)
}
#[tauri::command]
fn inactive_kick(bots: Held, guild: String, ids: Vec<String>, days: Option<i64>) -> Result<usize, String> {
    let desk = bots.current();
    desk.inactive_kick(&guild, ids, days)
}
#[tauri::command]
fn inactive_keep(bots: Held, guild: String, user: String, keep: bool) -> Result<(), String> {
    let desk = bots.current();
    desk.inactive_keep(&guild, &user, keep)
}
#[tauri::command]
fn economy(bots: Held, guild: String) -> Result<Value, String> {
    let desk = bots.current();
    desk.economy(&guild)
}
#[tauri::command]
fn treasury_add(bots: Held, guild: String, amount: i64, note: Option<String>) -> Result<i64, String> {
    let desk = bots.current();
    desk.treasury_add(&guild, amount, &note.unwrap_or_default())
}
#[tauri::command]
fn treasury_give(bots: Held, guild: String, user: String, amount: i64, reason: String) -> Result<i64, String> {
    let desk = bots.current();
    desk.treasury_give(&guild, &user, amount, &reason)
}
#[tauri::command]
fn members_lookup(bots: Held, guild: String, ids: Vec<String>) -> Result<Value, String> {
    let desk = bots.current();
    desk.members_lookup(&guild, ids)
}
#[tauri::command]
fn members_search(all: Held, guild: String, q: Option<String>, bots: Option<bool>) -> Result<Value, String> {
    let desk = all.current();
    desk.members_search(&guild, q.as_deref().unwrap_or(""), bots.unwrap_or(false))
}
#[tauri::command]
fn leavers(bots: Held, guild: String, days: Option<i64>, q: Option<String>) -> Result<Value, String> {
    let desk = bots.current();
    desk.leavers(&guild, days.unwrap_or(60), q.as_deref().unwrap_or(""))
}
#[tauri::command]
fn leaver_forget(bots: Held, guild: String, user: String) -> Result<usize, String> {
    let desk = bots.current();
    desk.leaver_forget(&guild, &user)
}
#[tauri::command]
fn ticket_action(bots: Held, guild: String, number: i64, what: String, text: Option<String>) -> Result<String, String> {
    let desk = bots.current();
    desk.ticket_action(&guild, number, &what, text.as_deref().unwrap_or(""), None)
}
#[tauri::command]
async fn tts_sample(
    bots: Held<'_>,
    guild: String,
    voice: Option<String>,
    sample: Option<String>,
) -> Result<Value, String> {
    let desk = bots.current();
    desk.tts_sample(&guild, voice, sample).await
}
#[tauri::command]
async fn brand_status(bots: Held<'_>) -> Result<Value, String> {
    let desk = bots.current();
    desk.brand_status().await
}
#[tauri::command]
async fn brand_keep(bots: Held<'_>, force: Option<bool>, newest: Option<bool>) -> Result<Value, String> {
    let desk = bots.current();
    if newest == Some(true) {
        return desk.brand_newest().await;
    }
    desk.brand_keep(force.unwrap_or(false)).await
}
#[tauri::command]
async fn brand_custom(
    bots: Held<'_>,
    name: Option<String>,
    description: Option<String>,
    image: Option<String>,
    banner: Option<String>,
) -> Result<(), String> {
    let desk = bots.current();
    desk.brand_custom(name, description, image, banner).await
}
#[tauri::command]
fn whatsnew(bots: Held) -> Value {
    let desk = bots.current();
    desk.whatsnew()
}
#[tauri::command]
fn announce_restart(bots: Held, minutes: Option<u64>) -> Result<usize, String> {
    let desk = bots.current();
    desk.announce_restart(minutes.unwrap_or(5))
}
#[tauri::command]
fn ticket_transcript(bots: Held, guild: String, number: i64, html: Option<bool>) -> Result<Value, String> {
    let desk = bots.current();
    desk.ticket_transcript(&guild, number, html.unwrap_or(true))
}
#[tauri::command]
fn ticket_view(bots: Held, guild: String, number: i64) -> Result<Value, String> {
    let desk = bots.current();
    desk.ticket_view(&guild, number)
}
#[tauri::command]
fn pulse(bots: Held, guild: String) -> Result<Value, String> {
    let desk = bots.current();
    desk.pulse(&guild)
}
#[tauri::command]
fn panel(bots: Held, guild: String, panel: String) -> Result<Value, String> {
    let desk = bots.current();
    desk.panel(&guild, &panel)
}
#[tauri::command]
fn panel_action(bots: Held, guild: String, panel: String, row: String, action: String) -> Result<(), String> {
    let desk = bots.current();
    desk.panel_action(&guild, &panel, &row, &action)
}
#[tauri::command]
fn permissions(bots: Held, guild: String) -> Result<Value, String> {
    let desk = bots.current();
    desk.permissions(&guild)
}
#[tauri::command]
fn permission_set(bots: Held, guild: String, key: String, roles: Vec<String>) -> Result<(), String> {
    let desk = bots.current();
    desk.permission_set(&guild, &key, &roles)
}
#[tauri::command]
fn automations(bots: Held, guild: String) -> Result<Value, String> {
    bots.current().automations(&guild)
}
#[tauri::command]
fn automation_save(bots: Held, guild: String, id: Option<i64>, module: Value) -> Result<Value, String> {
    bots.current().automation_save(&guild, id, &module)
}
#[tauri::command]
fn automation_delete(bots: Held, guild: String, id: i64) -> Result<(), String> {
    bots.current().automation_delete(&guild, id)
}
#[tauri::command]
fn automation_on(bots: Held, guild: String, id: i64, on: bool) -> Result<(), String> {
    bots.current().automation_on(&guild, id, on)
}
#[tauri::command]
fn feeds(bots: Held, guild: String) -> Result<Value, String> {
    bots.current().feeds(&guild)
}
#[tauri::command]
fn feed_change(
    bots: Held,
    guild: String,
    id: i64,
    channel: Option<String>,
    template: Option<String>,
    paused: Option<bool>,
) -> Result<Value, String> {
    bots.current().feed_change(&guild, id, channel.as_deref(), template.as_deref(), paused)
}
#[tauri::command]
fn feed_remove(bots: Held, guild: String, id: i64) -> Result<(), String> {
    bots.current().feed_remove(&guild, id)
}
#[tauri::command]
fn feed_test(bots: Held, guild: String, id: i64) -> Result<Value, String> {
    bots.current().feed_test(&guild, id)
}
#[tauri::command]
fn setup_lists(bots: Held, guild: String) -> Result<Value, String> {
    bots.current().setup_lists(&guild)
}
#[tauri::command]
fn setup_list_change(bots: Held, guild: String, change: Value) -> Result<Value, String> {
    bots.current().setup_list_change(&guild, &change)
}
#[tauri::command]
fn role_menus(bots: Held, guild: String) -> Result<Value, String> {
    let desk = bots.current();
    desk.role_menus(&guild)
}
#[tauri::command]
fn role_menu_save(bots: Held, guild: String, message: Option<String>, menu: Value) -> Result<Value, String> {
    let desk = bots.current();
    desk.role_menu_save(&guild, message.as_deref().filter(|m| !m.is_empty()), &menu)
}
#[tauri::command]
fn role_menu_preview(bots: Held, guild: String, menu: Value) -> Result<Value, String> {
    let desk = bots.current();
    desk.role_menu_preview(&guild, &menu)
}
#[tauri::command]
fn role_menu_delete(bots: Held, guild: String, message: String) -> Result<(), String> {
    let desk = bots.current();
    desk.role_menu_delete(&guild, &message)
}
#[tauri::command]
fn shop(bots: Held, guild: String) -> Result<Value, String> {
    let desk = bots.current();
    desk.shop(&guild)
}
#[tauri::command]
#[allow(clippy::too_many_arguments)]
fn shop_save(
    bots: Held,
    guild: String,
    name: String,
    price: i64,
    emoji: Option<String>,
    role: Option<String>,
    hours: Option<i64>,
    stock: Option<i64>,
    text: Option<String>,
    consumable: Option<bool>,
) -> Result<String, String> {
    let desk = bots.current();
    desk.shop_save(
        &guild,
        &name,
        price,
        emoji.as_deref().unwrap_or(""),
        role.as_deref(),
        hours.unwrap_or(0),
        stock,
        text.as_deref().unwrap_or(""),
        consumable.unwrap_or(false),
    )
}
#[tauri::command]
fn shop_remove(bots: Held, guild: String, id: String) -> Result<(), String> {
    let desk = bots.current();
    desk.shop_remove(&guild, &id)
}
#[tauri::command]
fn boards(bots: Held, guild: String, limit: Option<usize>) -> Result<Value, String> {
    let desk = bots.current();
    desk.boards(&guild, limit.unwrap_or(10))
}
#[tauri::command]
fn staff_action(
    bots: Held,
    guild: String,
    kind: String,
    user: String,
    name: Option<String>,
    reason: String,
    duration: Option<String>,
) -> Result<String, String> {
    let desk = bots.current();
    desk.staff_action(&guild, &kind, &user, name.as_deref().unwrap_or(""), &reason, duration.as_deref())
}
#[tauri::command]
fn activity(bots: Held, guild: String, since_id: Option<u64>) -> Result<Value, String> {
    let desk = bots.current();
    desk.activity(&guild, since_id.unwrap_or(0))
}
#[tauri::command]
fn economy_reset(bots: Held, guild: String) -> Result<usize, String> {
    let desk = bots.current();
    desk.economy_reset(&guild)
}
#[tauri::command]
fn backup_now(bots: Held, stamp: String) -> Result<String, String> {
    let desk = bots.current();
    desk.backup_now(&stamp)
}

/// Hands an address or folder to the system to open. Only the places named here can be opened: the screen
/// chooses by name and never supplies an address of its own.
/// Opens a web link in the default browser, or a folder in the file manager.
fn open_with_system(target: &str) -> Result<(), String> {
    let web = target.starts_with("https://") || target.starts_with("http://");
    let mut cmd = if cfg!(windows) {
        if web {
            // File Explorer turns links with "&" or "=" in them (such as the invite link) into a folder window,
            // so web links go to Windows' own link handler, which passes the whole link to the default browser
            let mut c = std::process::Command::new("rundll32.exe");
            c.arg("url.dll,FileProtocolHandler").arg(target);
            c
        } else {
            let mut c = std::process::Command::new("explorer");
            c.arg(target);
            c
        }
    } else {
        let mut c = std::process::Command::new(if cfg!(target_os = "macos") { "open" } else { "xdg-open" });
        c.arg(target);
        c
    };
    cmd.spawn().map(|_| ()).map_err(|e| format!("That could not be opened: {e}"))
}
#[tauri::command]
fn post_panel(
    bots: Held<'_>,
    guild: String,
    module: String,
    channel: String,
    title: Option<String>,
    text: Option<String>,
    pin: Option<bool>,
) -> Result<(), String> {
    let desk = bots.current();
    desk.post_panel(
        &guild,
        &module,
        &channel,
        title.as_deref().filter(|t| !t.trim().is_empty()),
        text.as_deref().filter(|t| !t.trim().is_empty()),
        pin.unwrap_or(false),
    )
}
#[tauri::command]
fn ticket_kinds(bots: Held<'_>, guild: String) -> Result<serde_json::Value, String> {
    let desk = bots.current();
    desk.ticket_kinds(&guild)
}
#[tauri::command]
fn ticket_kinds_change(bots: Held<'_>, guild: String, change: serde_json::Value) -> Result<serde_json::Value, String> {
    let desk = bots.current();
    desk.ticket_kinds_change(&guild, &change)
}
#[tauri::command]
fn panel_preview(
    bots: Held<'_>,
    guild: String,
    module: String,
    title: Option<String>,
    text: Option<String>,
) -> Result<serde_json::Value, String> {
    let desk = bots.current();
    desk.panel_preview(
        &guild,
        &module,
        title.as_deref().filter(|t| !t.trim().is_empty()),
        text.as_deref().filter(|t| !t.trim().is_empty()),
    )
}
#[tauri::command]
async fn open(bots: Held<'_>, what: String) -> Result<(), String> {
    let desk = bots.current();
    match what.as_str() {
        "developers" => open_with_system("https://discord.com/developers/applications"),
        "supporter" => open_with_system("https://goodboyhub.pages.dev/pricing.html"),
        "data" => {
            std::fs::create_dir_all(&desk.folders.data).map_err(|e| e.to_string())?;
            open_with_system(&desk.folders.data.display().to_string())
        }
        "invite" => {
            // the bot's own id comes from Discord, so the invite is always for the bot whose token is saved
            let who = desk.token_test(None).await?;
            let id = who["id"]
                .as_str()
                .filter(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
                .ok_or("Discord did not say which bot this is.")?;
            open_with_system(&format!(
                "https://discord.com/oauth2/authorize?client_id={id}&scope=bot+applications.commands&permissions={}",
                gb_host::desk::INVITE_PERMISSIONS
            ))
        }
        _ => Err("That cannot be opened from here.".into()),
    }
}

// More than one bot
#[tauri::command]
fn bots_view(bots: Held) -> Value {
    bots.view()
}
#[tauri::command]
fn bot_switch(bots: Held, id: String) -> Result<Value, String> {
    bots.switch(&id)
}
/// Adds a new, empty bot and shows it; its own setup asks for its token.
#[tauri::command]
fn bot_add(bots: Held, label: Option<String>) -> Result<Value, String> {
    let desk = bots.add(label.as_deref().unwrap_or(""))?;
    keep_going(desk, false);
    Ok(bots.view())
}
#[tauri::command]
fn bot_rename(bots: Held, id: String, label: String) -> Result<Value, String> {
    bots.rename(&id, &label)
}
#[tauri::command]
async fn bot_remove(bots: Held<'_>, id: String) -> Result<Value, String> {
    bots.remove(&id).await
}
/// Where the server on screen could move to: the app's other bots (none when there is only one bot).
#[tauri::command]
fn move_targets(bots: Held, guild: String) -> Value {
    let from = bots.current().bot_id.clone();
    bots.move_targets(&from, &guild)
}
#[tauri::command]
fn move_server(bots: Held, guild: String, to: String) -> Result<Value, String> {
    let from = bots.current().bot_id.clone();
    bots.move_server(&from, &to, &guild)
}
/// Opens the link that adds another of the app's bots to this server.
#[tauri::command]
async fn move_invite(bots: Held<'_>, guild: String, to: String) -> Result<(), String> {
    open_with_system(&bots.invite(&to, &guild).await?)
}

/// What every bot does in the background while the app is open: its phone link, keeping the Good Boy look on an
/// unlicensed bot, its licence, and starting by itself when that is chosen.
fn keep_going(desk: Arc<Desk>, at_start: bool) {
    let for_web = desk.clone();
    tauri::async_runtime::spawn(async move {
        // the web app (for phones) starts with the program when it was switched on
        for_web.capture_runtime();
        for_web.web_apply();
    });
    // without a licence the bot keeps the Good Boy look: a part that is missing or was changed is put back, a
    // little after start and then every six hours (a licence means the look is the owner's, and nothing is touched)
    let for_look = desk.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_secs(45)).await;
        loop {
            if for_look.prefs().setup_done {
                let _ = for_look.brand_keep(false).await;
            }
            tokio::time::sleep(std::time::Duration::from_secs(6 * 3600)).await;
        }
    });
    // the cancel list and the bot's newest key (a renewal or upgrade paid for on the website), a little after
    // start and then every six hours; the Licence page shows what is saved
    let for_licence = desk.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_secs(30)).await;
        loop {
            let _ = for_licence.licence_refresh().await;
            tokio::time::sleep(std::time::Duration::from_secs(6 * 3600)).await;
        }
    });
    let prefs = desk.prefs();
    if at_start && prefs.setup_done && prefs.start_with_app {
        tauri::async_runtime::spawn(async move {
            let _ = desk.start(); // with no token saved this does nothing; Home says what is missing
        });
    }
}

fn main() {
    let folders = match gb_host::folders(&|k| std::env::var(k).ok(), std::env::consts::OS) {
        Ok(f) => f,
        Err(why) => {
            eprintln!("{why}");
            std::process::exit(1);
        }
    };
    // started by an update: wait for the program that started it to close, so the one-copy check does not turn this one away
    if let Some(pid) = std::env::args().skip_while(|a| a != "--updated").nth(1).and_then(|p| p.parse::<u32>().ok()) {
        gb_host::update::wait_for_exit(pid, 30);
    }
    // updates come through NeonConnect from here on; what the older updater left behind is removed
    gb_host::update::init(gb_host::update::Flavor::App);
    if let Ok(exe) = std::env::current_exe() {
        gb_host::update::clean_up(&exe);
    }
    gb_host::update::note_version(env!("CARGO_PKG_VERSION"));
    let bots = Arc::new(Bots::open(folders));
    // started by the last Good Boy 3 to take over from it: `--from-v3 <handover file>`
    let handoff = std::env::args().skip_while(|a| a != "--from-v3").nth(1);
    let at_start = bots.clone();
    let at_exit = bots.clone();
    let app = tauri::Builder::default()
        // a second copy would run the same bot twice, so opening Good Boy again just shows the window that is open
        .plugin(tauri_plugin_single_instance::init(|app, _args, _dir| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
        }))
        .manage(bots)
        .invoke_handler(tauri::generate_handler![
            bots_view,
            bot_switch,
            bot_add,
            bot_rename,
            bot_remove,
            move_targets,
            move_server,
            move_invite,
            overview,
            update_status,
            update_check,
            update_install,
            update_roll_back,
            update_notice,
            whatsnew,
            announce_restart,
            tts_sample,
            brand_status,
            brand_keep,
            brand_custom,
            prefs_set,
            licence_set,
            licence_refresh,
            setup_data,
            pulse,
            panel,
            panel_action,
            permissions,
            permission_set,
            automations,
            automation_save,
            automation_delete,
            automation_on,
            feeds,
            feed_change,
            feed_remove,
            feed_test,
            role_menus,
            role_menu_delete,
            role_menu_save,
            setup_lists,
            setup_list_change,
            role_menu_preview,
            health,
            v3_status,
            v3_folder_set,
            v3_recopy,
            v3_check,
            token_test,
            token_save,
            token_forget,
            helpers_list,
            helper_add,
            helper_remove,
            secret_save,
            secret_forget,
            signin_check,
            bot_start,
            bot_stop,
            bot_restart,
            servers,
            module_set,
            settings,
            setting_set,
            off_channels_set,
            ticket_view,
            ticket_transcript,
            commands_view,
            custom_commands,
            members_list,
            member_nick,
            member_role,
            member_timeout,
            member_kick,
            member_ban,
            directory,
            command_run,
            images_view,
            commands_guide,
            setup_view,
            setup_run,
            eclipse_view,
            gallery_view,
            gallery_add,
            gallery_rename,
            gallery_remove,
            gallery_use,
            gallery_stop,
            greeting_preview,
            greeting_image_set,
            greeting_image_clear,
            critters_view,
            critter_save,
            critter_remove,
            dashboard,
            cases,
            tickets,
            music_api,
            inactive_scan,
            inactive_view,
            inactive_kick,
            inactive_keep,
            economy,
            treasury_add,
            treasury_give,
            members_lookup,
            members_search,
            leavers,
            leaver_forget,
            ticket_action,
            shop,
            shop_save,
            shop_remove,
            boards,
            staff_action,
            activity,
            economy_reset,
            post_panel,
            panel_preview,
            ticket_kinds,
            ticket_kinds_change,
            backup_now,
            open
        ])
        .setup(move |app| {
            let first = at_start.first();
            for desk in at_start.all() {
                // the move from version 3 starts the first bot itself
                let taking_over = handoff.is_some() && desk.bot_id.is_empty();
                keep_going(desk, !taking_over);
            }
            // this version is on trial after an update until a bot gets past starting (or the window has run a minute
            // with none set to start); a version that crashes first is replaced by the last good one by itself
            let watched = at_start.clone();
            tauri::async_runtime::spawn(gb_host::update::confirm_when_working(move || {
                watched.all().iter().map(|d| d.runner.live().phase).collect()
            }));
            // look for a newer Good Boy a little after start, then every half hour, and install it straight away unless
            // the owner turned that off (then the Updates page and Home show it with an Update now button). It is
            // downloaded beside this version first, so the bots are only off for the few seconds the switch takes. An
            // update restarts the bots, so it waits (checking every five minutes) while music or text-to-speech is
            // playing, for six hours at most. A version the publisher pulled back is left the same way.
            let for_update = first.clone();
            let every = at_start.clone();
            let quit = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(std::time::Duration::from_secs(20)).await;
                let mut waited = 0u64;
                loop {
                    let status = for_update.update_check().await.ok();
                    let found = status.as_ref().is_some_and(|s| !s["available"].is_null());
                    let go_back = status.as_ref().is_some_and(|s| !s["go_back"].is_null());
                    let auto = for_update.prefs().auto_update;
                    if found && auto {
                        // fetch it now, while the bots keep running
                        if let Err(why) = gb_host::update::get().download().await {
                            eprintln!("The update could not be downloaded: {why}");
                        }
                    }
                    let busy = every.all().iter().any(|d| d.bot().is_ok_and(|b| b.busy_in_voice()));
                    if ((found && auto) || go_back) && busy && waited < 6 * 60 {
                        waited += 5;
                        tokio::time::sleep(std::time::Duration::from_secs(5 * 60)).await;
                        continue;
                    }
                    waited = 0;
                    let done = if go_back {
                        Some(for_update.update_roll_back("the publisher pulled this version back").await)
                    } else if found && auto {
                        Some(for_update.update_install().await)
                    } else {
                        None
                    };
                    match done {
                        Some(Ok(out)) => quit.exit(out["exit"].as_i64().unwrap_or(0) as i32),
                        Some(Err(why)) => eprintln!("The automatic update did not finish: {why}"),
                        None => {}
                    }
                    tokio::time::sleep(std::time::Duration::from_secs(30 * 60)).await;
                }
            });
            if let Some(file) = handoff {
                tauri::async_runtime::spawn(async move {
                    if let Err(why) = first.adopt_handoff(std::path::Path::new(&file)).await {
                        eprintln!("The move from version 3 did not finish: {why}");
                    }
                });
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("Good Boy could not open its window");
    app.run(move |_handle, event| {
        if let tauri::RunEvent::Exit = event {
            // let go of Discord cleanly so every bot shows as offline straight away
            tauri::async_runtime::block_on(async {
                for desk in at_exit.all() {
                    desk.stop().await;
                }
            });
        }
    });
}
