//! IPC commands of the settings window (PROTOCOL.md 9): names and argument/result shapes mirror
//! `IpcCommands` in shared/src/ipc.ts. They are reachable only from the window, never over the network.

use aisana_core::model::{ActionsFile, ConfigFile, LayoutFile};
use aisana_core::proto::NotifyReq;
use aisana_core::agent::{AgentStatus, DeviceInfo, PairingInfo, TestActionResult};
use aisana_core::model::NotifLevel;
use aisana_core::{Agent, SaveResult};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

fn agent(app: &AppHandle) -> Result<Agent, String> {
    app.try_state::<Agent>().map(|s| s.inner().clone()).ok_or_else(|| "the Aisana agent did not start".to_string())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TokenResult {
    api_token: String,
}

/// The switch of the lyrics of the current song (DATA_MODEL.md 14).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricsStatus {
    enabled: bool,
    pc_overlay: &'static str,
}

fn lyrics_status(agent: &Agent) -> LyricsStatus {
    LyricsStatus { enabled: agent.lyrics_enabled(), pc_overlay: agent.lyrics_overlay_mode().as_str() }
}

/// `Lyrics` card: is the lookup on (off by default; on sends the artist, the title and the length of a song to lrclib.net)
/// and the mode of the window of the words on the PC.
#[tauri::command]
pub fn lyrics_get(app: AppHandle) -> Result<LyricsStatus, String> {
    Ok(lyrics_status(&agent(&app)?))
}

/// Switches the lyrics on or off; off clears them from the phones at once.
#[tauri::command]
pub fn lyrics_set(app: AppHandle, enabled: bool) -> Result<LyricsStatus, String> {
    let agent = agent(&app)?;
    agent.set_lyrics_enabled(enabled)?;
    Ok(lyrics_status(&agent))
}

/// The mode of the window of the words on the PC: `off`, `auto` or `always` (anything else is refused).
#[tauri::command]
pub fn lyrics_overlay_set(app: AppHandle, mode: String) -> Result<LyricsStatus, String> {
    let agent = set_lyrics_mode(&app, &mode)?;
    Ok(lyrics_status(&agent))
}

/// T35.8: the buttons "Text" and "pin" of the island: the same setting as in the settings window
/// (`media.lyrics.pcOverlay`), shown at once. A command of the window of the PC only; any other value is refused.
#[tauri::command]
pub fn island_lyrics_mode(app: AppHandle, mode: String) -> Result<(), String> {
    set_lyrics_mode(&app, &mode).map(|_| ())
}

fn set_lyrics_mode(app: &AppHandle, mode: &str) -> Result<Agent, String> {
    let parsed = aisana_core::lyrics_overlay::PcOverlay::named(mode).ok_or_else(|| "unknown mode".to_string())?;
    let agent = agent(app)?;
    agent.set_lyrics_overlay_mode(parsed)?;
    // T43.4: a button or the setting is the newer word: what voice did to the words is over.
    agent.set_lyrics_hold(aisana_core::island::Hold::None);
    if let Some(island) = app.try_state::<std::sync::Arc<crate::island::Shared>>() {
        island.look_again();
    }
    Ok(agent)
}

#[tauri::command]
pub fn get_status(app: AppHandle) -> Result<AgentStatus, String> {
    Ok(agent(&app)?.status())
}

/// The answer of the last update check (ARCHITECTURE.md 8a).
#[tauri::command]
pub fn get_update_status(app: AppHandle) -> Result<aisana_core::updates::UpdateStatus, String> {
    Ok(agent(&app)?.update_status())
}

/// `Check now`: asks GitHub at once and returns the answer.
/// T70.6a: the QR code of the phone app, for the pairing screen. The window passes nothing.
#[tauri::command]
pub async fn apk_qr(app: AppHandle) -> Result<aisana_core::updates::ApkQr, String> {
    Ok(agent(&app)?.apk_qr().await)
}

#[tauri::command]
pub async fn check_updates(app: AppHandle) -> Result<aisana_core::updates::UpdateStatus, String> {
    Ok(agent(&app)?.check_updates().await)
}

/// The place search of `More → Integrations → Weather`: a list of places, or `{ error }`.
#[tauri::command]
pub async fn search_place(app: AppHandle, query: String) -> Result<serde_json::Value, String> {
    Ok(match agent(&app)?.search_place(&query).await {
        Ok(places) => serde_json::to_value(places).map_err(|e| e.to_string())?,
        Err(error) => serde_json::json!({ "error": error }),
    })
}

/// `Refresh`: asks Open-Meteo now; the weather, or `{ error }`.
#[tauri::command]
pub async fn refresh_weather(app: AppHandle) -> Result<serde_json::Value, String> {
    Ok(match agent(&app)?.refresh_weather().await {
        Ok(info) => serde_json::to_value(info).map_err(|e| e.to_string())?,
        Err(error) => serde_json::json!({ "error": error }),
    })
}

/// `More → Integrations → OBS Studio`: connection state, scenes and audio inputs.
#[tauri::command]
pub async fn obs_status(app: AppHandle) -> Result<aisana_core::agent::ObsStatusInfo, String> {
    Ok(agent(&app)?.obs_status().await)
}

/// T31.5: the settings window drew its first frame; the time since the click goes to the log, once per window.
#[tauri::command]
pub fn window_first_frame(window: tauri::WebviewWindow, opening: tauri::State<'_, crate::tray::WindowOpening>) {
    if window.label() != "settings" {
        return;
    }
    if let Some(asked) = opening.0.lock().unwrap().take() {
        tracing::info!("settings window: first frame {} ms after the click", asked.elapsed().as_millis());
    }
}

/// `Set password…`: DPAPI-encrypted and saved; an empty password removes it.
#[tauri::command]
pub fn set_obs_password(app: AppHandle, password: String) -> Result<(), String> {
    agent(&app)?.set_obs_password(&password)
}

/// `More → Integrations → Mail`: the password of one mailbox, DPAPI-encrypted and saved; an empty password removes it.
#[tauri::command]
pub fn set_mail_password(app: AppHandle, account_id: String, password: String) -> Result<(), String> {
    agent(&app)?.set_mail_password(&account_id, &password)
}

/// `More → Integrations → Windows notifications`: the switch, the access Windows gives and the apps seen so far.
#[tauri::command]
pub async fn windows_notifications_status(app: AppHandle) -> Result<aisana_core::agent::WinNotifStatus, String> {
    let agent = agent(&app)?;
    // The question to Windows is a WinRT call: it is asked off the UI thread.
    tauri::async_runtime::spawn_blocking(move || agent.windows_notifications_status()).await.map_err(|e| e.to_string())
}

/// `Phone` page: the kind of network the phones use (the question to Windows is asked off the UI thread).
#[tauri::command]
pub async fn network_status(app: AppHandle) -> Result<aisana_core::agent::NetworkStatus, String> {
    let agent = agent(&app)?;
    tauri::async_runtime::spawn_blocking(move || agent.network_status()).await.map_err(|e| e.to_string())
}

/// M22: every list with all its items (the `list` widget picks one of them by id).
#[tauri::command]
pub fn lists_get(app: AppHandle) -> Result<serde_json::Value, String> {
    Ok(agent(&app)?.assistant().lists_json())
}

/// One reminder as the Reminders window gets it.
fn reminder_json(r: &aisana_core::assistant::Reminder) -> serde_json::Value {
    let mut v = serde_json::json!({ "id": r.id, "text": r.text, "at": r.at, "done": r.done });
    if let Some(repeat) = r.repeat {
        v["repeat"] = repeat.as_str().into();
    }
    v
}

/// M75 (DATA_MODEL.md 25): schedules and events. The checks are those of the voice; a phone has no such command.
#[tauri::command]
pub fn automations_get(app: AppHandle) -> Result<Vec<serde_json::Value>, String> {
    Ok(agent(&app)?.automations().list())
}

#[tauri::command]
pub async fn automation_upsert(app: AppHandle, automation: aisana_core::automations::Draft) -> Result<serde_json::Value, String> {
    let host = wake(&app)?;
    tauri::async_runtime::spawn_blocking(move || host.automation_upsert(&automation)).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn automation_delete(app: AppHandle, id: String) -> Result<(), String> {
    agent(&app)?.automations().delete(&id)
}

#[tauri::command]
pub async fn automation_run_now(app: AppHandle, id: String) -> Result<serde_json::Value, String> {
    wake(&app)?.automation_run_now(&id).await
}

#[tauri::command]
pub async fn automation_options(app: AppHandle) -> Result<serde_json::Value, String> {
    let host = wake(&app)?;
    tauri::async_runtime::spawn_blocking(move || host.automation_options()).await.map_err(|e| e.to_string())
}

/// M22 (DATA_MODEL.md 13.7): every reminder, finished ones too.
#[tauri::command]
pub fn reminders_get(app: AppHandle) -> Result<serde_json::Value, String> {
    Ok(serde_json::Value::Array(agent(&app)?.assistant().reminders_all().iter().map(reminder_json).collect()))
}

/// Adds a reminder (no `id`) or changes the text and the time of one; only ids the agent issued are accepted.
#[tauri::command]
/// `repeat`: `once` | `daily` | `weekdays` | `weekly`; absent keeps the series of an existing reminder (a new one is once).
pub fn reminder_upsert(app: AppHandle, id: Option<String>, text: String, at: String, repeat: Option<String>) -> Result<serde_json::Value, String> {
    use aisana_core::assistant::Repeat;
    let repeat = match repeat.as_deref() {
        None => None,
        Some("once") => Some(None),
        Some(other) => Some(Some(Repeat::parse(other).ok_or("The repeat must be once, daily, weekdays or weekly")?)),
    };
    let r = agent(&app)?.assistant().reminder_upsert(id.as_deref(), &text, &at, repeat, &aisana_core::assistant::Local::now())?;
    Ok(reminder_json(&r))
}

#[tauri::command]
pub fn reminder_delete(app: AppHandle, id: String) -> Result<(), String> {
    if agent(&app)?.assistant().reminder_delete(&id) {
        Ok(())
    } else {
        Err("There is no such reminder".into())
    }
}

/// One item of `list_upsert`: `id` is absent for a new item.
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListItemArg {
    pub id: Option<String>,
    pub text: String,
    pub done: bool,
}

/// Creates a list (no `id`) or replaces the name and the items of one.
#[tauri::command]
pub fn list_upsert(app: AppHandle, id: Option<String>, name: String, items: Vec<ListItemArg>) -> Result<serde_json::Value, String> {
    let items: Vec<(Option<String>, String, bool)> = items.into_iter().map(|i| (i.id, i.text, i.done)).collect();
    let l = agent(&app)?.assistant().list_upsert(id.as_deref(), &name, &items)?;
    Ok(serde_json::json!({ "id": l.id, "name": l.name, "items": l.items.iter().map(|i| serde_json::json!({ "id": i.id, "text": i.text, "done": i.done })).collect::<Vec<_>>() }))
}

#[tauri::command]
pub fn list_delete(app: AppHandle, id: String) -> Result<(), String> {
    if agent(&app)?.assistant().list_delete_id(&id) {
        Ok(())
    } else {
        Err("There is no such list".into())
    }
}

/// The facts of `More -> Voice -> Memory`.
#[tauri::command]
pub fn memory_get(app: AppHandle) -> Result<Vec<aisana_core::voice::memory::Fact>, String> {
    Ok(agent(&app)?.memory().all())
}

#[tauri::command]
pub fn memory_update(app: AppHandle, id: String, text: String) -> Result<aisana_core::voice::memory::Fact, String> {
    agent(&app)?.memory().update(&id, &text)
}

#[tauri::command]
pub fn memory_delete(app: AppHandle, id: String) -> Result<(), String> {
    if agent(&app)?.memory().remove_id(&id) {
        Ok(())
    } else {
        Err("I do not remember that".into())
    }
}

/// `Forget all`.
#[tauri::command]
pub fn memory_clear(app: AppHandle) -> Result<(), String> {
    agent(&app)?.memory().clear()
}

/// The settings of dictation (`dictation.json`).
#[tauri::command]
pub fn voice_dictation_get(app: AppHandle) -> Result<aisana_core::voice::dictation::DictationSettings, String> {
    let host = app.try_state::<aisana_core::voice::host::Host>().ok_or_else(|| "voice control did not start".to_string())?;
    Ok(host.dictation_settings())
}

/// Saves the settings of dictation; an invalid shortcut is an error string. The answer is what was saved (the dictionary is tidied).
#[tauri::command]
pub fn voice_dictation_set(
    app: AppHandle,
    trigger: aisana_core::voice::dictation::Trigger,
    mode: aisana_core::voice::dictation::Mode,
    dictionary: Vec<String>,
) -> Result<aisana_core::voice::dictation::DictationSettings, String> {
    let host = app.try_state::<aisana_core::voice::host::Host>().ok_or_else(|| "voice control did not start".to_string())?;
    host.set_dictation_settings(aisana_core::voice::dictation::DictationSettings { trigger, mode, dictionary })?;
    Ok(host.dictation_settings())
}

/// `Check now`: looks at the mailboxes at once.
#[tauri::command]
pub fn mail_check_now(app: AppHandle) -> Result<(), String> {
    agent(&app)?.mail_check_now();
    Ok(())
}

/// `Check connection` (T31.2): one saved mailbox, step by step with the time of each step.
#[tauri::command]
pub async fn mail_test(app: AppHandle, account_id: String) -> Result<aisana_core::mail::MailTestResult, String> {
    agent(&app)?.mail_test(&account_id).await
}

/// How the last round of the mail loop went for every mailbox.
#[tauri::command]
pub fn mail_status(app: AppHandle) -> Result<Vec<aisana_core::mail::MailAccountStatus>, String> {
    Ok(agent(&app)?.mail_status())
}

/// `More → Integrations → AI coding`: what Claude Code and Codex look like from here.
#[tauri::command]
pub fn cc_status(app: AppHandle) -> Result<aisana_core::agent::CcStatus, String> {
    Ok(agent(&app)?.cc_status())
}

/// `Install`: our status line and permission hook in the Claude Code settings (DATA_MODEL.md 6.8).
#[tauri::command]
pub fn cc_install(app: AppHandle) -> Result<aisana_core::agent::CcStatus, String> {
    agent(&app)?.cc_install()
}

/// `Remove`: takes back only what `Install` wrote.
#[tauri::command]
pub fn cc_uninstall(app: AppHandle) -> Result<aisana_core::agent::CcStatus, String> {
    agent(&app)?.cc_uninstall()
}

/// `More → Integrations → Twitch`: the sign-in and what the agent sees.
#[tauri::command]
pub fn twitch_status(app: AppHandle) -> Result<aisana_core::agent::TwitchStatus, String> {
    Ok(agent(&app)?.twitch_status())
}

/// `Sign in`: the code to type on twitch.tv/activate.
#[tauri::command]
pub async fn twitch_login_start(app: AppHandle) -> Result<aisana_core::twitch::TwitchLogin, String> {
    agent(&app)?.twitch_login_start().await
}

/// `Sign out`: the tokens are deleted.
#[tauri::command]
pub fn twitch_logout(app: AppHandle) -> Result<(), String> {
    agent(&app)?.twitch_logout()
}

/// `More → Integrations → YouTube`: the sign-in and what the agent sees.
#[tauri::command]
pub fn youtube_status(app: AppHandle) -> Result<aisana_core::agent::YoutubeStatus, String> {
    Ok(agent(&app)?.youtube_status())
}

/// `Sign in`: the code to type on google.com/device.
#[tauri::command]
pub async fn youtube_login_start(app: AppHandle) -> Result<aisana_core::youtube::YoutubeLogin, String> {
    agent(&app)?.youtube_login_start().await
}

/// `Sign out`: the tokens are deleted.
#[tauri::command]
pub fn youtube_logout(app: AppHandle) -> Result<(), String> {
    agent(&app)?.youtube_logout()
}

/// `Set secret…`: the client secret of the Google application, encrypted with DPAPI; empty removes it.
#[tauri::command]
pub fn set_youtube_secret(app: AppHandle, secret: String) -> Result<(), String> {
    agent(&app)?.set_youtube_secret(&secret)
}

/// `Download`: opens a release page of the project in the browser (other addresses are refused).
#[tauri::command]
pub fn open_release(app: AppHandle, url: String) -> Result<(), String> {
    agent(&app)?.open_release(&url)
}

#[tauri::command]
pub fn get_config(app: AppHandle) -> Result<ConfigFile, String> {
    Ok(agent(&app)?.config_for_window())
}

#[tauri::command]
pub fn save_config(app: AppHandle, config: ConfigFile) -> Result<SaveResult, String> {
    let autostart = config.autostart;
    let result = agent(&app)?.save_config(config);
    if result == SaveResult::Saved {
        crate::sync_autostart(&app, autostart);
    }
    Ok(result)
}

/// Forgets one rule of "Always allow" (`id` given) or all of them.
#[tauri::command]
pub fn ai_remove_rule(app: AppHandle, id: Option<String>) -> Result<(), String> {
    agent(&app)?.ai_remove_rules(id.as_deref());
    Ok(())
}

/// The connection checks of the Phone tab.
#[tauri::command]
pub async fn diagnose_connection(app: AppHandle) -> Result<Vec<aisana_core::diag::DiagCheck>, String> {
    Ok(agent(&app)?.diagnose().await)
}

/// Adds the Windows Firewall rule for Aisana (Windows asks for administrator rights).
#[tauri::command]
pub async fn fix_firewall() -> Result<(), String> {
    aisana_core::diag::fix_firewall().await
}

#[tauri::command]
pub async fn restart_server(app: AppHandle) -> Result<AgentStatus, String> {
    Ok(agent(&app)?.restart_server().await)
}

#[tauri::command]
pub fn regenerate_api_token(app: AppHandle) -> Result<TokenResult, String> {
    agent(&app)?.regenerate_api_token().map(|api_token| TokenResult { api_token })
}

#[tauri::command]
pub fn get_actions(app: AppHandle) -> Result<ActionsFile, String> {
    Ok(agent(&app)?.actions())
}

#[tauri::command]
pub fn save_actions(app: AppHandle, actions: ActionsFile) -> Result<SaveResult, String> {
    Ok(agent(&app)?.save_actions(actions))
}

#[tauri::command]
pub fn get_layout(app: AppHandle) -> Result<LayoutFile, String> {
    Ok(agent(&app)?.layout())
}

#[tauri::command]
pub fn save_layout(app: AppHandle, layout: LayoutFile) -> Result<SaveResult, String> {
    let result = agent(&app)?.save_layout(layout);
    // The tray menu follows `display.language`.
    if matches!(result, SaveResult::Saved) {
        crate::tray::refresh_language(&app);
        // T80.19: so does the language of speech while none is chosen.
        if let Ok(service) = voice(&app) {
            service.follow_language();
        }
    }
    Ok(result)
}

#[tauri::command]
pub async fn test_action(app: AppHandle, action_id: String) -> Result<TestActionResult, String> {
    Ok(agent(&app)?.test_action(&action_id).await)
}

#[tauri::command]
pub fn start_pairing(app: AppHandle) -> Result<PairingInfo, String> {
    Ok(agent(&app)?.start_pairing())
}

#[tauri::command]
pub fn cancel_pairing(app: AppHandle) -> Result<(), String> {
    agent(&app)?.cancel_pairing();
    Ok(())
}

#[tauri::command]
pub fn list_devices(app: AppHandle) -> Result<Vec<DeviceInfo>, String> {
    Ok(agent(&app)?.list_devices())
}

#[tauri::command]
pub fn revoke_device(app: AppHandle, device_id: String) -> Result<(), String> {
    agent(&app)?.revoke_device(&device_id);
    Ok(())
}

/// `Can answer Claude Code` of one phone (DATA_MODEL.md 11.3).
#[tauri::command]
pub fn set_can_approve(app: AppHandle, device_id: String, allowed: bool) -> Result<bool, String> {
    Ok(agent(&app)?.set_can_approve(&device_id, allowed))
}

#[tauri::command]
pub fn send_test_notification(app: AppHandle) -> Result<(), String> {
    agent(&app)?.push_notification(NotifyReq {
        title: "Aisana test".to_string(),
        body: None,
        level: Some(NotifLevel::Info),
        source: Some("aisana".to_string()),
    });
    Ok(())
}

/// Exe names of programs that currently have a visible window (suggestions for a page's apps).
#[tauri::command]
pub fn list_window_apps() -> Vec<String> {
    aisana_core::collectors::focus::list_window_apps()
}

/// T72.8: the same programs, each with a readable name from the description of its exe file.
#[tauri::command]
pub fn list_window_apps_named(app: AppHandle) -> Vec<aisana_core::collectors::focus::WindowApp> {
    let mut apps = aisana_core::collectors::focus::list_window_apps_named();
    // T73.13: an app of Store that is on the list and not open now still needs its name.
    let listed = voice_host(&app).map(|h| h.assist_get().blocked_apps).unwrap_or_default();
    for exe in listed {
        if !apps.iter().any(|a| a.exe.eq_ignore_ascii_case(&exe)) {
            if let Some(name) = aisana_core::installed::store_name(&exe).filter(|_| exe.to_lowercase().starts_with("shell:")) {
                apps.push(aisana_core::collectors::focus::WindowApp { exe, name });
            }
        }
    }
    apps
}

/// The built-in context page templates (DATA_MODEL.md 7).
#[tauri::command]
pub fn get_templates(app: AppHandle) -> Result<Vec<aisana_core::templates::PageTemplate>, String> {
    Ok(agent(&app)?.get_templates())
}

/// Adds a template's actions and page and saves both files.
#[tauri::command]
pub fn add_template(app: AppHandle, template_id: String) -> Result<SaveResult, String> {
    Ok(agent(&app)?.add_template(&template_id))
}

/// `{ icon: "img:<hash16>" }` or `{ error }`, as in PROTOCOL.md 9.
#[derive(Serialize)]
#[serde(untagged)]
pub enum IconResult {
    Icon { icon: String },
    Error { error: String },
}

impl From<Result<String, String>> for IconResult {
    fn from(r: Result<String, String>) -> Self {
        match r {
            Ok(icon) => IconResult::Icon { icon },
            Err(error) => IconResult::Error { error },
        }
    }
}

/// Icon of a program (exe) from the Shell; runs off the UI thread.
#[tauri::command]
pub async fn icon_from_program(app: AppHandle, path: String) -> Result<IconResult, String> {
    let agent = agent(&app)?;
    tauri::async_runtime::spawn_blocking(move || agent.icon_from_program(&path).into()).await.map_err(|e| e.to_string())
}

/// Icon from a picture file (png, jpg, ico, bmp); runs off the UI thread.
#[tauri::command]
pub async fn icon_from_image(app: AppHandle, path: String) -> Result<IconResult, String> {
    let agent = agent(&app)?;
    tauri::async_runtime::spawn_blocking(move || agent.icon_from_image(&path).into()).await.map_err(|e| e.to_string())
}

/// True while nothing is paired and the layout is untouched: the settings window shows the first-run guide.
#[tauri::command]
pub fn is_first_run(app: AppHandle) -> Result<bool, String> {
    Ok(agent(&app)?.is_first_run())
}

/// Stores an SVG from the icon library as `img:<hash16>` (DATA_MODEL.md 8.4); `{ error: "Unsupported SVG" }` otherwise.
#[tauri::command]
pub fn icon_from_svg(app: AppHandle, svg: String) -> Result<IconResult, String> {
    Ok(aisana_core::icons::icon_from_svg(agent(&app)?.config_dir(), &svg).into())
}

/// Start menu programs for the picker; takes seconds, so it runs off the UI thread.
#[tauri::command]
pub async fn list_installed_apps() -> Result<Vec<aisana_core::installed::InstalledApp>, String> {
    tauri::async_runtime::spawn_blocking(aisana_core::installed::list_installed_apps).await.map_err(|e| e.to_string())
}

/// One `.exe` or `.lnk` (dropped from Explorer or chosen with the dialog) as a program: name, target, arguments, icon (M14).
#[tauri::command]
pub async fn describe_program(path: String) -> Result<DescribeResult, String> {
    tauri::async_runtime::spawn_blocking(move || aisana_core::installed::describe_program(&path).map(DescribeResult::App).unwrap_or_else(|error| DescribeResult::Error { error }))
        .await
        .map_err(|e| e.to_string())
}

/// `InstalledApp` or `{ error }`, as in PROTOCOL.md 9.
#[derive(Serialize)]
#[serde(untagged)]
pub enum DescribeResult {
    App(aisana_core::installed::InstalledApp),
    Error { error: String },
}

/// Sharpens the icons of program buttons that have a 96 px picture (M14); runs off the UI thread.
#[tauri::command]
pub async fn refresh_program_icons(app: AppHandle) -> Result<aisana_core::agent::RefreshIcons, String> {
    let agent = agent(&app)?;
    tauri::async_runtime::spawn_blocking(move || agent.refresh_program_icons()).await.map_err(|e| e.to_string())
}

fn bundled_wallpapers(app: &AppHandle) -> Option<std::path::PathBuf> {
    let client = app.path().resolve("client", tauri::path::BaseDirectory::Resource).ok().filter(|p| p.exists());
    aisana_core::wallpapers::bundled(client.as_deref())
}

/// T74.1: a wallpaper file as a data URL for the window; `null` while it is not on this PC.
#[tauri::command]
pub fn wallpaper_get(app: AppHandle, file: String) -> Result<Option<String>, String> {
    Ok(aisana_core::wallpapers::data_url(agent(&app)?.config_dir(), bundled_wallpapers(&app).as_deref(), &file))
}

/// T74.1: downloads a chosen wallpaper; an error leaves everything as it was.
#[tauri::command]
pub async fn wallpaper_fetch(app: AppHandle, id: String) -> Result<(), String> {
    let config = agent(&app)?.config_dir().to_path_buf();
    aisana_core::wallpapers::fetch(&config, bundled_wallpapers(&app).as_deref(), &id).await
}

/// How many program buttons have a low-resolution icon (M14).
#[tauri::command]
pub fn count_lowres_icons(app: AppHandle) -> Result<usize, String> {
    Ok(agent(&app)?.count_lowres_icons())
}

/// Data URL of a stored `img:` icon (settings-window preview); `null` for other kinds or a missing file.
#[tauri::command]
pub fn get_icon_preview(app: AppHandle, icon: String) -> Result<Option<String>, String> {
    Ok(agent(&app)?.icon_preview(&icon))
}

/// Opens `<configDir>\logs` in Explorer (created when missing).
#[tauri::command]
pub fn open_logs_dir(app: AppHandle) -> Result<(), String> {
    let dir = aisana_core::logging::logs_dir(agent(&app)?.config_dir());
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    std::process::Command::new("explorer.exe").arg(dir).spawn().map(drop).map_err(|e| e.to_string())
}

/// M49: the sound settings of Windows, where the level of a quiet microphone is raised (a fixed address, no argument).
#[tauri::command]
pub fn open_sound_settings() -> Result<(), String> {
    std::process::Command::new("explorer.exe").arg("ms-settings:sound").spawn().map(drop).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn open_config_dir(app: AppHandle) -> Result<(), String> {
    let agent = agent(&app)?;
    std::process::Command::new("explorer.exe").arg(agent.config_dir()).spawn().map(drop).map_err(|e| e.to_string())
}

/// T77.6: the files that could not be read and were kept as `.broken`; asking forgets them.
#[tauri::command]
pub fn take_file_notices(app: AppHandle) -> Result<Vec<String>, String> {
    Ok(aisana_core::userfile::take_notices(agent(&app)?.config_dir()))
}

/// T30.8: Home Assistant as the settings window shows it.
#[tauri::command]
pub async fn ha_get(app: AppHandle) -> Result<aisana_core::agent::HaStatus, String> {
    Ok(agent(&app)?.ha_status().await)
}

#[tauri::command]
pub async fn ha_set_config(app: AppHandle, url: String, token: String, entities: Vec<String>) -> Result<(), String> {
    agent(&app)?.ha_set_config(&url, &token, entities)
}

/// The number of entities the server answers with.
#[tauri::command]
pub async fn ha_test(app: AppHandle, url: String, token: String) -> Result<usize, String> {
    agent(&app)?.ha_test(&url, &token).await
}

/// T30.2: the "Close" button of a program in the memory list of the island; the agent asks "close it?" first.
#[tauri::command]
pub fn memory_close(app: AppHandle, pid: u32) -> Result<(), String> {
    let host = app.try_state::<aisana_core::voice::host::Host>().ok_or_else(|| "voice control did not start".to_string())?;
    host.memory_close(pid)
}

// ---- M30: meeting notes (T30.1) ----

#[tauri::command]
pub fn notes_list(app: AppHandle) -> Result<Vec<aisana_core::notes::Entry>, String> {
    Ok(agent(&app)?.notes().list())
}

#[tauri::command]
pub fn notes_delete(app: AppHandle, id: String) -> Result<(), String> {
    agent(&app)?.notes().delete(&id)
}

#[tauri::command]
pub fn notes_open_folder(app: AppHandle) -> Result<(), String> {
    let dir = agent(&app)?.notes().dir().to_path_buf();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    std::process::Command::new("explorer.exe").arg(dir).spawn().map(drop).map_err(|e| e.to_string())
}

/// The stop button of the island; `false`: nothing was being recorded.
#[tauri::command]
pub fn notes_stop(app: AppHandle) -> Result<bool, String> {
    Ok(agent(&app)?.notes().stop())
}

/// `config.notes.keepAudio`: "Keep the sound", off by default.
#[tauri::command]
pub fn notes_keep_audio_get(app: AppHandle) -> Result<bool, String> {
    Ok(agent(&app)?.notes_keep_audio())
}

#[tauri::command]
pub fn notes_keep_audio_set(app: AppHandle, keep: bool) -> Result<bool, String> {
    agent(&app)?.set_notes_keep_audio(keep)
}

// ---- M21: voice control (shared/src/ipc.ts `voice_*`; the event `voice-status` carries every change) ----

fn voice(app: &AppHandle) -> Result<aisana_core::ai::service::VoiceService, String> {
    app.try_state::<aisana_core::ai::service::VoiceService>().map(|s| s.inner().clone()).ok_or_else(|| "voice control did not start".to_string())
}

#[tauri::command]
pub fn voice_status(app: AppHandle) -> Result<aisana_core::ai::service::VoiceStatus, String> {
    Ok(voice(&app)?.status())
}

/// T32.3: what the mini panel of the tray shows.
#[tauri::command]
pub async fn tray_state(app: AppHandle) -> Result<serde_json::Value, String> {
    let agent = agent(&app)?.clone();
    tokio::task::spawn_blocking(move || aisana_core::tray_panel::state(&agent)).await.map_err(|e| e.to_string())
}

/// A key of the panel: a favourite or "Join" of an event.
#[tauri::command]
pub async fn tray_press(app: AppHandle, action_id: String) -> Result<(), String> {
    let agent = agent(&app)?.clone();
    agent.tray_press(&action_id).await
}

#[tauri::command]
pub async fn tray_volume(percent: u8) -> Result<(), String> {
    tokio::task::spawn_blocking(move || aisana_core::audio::set_volume(percent.min(100))).await.map_err(|e| e.to_string())?
}

/// `mic` = the microphone, otherwise the sound of the PC.
#[tauri::command]
pub async fn tray_mute(mic: bool) -> Result<(), String> {
    use aisana_core::model::AudioOp;
    let op = if mic { AudioOp::MicToggle } else { AudioOp::OutMuteToggle };
    tokio::task::spawn_blocking(move || aisana_core::audio::toggle(op)).await.map_err(|e| e.to_string())?
}

/// "Open settings" of the panel.
///
/// `async` is required: a sync command runs inside the calling page's WebView2 message handler, and a window built there
/// never finishes loading on Windows (it stays blank and the main thread hangs). From an async command the closure is
/// queued to the event loop instead of running inline.
#[tauri::command]
pub async fn tray_open_settings(app: AppHandle) {
    crate::mini::close(&app);
    let handle = app.clone();
    if let Err(e) = app.run_on_main_thread(move || crate::tray::show_settings(&handle)) {
        tracing::warn!("settings window: {e}");
    }
}

/// The chosen keys of the panel (ids of actions); `chosen` false = the default ones.
#[tauri::command]
pub fn tray_favorites_get(app: AppHandle) -> Result<serde_json::Value, String> {
    let agent = agent(&app)?;
    Ok(serde_json::json!({ "chosen": agent.config().tray.is_some(), "favorites": aisana_core::tray_panel::favorite_ids(&agent) }))
}

#[tauri::command]
pub fn tray_favorites_set(app: AppHandle, favorites: Vec<String>) -> Result<(), String> {
    agent(&app)?.set_tray_favorites(favorites)
}

/// T32.2: the calendar. The link goes in only; it never comes back to the window.
#[tauri::command]
pub fn calendar_get(app: AppHandle) -> Result<serde_json::Value, String> {
    Ok(agent(&app)?.calendar_view())
}

#[tauri::command]
pub fn calendar_set(app: AppHandle, url: String) -> Result<serde_json::Value, String> {
    let agent = agent(&app)?;
    agent.calendar_set(&url)?;
    Ok(agent.calendar_view())
}

#[tauri::command]
pub fn calendar_refresh(app: AppHandle) -> Result<(), String> {
    agent(&app)?.calendar_refresh();
    Ok(())
}

/// T32.1: the wake word "Aisana" (off by default).
#[tauri::command]
pub fn wake_get(app: AppHandle) -> Result<aisana_core::voice::wake_host::WakeStatus, String> {
    Ok(wake(&app)?.wake().status())
}

/// The switch and the sensitivity (`low`, `medium`, `high`); turning it on the first time downloads its files.
#[tauri::command]
pub fn wake_set(app: AppHandle, enabled: bool, sensitivity: aisana_core::voice::wake::Sensitivity) -> Result<aisana_core::voice::wake_host::WakeStatus, String> {
    wake(&app)?.wake().set(enabled, sensitivity)
}

/// "Say Aisana": for 15 s a detection is only counted (`heard`), it starts no request.
#[tauri::command]
pub fn wake_test(app: AppHandle, on: bool) -> Result<aisana_core::voice::wake_host::WakeStatus, String> {
    Ok(wake(&app)?.wake().test(on))
}

fn wake(app: &AppHandle) -> Result<aisana_core::voice::host::Host, String> {
    app.try_state::<aisana_core::voice::host::Host>().map(|h| h.inner().clone()).ok_or_else(|| "voice control did not start".to_string())
}

/// `Turn on voice control` (download) or `Retry` (servers gave up).
#[tauri::command]
pub fn voice_enable(app: AppHandle) -> Result<aisana_core::ai::service::VoiceStatus, String> {
    Ok(voice(&app)?.enable())
}

/// `Download again` of a damaged model file (T28.2).
#[tauri::command]
pub async fn voice_redownload(app: AppHandle) -> Result<aisana_core::ai::service::VoiceStatus, String> {
    voice(&app)?.redownload().await
}

/// `Check voice` (T28.3): the four steps; every change also goes to the window as the event `voice-check`. A dry run.
#[tauri::command]
pub async fn voice_self_check(app: AppHandle) -> Result<Vec<aisana_core::voice::check::CheckStep>, String> {
    let host = app.try_state::<aisana_core::voice::host::Host>().ok_or_else(|| "voice control did not start".to_string())?.inner().clone();
    let window = app.clone();
    host.self_check(std::sync::Arc::new(move |steps: &[aisana_core::voice::check::CheckStep]| {
        let _ = window.emit("voice-check", steps.to_vec());
    }))
    .await
}

/// M48 (T48.4): the face now, for the first frame of a window; then the event `face`.
#[tauri::command]
pub fn face_get(app: AppHandle) -> aisana_core::voice::face::FaceInfo {
    voice_host(&app).map(|h| h.face()).unwrap_or_else(|_| aisana_core::voice::face::FaceInfo::idle())
}

/// The sink of the voice training: the event `voice-train` (PROTOCOL "IPC M47").
fn train_sink(app: &AppHandle) -> aisana_core::voice::host::TrainSink {
    let window = app.clone();
    std::sync::Arc::new(move |event: aisana_core::voice::training::TrainEvent| {
        let _ = window.emit("voice-train", event);
    })
}

#[derive(serde::Serialize)]
pub struct TrainStarted {
    session: String,
    phrases: Vec<aisana_core::voice::training::TrainPhrase>,
}

#[tauri::command]
pub fn voice_recent(app: AppHandle) -> Result<Vec<aisana_core::voice::phrases::Request>, String> {
    Ok(voice_host(&app)?.recent_requests())
}

#[derive(serde::Serialize)]
pub struct TextStarted {
    id: String,
}

/// T71.3s: a request typed in the Talk screen.
/// `async`: what a request sets off runs inside this call, and the thread of the windows has a stack of 1 MB only (the
/// same for `task_answer`, `voice_choose` and `voice_confirm`).
#[tauri::command]
pub async fn voice_text(app: AppHandle, text: String) -> Result<TextStarted, String> {
    voice_host(&app)?.voice_text(&text).map(|id| TextStarted { id })
}

/// T73.6: the answer to a question of an agent, written in the card itself (PROTOCOL 11).
#[tauri::command]
pub async fn task_answer(app: AppHandle, id: String, text: String, ask: Option<String>) -> Result<(), String> {
    voice_host(&app)?.task_answer(&id, &text, ask.as_deref())
}

/// T78.1: the timers set by voice, the one that ends first at the top; then the event `aisana://voice_timers`.
#[tauri::command]
pub fn voice_timers_get(app: AppHandle) -> Result<Vec<aisana_core::voice::timers::View>, String> {
    Ok(voice_host(&app)?.timers())
}

/// T78.1: a button of a timer: a minute or five more, cancel, or take a finished one off.
#[tauri::command]
pub fn voice_timer_change(app: AppHandle, id: String, op: String) -> Result<(), String> {
    voice_host(&app)?.timer_change(&id, &op)
}

/// T76.6: a button of a question; only its number goes back.
#[tauri::command]
pub async fn voice_choose(app: AppHandle, id: String, ask: String, index: u32) -> Result<(), String> {
    voice_host(&app)?.voice_choose(&id, &ask, index as usize);
    Ok(())
}

#[tauri::command]
pub fn voice_listen_stop(app: AppHandle, id: String) -> Result<(), String> {
    voice_host(&app)?.voice_listen_stop(&id);
    Ok(())
}

/// T71.3s: the cards of the Talk screen; a change of one is the event `task_changed`.
#[tauri::command]
pub fn tasks_recent(app: AppHandle) -> Result<Vec<aisana_core::voice::tasks::TaskCard>, String> {
    Ok(voice_host(&app)?.tasks_recent())
}

#[tauri::command]
pub fn task_stop(app: AppHandle, id: String) -> Result<(), String> {
    voice_host(&app)?.task_stop(&id)
}

/// T80.9: the island is done with the line of a smart task that ended: it was closed or its time is up.
#[tauri::command]
pub fn island_smart_done(app: AppHandle, id: String) -> Result<(), String> {
    voice_host(&app)?.smart_done(&id);
    Ok(())
}

/// T80 (PROTOCOL.md 11): the field "say more" of a smart task.
#[tauri::command]
pub fn task_refine(app: AppHandle, id: String, text: String) -> Result<(), String> {
    voice_host(&app)?.task_refine(&id, &text)
}

/// T80 (PROTOCOL.md 11): the smart mode; a change is the event `aisana://smart`.
#[tauri::command]
pub async fn smart_get(app: AppHandle) -> Result<aisana_core::smart::SmartMode, String> {
    Ok(voice_host(&app)?.smart_get().await)
}

#[tauri::command]
pub async fn smart_set(app: AppHandle, r#use: Option<aisana_core::model::SmartUse>, model: Option<String>, effort: Option<aisana_core::model::SmartEffort>) -> Result<aisana_core::smart::SmartMode, String> {
    voice_host(&app)?.smart_set(r#use, model, effort).await
}

#[tauri::command]
pub fn smart_consent(app: AppHandle, yes: bool) -> Result<aisana_core::smart::SmartMode, String> {
    voice_host(&app)?.smart_consent(yes)
}

#[tauri::command]
pub async fn smart_sign_in(app: AppHandle) -> Result<aisana_core::smart::SmartMode, String> {
    Ok(voice_host(&app)?.smart_sign_in())
}

#[tauri::command]
pub async fn smart_sign_in_cancel(app: AppHandle) -> Result<aisana_core::smart::SmartMode, String> {
    Ok(voice_host(&app)?.smart_sign_in_cancel())
}

#[tauri::command]
pub async fn smart_sign_out(app: AppHandle) -> Result<aisana_core::smart::SmartMode, String> {
    voice_host(&app)?.smart_sign_out().await
}

/// T79.3: a field of the island is typed into (`on`), or the typing is over.
#[tauri::command]
pub fn island_keyboard(app: AppHandle, on: bool) {
    crate::island::keyboard(&app, on);
}

/// T79.3 (PROTOCOL.md 11): the "Text" window of the island; a change is the event `aisana://text_tool`.
#[tauri::command]
pub fn text_tool_get(app: AppHandle) -> Result<Option<aisana_core::voice::texttool::TextTool>, String> {
    Ok(voice_host(&app)?.text_tool_get())
}

#[tauri::command]
pub async fn text_tool_open(app: AppHandle) -> Result<aisana_core::voice::texttool::TextTool, String> {
    Ok(voice_host(&app)?.text_tool_open().await)
}

#[tauri::command]
pub async fn text_tool_run(app: AppHandle, id: String, action: aisana_core::voice::texttool::Action, lang: Option<String>, source: Option<String>) -> Result<(), String> {
    voice_host(&app)?.text_tool_run(&id, action, lang, source)
}

#[tauri::command]
pub fn text_tool_stop(app: AppHandle, id: String) -> Result<(), String> {
    voice_host(&app)?.text_tool_stop(&id);
    Ok(())
}

#[tauri::command]
pub async fn text_tool_close(app: AppHandle, id: String) -> Result<(), String> {
    voice_host(&app)?.text_tool_close(&id);
    Ok(())
}

#[tauri::command]
pub async fn text_tool_copy(app: AppHandle, id: String) -> Result<(), String> {
    voice_host(&app)?.text_tool_copy(&id).await
}

#[tauri::command]
pub async fn text_tool_replace(app: AppHandle, id: String) -> Result<&'static str, String> {
    voice_host(&app)?.text_tool_replace(&id).await
}

/// T72.6: "Only show" and the list "Do not touch"; a change is the event `assist_changed`.
#[tauri::command]
pub fn assist_get(app: AppHandle) -> Result<aisana_core::voice::screentask::AssistInfo, String> {
    Ok(voice_host(&app)?.assist_get())
}

#[tauri::command]
pub fn assist_set(app: AppHandle, show_only: Option<bool>, blocked_apps: Option<Vec<String>>) -> Result<(), String> {
    voice_host(&app)?.assist_set(show_only, blocked_apps)
}

/// T73.1 (PROTOCOL.md 11): the MCP server; a change is the event `mcp_changed`.
#[tauri::command]
pub fn mcp_info(app: AppHandle) -> Result<aisana_core::mcp::McpInfo, String> {
    Ok(agent_of(&app)?.mcp().info())
}

#[tauri::command]
pub fn mcp_set(app: AppHandle, on: bool) -> Result<(), String> {
    agent_of(&app)?.mcp_set(on)
}

/// `agent`: `claude`, `codex` or `antigravity`.
#[tauri::command]
pub fn mcp_command(app: AppHandle, agent: String) -> Result<aisana_core::mcp::McpCommand, String> {
    agent_of(&app)?.mcp_command(&agent)
}

#[tauri::command]
pub fn mcp_reset(app: AppHandle) -> Result<(), String> {
    agent_of(&app)?.mcp_reset()
}

fn agent_of(app: &AppHandle) -> Result<Agent, String> {
    app.try_state::<Agent>().map(|a| a.inner().clone()).ok_or_else(|| "the agent is not running".to_string())
}

#[tauri::command]
pub fn voice_commands(app: AppHandle, query: Option<String>) -> Result<Vec<aisana_core::voice::host::CommandSample>, String> {
    Ok(voice_host(&app)?.commands(query.as_deref()))
}

#[tauri::command]
pub fn voice_unheard(app: AppHandle) -> Result<Vec<aisana_core::voice::phrases::Unheard>, String> {
    Ok(voice_host(&app)?.unheard())
}

#[tauri::command]
pub fn voice_teach(app: AppHandle, at: String, meant: String) -> Result<(), String> {
    voice_host(&app)?.teach(&at, &meant)
}

#[derive(serde::Serialize)]
pub struct PhrasesInfo {
    on: bool,
    files: usize,
    bytes: u64,
}

#[tauri::command]
pub fn voice_phrases_info(app: AppHandle) -> Result<PhrasesInfo, String> {
    let (files, bytes) = voice_host(&app)?.phrases_usage();
    Ok(PhrasesInfo { on: voice(&app)?.status().keep_phrases, files, bytes })
}

#[tauri::command]
pub fn voice_phrases_open(app: AppHandle) -> Result<(), String> {
    let dir = voice_host(&app)?.phrases_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    std::process::Command::new("explorer.exe").arg(dir).spawn().map(|_| ()).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn voice_phrases_clear(app: AppHandle) -> Result<(), String> {
    voice_host(&app)?.phrases_clear();
    Ok(())
}

#[tauri::command]
pub fn voice_train_status(app: AppHandle) -> Result<aisana_core::voice::training::TrainStatus, String> {
    Ok(voice_host(&app)?.train_status())
}

#[tauri::command]
pub fn voice_train_start(app: AppHandle) -> Result<TrainStarted, String> {
    let (session, phrases) = voice_host(&app)?.train_start()?;
    Ok(TrainStarted { session, phrases })
}

#[tauri::command]
pub async fn voice_train_record(app: AppHandle, session: String, id: u32) -> Result<(), String> {
    voice_host(&app)?.train_record(&session, id, train_sink(&app)).await
}

#[tauri::command]
pub async fn voice_train_finish(app: AppHandle, session: String, keep_recordings: bool) -> Result<aisana_core::voice::training::TrainResult, String> {
    voice_host(&app)?.train_finish(&session, keep_recordings, train_sink(&app)).await
}

#[tauri::command]
pub fn voice_train_cancel(app: AppHandle, session: String) -> Result<(), String> {
    voice_host(&app)?.train_cancel(&session)
}

/// Name and bytes of every file of a report.
type ReportFiles = Vec<(String, Vec<u8>)>;

/// The files of a problem report that the window shows; "Save" writes exactly these (T37.3).
#[derive(Default)]
pub struct ReportDraft(std::sync::Mutex<Option<ReportFiles>>);

#[derive(serde::Serialize)]
pub struct ReportFile {
    pub name: String,
    pub text: String,
}

/// `Report a problem` (T31.3, T37.3): runs "Check voice" and builds a report without secrets. Writes and sends nothing.
#[tauri::command]
pub async fn preview_problem_report(app: AppHandle) -> Result<Vec<ReportFile>, String> {
    let agent = agent(&app)?;
    let voice_status = voice(&app).ok().and_then(|v| serde_json::to_value(v.status()).ok()).unwrap_or_default();
    let host = app.try_state::<aisana_core::voice::host::Host>().map(|h| h.inner().clone());
    let checked = match host {
        Some(host) => host.self_check(std::sync::Arc::new(|_: &[aisana_core::voice::check::CheckStep]| {})).await,
        None => Err("voice control did not start".to_string()),
    };
    let voice_check = match checked {
        Ok(steps) => serde_json::to_value(steps).map_err(|e| e.to_string())?,
        // A report without the check is still a report; it says why there is none.
        Err(error) => serde_json::json!({ "error": error }),
    };
    let request = aisana_core::report::Request {
        out_dir: Default::default(),
        voice_log: aisana_core::voice::mic::log_path(),
        voice_status,
        voice_check,
        webview: tauri::webview_version().ok(),
    };
    let files = tauri::async_runtime::spawn_blocking(move || aisana_core::report::build(&agent, &request, &aisana_core::assistant::Local::now()))
        .await
        .map_err(|e| e.to_string())?;
    let shown = files.iter().map(|(name, bytes)| ReportFile { name: name.clone(), text: String::from_utf8_lossy(bytes).into_owned() }).collect();
    *app.state::<ReportDraft>().0.lock().unwrap() = Some(files);
    Ok(shown)
}

/// Writes the report that was shown to the desktop and answers its path.
#[tauri::command]
pub async fn save_problem_report(app: AppHandle) -> Result<String, String> {
    let out_dir = app.path().desktop_dir().map_err(|e| format!("the desktop folder was not found: {e}"))?;
    let files = app.state::<ReportDraft>().0.lock().unwrap().clone().ok_or_else(|| "open the report first".to_string())?;
    tauri::async_runtime::spawn_blocking(move || aisana_core::report::pack(&files, &out_dir, &aisana_core::assistant::Local::now()).map(|p| p.display().to_string()))
        .await
        .map_err(|e| e.to_string())?
}

/// `Save a backup` (T31.4): one `.decka` file without secrets, at the place the user chose.
#[tauri::command]
pub async fn backup_export(app: AppHandle, path: String) -> Result<String, String> {
    let agent = agent(&app)?;
    tauri::async_runtime::spawn_blocking(move || aisana_core::backup::export_to(&agent, std::path::Path::new(&path)).map(|p| p.display().to_string()))
        .await
        .map_err(|e| e.to_string())?
}

/// What restoring a backup would change; nothing is written.
#[tauri::command]
pub async fn backup_preview(app: AppHandle, path: String) -> Result<aisana_core::backup::Preview, String> {
    let agent = agent(&app)?;
    tauri::async_runtime::spawn_blocking(move || aisana_core::backup::preview(&agent, std::path::Path::new(&path)))
        .await
        .map_err(|e| e.to_string())?
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupRestored {
    safety_copy: String,
    secrets: Vec<aisana_core::backup::MissingSecret>,
    /// The voice settings were written to their files, but the running voice control did not take them.
    #[serde(skip_serializing_if = "Option::is_none")]
    voice_error: Option<String>,
}

/// `Apply` of the previewed backup.
#[tauri::command]
pub async fn backup_apply(app: AppHandle, path: String, digest: String) -> Result<BackupRestored, String> {
    let agent = agent(&app)?;
    let applied = tauri::async_runtime::spawn_blocking(move || aisana_core::backup::apply(&agent, std::path::Path::new(&path), &digest))
        .await
        .map_err(|e| e.to_string())??;
    let mut voice_error = None;
    if let Some(v) = applied.voice {
        let args = aisana_core::ai::service::VoiceSetArgs {
            hotkey: Some(v.hotkey),
            keep_loaded: Some(v.keep_loaded),
            unload_after_min: Some(v.unload_after_min),
            speak: Some(v.speak),
            phone_button: Some(v.phone_button),
            ..Default::default()
        };
        voice_error = voice(&app).and_then(|service| service.set(args)).err();
    }
    if let Some(settings) = applied.dictation {
        if let Some(host) = app.try_state::<aisana_core::voice::host::Host>() {
            voice_error = host.set_dictation_settings(settings).err().or(voice_error);
        }
    }
    if let Some(host) = app.try_state::<aisana_core::voice::host::Host>() {
        host.restore_clocks(applied.alarms, applied.timers);
    }
    Ok(BackupRestored { safety_copy: applied.safety_copy.display().to_string(), secrets: applied.secrets, voice_error })
}

#[tauri::command]
pub fn voice_cancel(app: AppHandle) -> Result<aisana_core::ai::service::VoiceStatus, String> {
    Ok(voice(&app)?.cancel())
}

/// T78.14: fetches only the model of the smart answers and its program; voice control goes on in commands meanwhile.
#[tauri::command]
pub fn voice_smart_download(app: AppHandle) -> Result<aisana_core::ai::service::VoiceStatus, String> {
    Ok(voice(&app)?.smart_download())
}

#[tauri::command]
pub fn voice_smart_pause(app: AppHandle) -> Result<aisana_core::ai::service::VoiceStatus, String> {
    Ok(voice(&app)?.smart_pause())
}

/// `Retry` on the island after "Heard nothing": starts a PC voice request, as if the hotkey were pressed.
#[tauri::command]
/// T72.7: with `mode` the orb of the field of the Talk screen listens (`send`: done like a spoken request; `draft`: the
/// words come back as the event `voice_draft`) and the id is returned; without it, the old retry.
pub fn voice_listen(app: AppHandle, mode: Option<String>) -> Result<Option<TextStarted>, String> {
    let Some(mode) = mode else {
        wake(&app)?.trigger();
        return Ok(None);
    };
    let mode = match mode.as_str() {
        "send" => aisana_core::voice::pipeline::ListenMode::Send,
        "draft" => aisana_core::voice::pipeline::ListenMode::Draft,
        _ => return Err("invalid_args: mode is \"send\" or \"draft\"".into()),
    };
    voice_host(&app)?.voice_listen(mode).map(|id| Some(TextStarted { id }))
}

#[tauri::command]
pub async fn voice_remove(app: AppHandle) -> Result<aisana_core::ai::service::VoiceStatus, String> {
    // T33.1: the process of the neural voice holds files of the folder that goes away.
    if let Some(host) = app.try_state::<aisana_core::voice::host::Host>() {
        host.reply_voices().unload();
    }
    Ok(voice(&app)?.remove().await)
}

/// T58.1: "Delete" of a downloaded language of speech. The PC decides which files go (only a chosen language's code).
#[tauri::command]
pub async fn voice_speech_delete(app: AppHandle, lang: String) -> Result<aisana_core::ai::service::VoiceStatus, String> {
    voice(&app)?.delete_speech(&lang).await
}

// ---- T33.1: the neural voice of the answers ----------------------------------------------------------------------

type ReplyVoices = aisana_core::voice::piper_host::ReplyVoiceState;

fn voice_host(app: &AppHandle) -> Result<aisana_core::voice::host::Host, String> {
    app.try_state::<aisana_core::voice::host::Host>().map(|h| h.inner().clone()).ok_or_else(|| "voice control did not start".to_string())
}

#[tauri::command]
pub fn reply_voice_get(app: AppHandle) -> Result<ReplyVoices, String> {
    Ok(voice_host(&app)?.reply_voices().state())
}

#[tauri::command]
pub fn reply_voice_set_engine(app: AppHandle, engine: String) -> Result<ReplyVoices, String> {
    let engine = aisana_core::voice::piper_host::Engine::parse(&engine).ok_or("There is no such engine")?;
    voice(&app)?.set_reply_engine(engine);
    reply_voice_get(app)
}

/// T68.2: the timbre of the voice of Aisana, `F1`..`F5`.
#[tauri::command]
pub fn reply_voice_set_timbre(app: AppHandle, timbre: String) -> Result<ReplyVoices, String> {
    voice(&app)?.set_reply_timbre(&timbre)?;
    reply_voice_get(app)
}

/// T68.2: who reads English, `aisana` or `heart`.
#[tauri::command]
pub fn reply_voice_set_english(app: AppHandle, voice_id: String) -> Result<ReplyVoices, String> {
    voice(&app)?.set_reply_english(&voice_id)?;
    reply_voice_get(app)
}

#[tauri::command]
pub fn reply_voice_select(app: AppHandle, lang: String, id: String) -> Result<ReplyVoices, String> {
    if !voice_host(&app)?.reply_voices().voices().iter().any(|v| v.id == id && v.lang == lang) {
        return Err("There is no such voice".into());
    }
    voice(&app)?.set_reply_voice(&lang, &id);
    reply_voice_get(app)
}

/// Returns when the download is over; `reply_voice_get` says meanwhile how far it is.
#[tauri::command]
pub async fn reply_voice_download(app: AppHandle, id: String) -> Result<ReplyVoices, String> {
    let piper = voice_host(&app)?.reply_voices();
    piper.download(&id).await?;
    let lang = piper.voices().into_iter().find(|v| v.id == id).map(|v| v.lang);
    // A voice that was just asked for is the one that reads.
    if let Some(lang) = lang {
        voice(&app)?.set_reply_voice(&lang, &id);
    }
    Ok(piper.state())
}

#[tauri::command]
pub async fn reply_voice_preview(app: AppHandle, id: String) -> Result<(), String> {
    let host = voice_host(&app)?;
    tauri::async_runtime::spawn_blocking(move || host.preview_voice(&id)).await.map_err(|e| format!("The action did not finish: {e}"))?
}

#[tauri::command]
pub fn reply_voice_remove(app: AppHandle, id: String) -> Result<ReplyVoices, String> {
    voice_host(&app)?.reply_voices().remove(&id)?;
    reply_voice_get(app)
}

#[tauri::command]
#[allow(clippy::too_many_arguments)] // flat keys like every other command: one parameter per setting
pub fn voice_set(
    app: AppHandle,
    model: Option<aisana_core::ai::service::ModelChoice>,
    hotkey: Option<Vec<String>>,
    keep_loaded: Option<bool>,
    unload_after_min: Option<u32>,
    speak: Option<bool>,
    follow_up_sec: Option<u32>,
    start_sound: Option<bool>,
    speech_percent: Option<u32>,
    phone_button: Option<bool>,
    mic: Option<String>,
    light_stt: Option<bool>,
    accurate_stt: Option<bool>,
    smart_answers: Option<bool>,
    mode: Option<aisana_core::ai::service::VoiceMode>,
    stt_keep_loaded: Option<bool>,
    lighter_stt: Option<bool>,
    hotkey_hold: Option<bool>,
    speech_langs: Option<Vec<String>>,
    keep_phrases: Option<bool>,
    name_check: Option<bool>,
    speech_notice_seen: Option<bool>,
) -> Result<aisana_core::ai::service::VoiceStatus, String> {
    // Flat camelCase keys like every other command (shared/src/ipc.ts `VoiceSetArgs`); tools/check-ipc.mjs guards the names.
    voice(&app)?.set(aisana_core::ai::service::VoiceSetArgs { model, hotkey, keep_loaded, unload_after_min, speak, follow_up_sec, start_sound, speech_percent, phone_button, mic, light_stt, accurate_stt, lighter_stt, smart_answers, mode, stt_keep_loaded, hotkey_hold, speech_langs, keep_phrases, name_check, speech_notice_seen })
}

/// The Yes/No of the voice pill (oice_confirm of shared/src/ipc.ts); an unknown id is ignored by the pipeline.
#[tauri::command]
pub async fn voice_confirm(app: AppHandle, id: String, yes: bool, ask: Option<String>) -> Result<(), String> {
    let host = app.try_state::<aisana_core::voice::host::Host>().ok_or_else(|| "voice control did not start".to_string())?;
    host.confirm(&id, yes, ask.as_deref());
    Ok(())
}

/// `voice.context.enabled` (T26.7): hints by the active program when the island opens.
#[tauri::command]
pub fn voice_context_get(app: AppHandle) -> Result<bool, String> {
    Ok(agent(&app)?.voice_context_enabled())
}

#[tauri::command]
pub fn voice_context_set(app: AppHandle, enabled: bool) -> Result<bool, String> {
    let saved = agent(&app)?.set_voice_context_enabled(enabled)?;
    // The model server loads the projector of Screen help only while this is on: restarted behind the window (T29.P2).
    if let Ok(service) = voice(&app) {
        tauri::async_runtime::spawn(async move { service.apply_screen_help().await });
    }
    Ok(saved)
}

/// `config.island` (T29.5): how the island rests while a song plays.
#[tauri::command]
pub fn island_config_get(app: AppHandle) -> Result<aisana_core::island::Settings, String> {
    Ok(agent(&app)?.island_settings())
}

#[tauri::command]
pub fn island_config_set(app: AppHandle, resting_mode: Option<String>, bar_height: Option<u32>, bar_position: Option<String>) -> Result<aisana_core::island::Settings, String> {
    agent(&app)?.set_island_settings(aisana_core::model::IslandConfig { resting_mode, bar_height, bar_position })
}

/// T29.8: the island hands over the answer it shows, in the language of the interface, to be spoken (if that is switched on).
#[tauri::command]
pub fn voice_speak_reply(app: AppHandle, text: String) {
    if let Some(host) = app.try_state::<aisana_core::voice::host::Host>() {
        host.speak_answer(&text);
    }
}

/// T29.13b: the Screen help package of the settings page.
#[tauri::command]
pub fn voice_context_pack_status(app: AppHandle) -> Result<aisana_core::ai::service::VisionPack, String> {
    Ok(voice(&app)?.vision_pack())
}

/// Downloads the package; the answer comes when it is on the disk (the page asks for the percent meanwhile).
#[tauri::command]
pub async fn voice_context_pack_download(app: AppHandle) -> Result<aisana_core::ai::service::VisionPack, String> {
    let service = voice(&app)?;
    service.install_vision().await?;
    Ok(service.vision_pack())
}

#[tauri::command]
pub async fn voice_context_pack_remove(app: AppHandle) -> Result<aisana_core::ai::service::VisionPack, String> {
    let service = voice(&app)?;
    service.remove_vision().await?;
    Ok(service.vision_pack())
}

/// `voice.duckMusic` (T29.3).
#[tauri::command]
pub fn voice_duck_get(app: AppHandle) -> Result<bool, String> {
    Ok(agent(&app)?.voice_duck_enabled())
}

#[tauri::command]
pub fn voice_duck_set(app: AppHandle, enabled: bool) -> Result<bool, String> {
    agent(&app)?.set_voice_duck_enabled(enabled)
}

/// `voice.dictation.translateTo` (T62.5): `None` writes a dictation as it was said.
#[tauri::command]
pub fn voice_translate_get(app: AppHandle) -> Result<Option<String>, String> {
    Ok(agent(&app)?.voice_translate_to())
}

#[tauri::command]
pub fn voice_translate_set(app: AppHandle, to: Option<String>) -> Result<Option<String>, String> {
    agent(&app)?.set_voice_translate_to(to)
}

/// T62.F (DATA_MODEL.md 23): `voice.dictation.translateHotkey` as the window shows it: `"double_shift"`, a list of keys or `null`.
#[tauri::command]
pub fn voice_translate_hotkey_get(app: AppHandle) -> Result<aisana_core::model::TranslateHotkey, String> {
    Ok(agent(&app)?.voice_translate_hotkey())
}

#[tauri::command]
pub fn voice_translate_hotkey_set(app: AppHandle, hotkey: aisana_core::model::TranslateHotkey) -> Result<aisana_core::model::TranslateHotkey, String> {
    let saved = agent(&app)?.set_voice_translate_hotkey(hotkey)?;
    if let Some(host) = app.try_state::<aisana_core::voice::host::Host>() {
        host.apply_translate_hotkey();
    }
    Ok(saved)
}

/// M63: "show me once".
#[tauri::command]
pub async fn show_start(app: AppHandle) -> Result<serde_json::Value, String> {
    let agent = agent(&app)?.clone();
    tokio::task::spawn_blocking(move || agent.show_start()).await.map_err(|e| e.to_string())??;
    Ok(serde_json::json!({ "ok": true }))
}

#[tauri::command]
pub async fn show_stop(app: AppHandle, name: String) -> Result<serde_json::Value, String> {
    let agent = agent(&app)?.clone();
    let steps = tokio::task::spawn_blocking(move || agent.show_stop(&name)).await.map_err(|e| e.to_string())??;
    Ok(serde_json::json!({ "steps": steps }))
}

#[tauri::command]
pub fn show_save(app: AppHandle, name: String, steps: Vec<aisana_core::show::ShowStep>) -> Result<serde_json::Value, String> {
    let id = agent(&app)?.show_save(&name, &steps)?;
    Ok(serde_json::json!({ "sequenceId": id }))
}

#[tauri::command]
pub fn show_cancel(app: AppHandle) -> Result<serde_json::Value, String> {
    agent(&app)?.show_cancel();
    Ok(serde_json::json!({ "ok": true }))
}

#[tauri::command]
pub fn show_state_get(app: AppHandle) -> Result<aisana_core::show::ShowState, String> {
    Ok(agent(&app)?.show_state())
}

#[tauri::command]
pub fn show_pending(app: AppHandle) -> Result<Option<serde_json::Value>, String> {
    Ok(agent(&app)?.show_pending().map(|(name, steps)| serde_json::json!({ "name": name, "steps": steps })))
}

/// A tap on a hint chip of the island (T26.7): `translate`, `explain`, `reply` or `error`; the PC decides what it means.
#[tauri::command]
pub async fn voice_chip(app: AppHandle, command: String) -> Result<(), String> {
    let host = app.try_state::<aisana_core::voice::host::Host>().ok_or_else(|| "voice control did not start".to_string())?;
    host.chip(&command)
}

/// T53.7: a click on the answer field of the panel by the clock: the island shows the last answer whole.
#[tauri::command]
pub fn island_open_answer(app: AppHandle) {
    if let Some(shared) = app.try_state::<std::sync::Arc<crate::island::Shared>>() {
        shared.open_answer();
    }
}

/// The visible panel of the island (T26.4): the rest of its window lets clicks through. CSS pixels from the top-left of the window.
#[tauri::command]
pub fn island_rect(app: AppHandle, x: f64, y: f64, width: f64, height: f64) -> Result<(), String> {
    let finite = [x, y, width, height].iter().all(|v| v.is_finite());
    if !finite || width < 0.0 || height < 0.0 || width > 4000.0 || height > 4000.0 {
        return Err("bad rectangle".into());
    }
    if let Some(shared) = app.try_state::<std::sync::Arc<crate::island::Shared>>() {
        let rect = crate::island::Rect { x, y, width, height };
        shared.set_rect(rect);
        crate::island::fit(&app, rect);
    }
    Ok(())
}

/// `voice.notices.enabled` (T27.8).
#[tauri::command]
pub fn voice_notices_get(app: AppHandle) -> Result<bool, String> {
    Ok(agent(&app)?.voice_notices_enabled())
}

#[tauri::command]
pub fn voice_notices_set(app: AppHandle, enabled: bool) -> Result<bool, String> {
    agent(&app)?.set_voice_notices_enabled(enabled)
}

/// A button of the guide card in the island (T27.5): `next`, `back`, `stop`, `done`.
#[tauri::command]
pub fn guide_control(app: AppHandle, kind: String) -> Result<(), String> {
    use aisana_core::voice::tools::GuideCtl;
    let kind = match kind.as_str() {
        "next" => GuideCtl::Next,
        "back" => GuideCtl::Back,
        "stop" => GuideCtl::Stop,
        "done" => GuideCtl::Done,
        _ => return Err("unknown guide control".into()),
    };
    let host = app.try_state::<aisana_core::voice::host::Host>().ok_or_else(|| "voice control did not start".to_string())?;
    host.screen().ok_or_else(|| "The screen help is not ready".to_string())?.control(kind).map(|_| ())
}

/// The saved guides (T27.6): the files of `%APPDATA%/Aisana/guides`.
#[tauri::command]
pub fn guides_list(app: AppHandle) -> Result<Vec<aisana_core::voice::guides::Recipe>, String> {
    Ok(aisana_core::voice::guides::Guides::new(agent(&app)?.config_dir()).list())
}

#[tauri::command]
pub fn guides_rename(app: AppHandle, id: String, goal: String) -> Result<(), String> {
    aisana_core::voice::guides::Guides::new(agent(&app)?.config_dir()).rename(&id, &goal)
}

#[tauri::command]
pub fn guides_delete(app: AppHandle, id: String) -> Result<(), String> {
    aisana_core::voice::guides::Guides::new(agent(&app)?.config_dir()).delete(&id)
}

/// The work modes (T27.10): `%APPDATA%/Aisana/modes.json`.
#[tauri::command]
pub fn modes_list(app: AppHandle) -> Result<Vec<aisana_core::voice::modes::Mode>, String> {
    Ok(aisana_core::voice::modes::load(agent(&app)?.config_dir()))
}

#[tauri::command]
pub fn modes_save(app: AppHandle, mode: aisana_core::voice::modes::Mode, original_name: Option<String>) -> Result<(), String> {
    aisana_core::voice::modes::put(agent(&app)?.config_dir(), mode, original_name.as_deref())
}

#[tauri::command]
pub fn modes_delete(app: AppHandle, name: String) -> Result<(), String> {
    aisana_core::voice::modes::delete(agent(&app)?.config_dir(), &name)
}

/// The model of the assistant (T27.7): light, standard or the extended 9B one. One model at a time; the server restarts.
#[tauri::command]
pub fn voice_set_model_tier(app: AppHandle, model: aisana_core::ai::service::ModelChoice) -> Result<aisana_core::ai::service::ModelChoice, String> {
    let service = app.try_state::<aisana_core::ai::service::VoiceService>().ok_or_else(|| "voice control did not start".to_string())?;
    service.set(aisana_core::ai::service::VoiceSetArgs { model: Some(model), ..Default::default() })?;
    Ok(model)
}

/// A media button of the island (T26.F.10): `prev`, `play_pause`, `next`, `mute`. The same operations as the deck buttons; any other
/// name is refused.
#[tauri::command]
pub async fn media_control(app: AppHandle, kind: String) -> Result<(), String> {
    let op = aisana_core::island::media_op(&kind).ok_or_else(|| "unknown media button".to_string())?;
    let runner = agent(&app)?.runner().clone();
    let action = aisana_core::model::Action::Media { name: "island".into(), toggle_var: None, op };
    tokio::task::spawn_blocking(move || runner.run("island", &action)).await.map_err(|e| format!("The action did not finish: {e}"))??;
    Ok(())
}

/// T35.7: the track bar of the island moves the current media session to this second (kept within the track). A command of
/// the window of the PC only: no message of a phone leads here. `false`: the player did not take it.
#[tauri::command]
pub async fn island_media_seek(position_sec: u32) -> Result<bool, String> {
    let outcome = tokio::task::spawn_blocking(move || aisana_core::media_control::seek(u64::from(position_sec))).await.map_err(|e| format!("The action did not finish: {e}"))?;
    Ok(outcome == aisana_core::media_control::SessionOutcome::Done)
}

/// A button under the shown answer (T26.3): `copy`, `insert`, `speak`, `again`, `lang:<code>`. The window only names the action;
/// what it does is decided by the PC, and a name outside this list is refused.
#[tauri::command]
pub async fn voice_action(app: AppHandle, kind: String) -> Result<(), String> {
    let host = app.try_state::<aisana_core::voice::host::Host>().ok_or_else(|| "voice control did not start".to_string())?;
    host.action(&kind)
}

/// The click on the stop button (or the pill) while it listens: the recording ends and the command runs (DATA_MODEL.md 12.6a).
#[tauri::command]
pub async fn voice_stop(app: AppHandle) -> Result<(), String> {
    let host = app.try_state::<aisana_core::voice::host::Host>().ok_or_else(|| "voice control did not start".to_string())?;
    host.stop();
    Ok(())
}
