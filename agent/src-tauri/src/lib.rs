mod commands;
mod highlight;
mod island;
mod mini;
mod pagewatch;
mod tray;
mod voice;

use std::sync::Arc;

use aisana_core::actions::WindowsRunner;
use aisana_core::{Agent, AgentOptions};
use tauri::path::BaseDirectory;
use tauri::{AppHandle, Emitter, Manager, WindowEvent};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};

/// Makes the OS autostart entry match `config.autostart` (only touches it when they differ).
pub fn sync_autostart(app: &AppHandle, wanted: bool) {
    // A test copy never changes the autostart of the installed agent (the same entry of Windows).
    if std::env::var_os("AISANA_CONFIG_DIR").is_some() {
        return;
    }
    let manager = app.autolaunch();
    let enabled = manager.is_enabled().unwrap_or(false);
    let result = if wanted && !enabled {
        manager.enable()
    } else if !wanted && enabled {
        manager.disable()
    } else {
        Ok(())
    };
    if let Err(e) = result {
        tracing::warn!("cannot update the autostart entry: {e}");
    }
}

fn keep_wallpaper(app: &tauri::AppHandle, agent: &Agent) {
    let config = agent.config_dir().to_path_buf();
    let client = app.path().resolve("client", BaseDirectory::Resource).ok().filter(|p| p.exists());
    let bundled = aisana_core::wallpapers::bundled(client.as_deref());
    let chosen = serde_json::to_value(agent.layout().display).ok().and_then(|v| v.get("wallpaper")?.as_str().map(str::to_string));
    tauri::async_runtime::spawn(async move {
        let mut old = vec![aisana_core::wallpapers::store(&config).join("old")];
        old.extend(client.map(|c| c.join("assets")));
        let (dir, inside) = (config.clone(), bundled.clone());
        let _ = tauri::async_runtime::spawn_blocking(move || aisana_core::wallpapers::adopt(&dir, inside.as_deref(), &old)).await;
        // The old names of the gradients are shown as the photographs that replaced them.
        let id = chosen.map(|c| match c.as_str() {
            "aurora" => "interior".to_string(),
            "sunset" => "morning".to_string(),
            "ocean" => "water".to_string(),
            "graphite" => "linen".to_string(),
            _ => c,
        });
        if let Some(id) = id.filter(|id| !aisana_core::wallpapers::ready(&config, bundled.as_deref(), id)) {
            if let Err(e) = aisana_core::wallpapers::fetch(&config, bundled.as_deref(), &id).await {
                tracing::warn!("the wallpaper {id} is not here yet: {e}");
            }
        }
    });
}

pub fn run() {
    // T70.0a: before anything reads a variable.
    let old_env = aisana_core::paths::adopt_old_env();
    // T32.1: the same executable is the worker of the wake word; it has no window and no agent.
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(worker) = aisana_core::voice::wake_engine::WorkerArgs::parse(&args) {
        std::process::exit(aisana_core::voice::wake_engine::run_worker(&worker));
    }
    // M47 (T47.2): and the one that tries the thresholds of the wake word on the recordings of a voice training.
    if let Some(score) = aisana_core::voice::wake_engine::ScoreArgs::parse(&args) {
        std::process::exit(aisana_core::voice::wake_engine::run_score(&score));
    }
    // T33.1: the same executable is the process of the neural voice.
    if let Some(voice) = aisana_core::voice::piper_engine::VoiceFiles::parse(&args) {
        std::process::exit(aisana_core::voice::piper_engine::run_worker(&voice));
    }
    // T56.3: and the recognition of ru and kk.
    if let Some(stt) = aisana_core::voice::stt_engine::WorkerArgs::parse(&args) {
        std::process::exit(aisana_core::voice::stt_engine::run_worker(&stt));
    }
    // T64.5: and the Kazakh commands of Vosk.
    if let Some(vosk) = aisana_core::voice::vosk_engine::WorkerArgs::parse(&args) {
        std::process::exit(aisana_core::voice::vosk_engine::run_worker(&vosk));
    }
    // T70.0b: the folders of the old name move here, before any data file is opened.
    let moved = aisana_core::migrate::run(std::env::var_os("AISANA_CONFIG_DIR").map(Into::into));
    aisana_core::logging::init_file_logging(&aisana_core::paths::config_dir(None));
    aisana_core::migrate::log(&moved);
    aisana_core::paths::log_old_env(&old_env);

    let mut builder = tauri::Builder::default();
    // Registered first: a second launch just brings the first window forward. A test copy (`AISANA_CONFIG_DIR` set, a separate
    // configuration folder) does not take part, so that it can run next to the installed agent without taking its place.
    if std::env::var_os("AISANA_CONFIG_DIR").is_none() {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| tray::show_settings(app)));
    }
    builder
        .plugin(tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, Some(vec!["--minimized"])))
        .plugin(tauri_plugin_dialog::init())
        // One-click update of the agent (T20.3): the plugin verifies the minisign signature against `plugins.updater.pubkey`.
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .plugin(pagewatch::plugin())
        .manage(tray::WindowOpening::default())
        .manage(commands::ReportDraft::default())
        .manage(Arc::new(mini::Mini::default()))
        .on_window_event(|window, event| {
            // Closing the window destroys it (its WebView2 processes go with it); the app lives in the tray until "Quit".
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                // M47 (T47.2): closing the settings window cancels a voice training.
                if window.label() == "settings" {
                    if let Some(host) = window.app_handle().try_state::<aisana_core::voice::host::Host>() {
                        host.train_cancel_any();
                    }
                }
                let _ = window.destroy();
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_status,
            commands::window_first_frame,
            commands::get_config,
            commands::save_config,
            commands::restart_server,
            commands::ai_remove_rule,
            commands::diagnose_connection,
            commands::fix_firewall,
            commands::regenerate_api_token,
            commands::get_actions,
            commands::save_actions,
            commands::get_layout,
            commands::save_layout,
            commands::test_action,
            commands::start_pairing,
            commands::cancel_pairing,
            commands::list_devices,
            commands::revoke_device,
            commands::set_can_approve,
            commands::send_test_notification,
            commands::get_update_status,
            commands::check_updates,
            commands::apk_qr,
            commands::open_release,
            commands::search_place,
            commands::obs_status,
            commands::set_obs_password,
            commands::set_mail_password,
            commands::mail_check_now,
            commands::mail_test,
            commands::mail_status,
            commands::lists_get,
            commands::reminders_get,
            commands::automations_get,
            commands::automation_upsert,
            commands::automation_delete,
            commands::automation_run_now,
            commands::automation_options,
            commands::reminder_upsert,
            commands::reminder_delete,
            commands::list_upsert,
            commands::list_delete,
            commands::memory_get,
            commands::memory_update,
            commands::memory_delete,
            commands::memory_clear,
            commands::voice_dictation_get,
            commands::voice_dictation_set,
            commands::lyrics_get,
            commands::lyrics_set,
        commands::lyrics_overlay_set,
            commands::windows_notifications_status,
            commands::network_status,
            commands::cc_status,
            commands::cc_install,
            commands::cc_uninstall,
            commands::twitch_status,
            commands::twitch_login_start,
            commands::twitch_logout,
            commands::youtube_status,
            commands::youtube_login_start,
            commands::youtube_logout,
            commands::set_youtube_secret,
            commands::refresh_weather,
            commands::open_config_dir,
            commands::open_logs_dir,
            commands::take_file_notices,
            commands::open_sound_settings,
            commands::icon_from_program,
            commands::icon_from_image,
            commands::get_icon_preview,
            commands::icon_from_svg,
            commands::is_first_run,
            commands::list_installed_apps,
            commands::describe_program,
            commands::refresh_program_icons,
            commands::count_lowres_icons,
            commands::wallpaper_get,
            commands::wallpaper_fetch,
            commands::list_window_apps,
            commands::list_window_apps_named,
            commands::get_templates,
            commands::add_template,
            commands::voice_status,
            commands::voice_enable,
            commands::tray_state,
            commands::tray_press,
            commands::tray_volume,
            commands::tray_mute,
            commands::tray_open_settings,
            commands::tray_favorites_get,
            commands::tray_favorites_set,
            commands::calendar_get,
            commands::calendar_set,
            commands::calendar_refresh,
            commands::wake_get,
            commands::wake_set,
            commands::wake_test,
            commands::voice_cancel,
            commands::voice_smart_download,
            commands::voice_smart_pause,
            commands::voice_listen,
            commands::island_open_answer,
            commands::voice_remove,
            commands::voice_speech_delete,
            commands::voice_redownload,
            commands::voice_self_check,
            commands::voice_recent,
            commands::voice_text,
            commands::task_answer,
            commands::voice_listen_stop,
            commands::tasks_recent,
            commands::task_stop,
            commands::task_refine,
            commands::island_keyboard,
            commands::island_smart_done,
            commands::text_tool_get,
            commands::text_tool_open,
            commands::text_tool_run,
            commands::text_tool_stop,
            commands::text_tool_close,
            commands::text_tool_copy,
            commands::text_tool_replace,
            commands::smart_get,
            commands::smart_set,
            commands::smart_consent,
            commands::smart_sign_in,
            commands::smart_sign_in_cancel,
            commands::smart_sign_out,
            commands::assist_get,
            commands::assist_set,
            commands::mcp_info,
            commands::mcp_set,
            commands::mcp_command,
            commands::mcp_reset,
            commands::voice_commands,
            commands::voice_unheard,
            commands::voice_teach,
            commands::voice_phrases_info,
            commands::voice_phrases_open,
            commands::voice_phrases_clear,
            commands::voice_train_status,
            commands::voice_train_start,
            commands::voice_train_record,
            commands::voice_train_finish,
            commands::voice_train_cancel,
            commands::face_get,
            commands::preview_problem_report,
            commands::save_problem_report,
            commands::backup_export,
            commands::backup_preview,
            commands::backup_apply,
            commands::voice_set,
            commands::reply_voice_get,
            commands::reply_voice_set_engine,
            commands::reply_voice_set_timbre,
            commands::reply_voice_set_english,
            commands::reply_voice_select,
            commands::reply_voice_download,
            commands::reply_voice_preview,
            commands::reply_voice_remove,
            commands::voice_confirm,
            commands::voice_choose,
            commands::voice_timers_get,
            commands::voice_timer_change,
            commands::voice_stop,
            commands::voice_action,
            commands::island_rect,
            commands::island_media_seek,
            commands::island_lyrics_mode,
            commands::media_control,
            commands::voice_notices_get,
            commands::voice_notices_set,
            commands::guide_control,
            commands::guides_list,
            commands::guides_rename,
            commands::guides_delete,
            commands::modes_list,
            commands::modes_save,
            commands::modes_delete,
            commands::voice_set_model_tier,
            commands::voice_context_get,
            commands::voice_context_set,
            commands::island_config_get,
            commands::island_config_set,
            commands::voice_speak_reply,
            commands::voice_context_pack_status,
            commands::voice_context_pack_download,
            commands::voice_context_pack_remove,
            commands::voice_duck_get,
            commands::voice_duck_set,
            commands::voice_translate_get,
            commands::voice_translate_set,
            commands::voice_translate_hotkey_get,
            commands::voice_translate_hotkey_set,
            commands::show_start,
            commands::show_stop,
            commands::show_save,
            commands::show_cancel,
            commands::show_state_get,
            commands::show_pending,
            commands::voice_chip,
            commands::ha_get,
            commands::ha_set_config,
            commands::ha_test,
            commands::memory_close,
            commands::notes_list,
            commands::notes_delete,
            commands::notes_open_folder,
            commands::notes_stop,
            commands::notes_keep_audio_get,
            commands::notes_keep_audio_set,
        ])
        .setup(|app| {
            // T78.16: a press on "the windows have closed" asks for the window also in a copy started minimized.
            let asked_for_window = std::env::var_os(tray::OPEN_WINDOW).is_some();
            std::env::remove_var(tray::OPEN_WINDOW);
            let minimized = std::env::args().any(|a| a == "--minimized") && !asked_for_window;
            let first_run = !aisana_core::paths::config_dir(None).join("config.json").exists();

            // The bundled web client; without it the server still runs and `/` answers "client not bundled".
            let client_dist = app.path().resolve("client", BaseDirectory::Resource).ok().filter(|p| p.exists());
            let opts = AgentOptions {
        bind_override: None,
                config_dir: None,
                client_dist,
                port_override: None,
                runner: Arc::new(WindowsRunner::new()),
                fixed_pair_code: None,
            };
            // A failed start must not kill the app: the window opens and the problem is shown there.
            match tauri::async_runtime::block_on(Agent::start(opts)) {
                Ok(agent) => {
                    // T77.8: a busy config.json leaves the autostart entry alone until the file has been read.
                    let mut autostart_unread = agent.autostart_wanted().is_none();
                    if let Some(wanted) = agent.autostart_wanted() {
                        sync_autostart(app.handle(), wanted);
                    }
                    // T72.9: the starting actions are named in the language of the interface on the very first start.
                    agent.localize_first_run_actions(aisana_core::tray_text::agent_language(agent.layout().display.language.as_deref()));

                    // Forward every status change to the window as `aisana://status-changed`.
                    let handle = app.handle().clone();
                    let mut status = agent.subscribe_status();
                    let watched = agent.clone();
                    tauri::async_runtime::spawn(async move {
                        while status.changed().await.is_ok() {
                            let snapshot = status.borrow_and_update().clone();
                            let _ = handle.emit("aisana://status-changed", snapshot);
                            if let (true, Some(wanted)) = (autostart_unread, watched.autostart_wanted()) {
                                autostart_unread = false;
                                sync_autostart(&handle, wanted);
                            }
                        }
                    });

                    // M63: `show_state` to the window while "show me once" records or waits.
                    let handle = app.handle().clone();
                    let watched = agent.clone();
                    tauri::async_runtime::spawn(async move {
                        let mut last = watched.show_state();
                        loop {
                            tokio::time::sleep(std::time::Duration::from_millis(500)).await;
                            let now = watched.show_state();
                            if now != last {
                                let _ = handle.emit("show_state", now);
                                last = now;
                            }
                        }
                    });

                    // T63.1: windows of a layout that were not found are said on the island.
                    let handle = app.handle().clone();
                    let watched = agent.clone();
                    tauri::async_runtime::spawn(async move {
                        let mut last = watched.layout_missing().0;
                        loop {
                            tokio::time::sleep(std::time::Duration::from_millis(300)).await;
                            let (counter, missing) = watched.layout_missing();
                            if counter != last {
                                last = counter;
                                island::on_notice(&handle, aisana_core::island::windows_missing_payload(missing));
                            }
                        }
                    });

                    // The daily check for a newer release; its answer goes to the window and to the tray.
                    let handle = app.handle().clone();
                    let mut updates = agent.subscribe_updates();
                    tauri::async_runtime::spawn(async move {
                        while updates.changed().await.is_ok() {
                            let snapshot = updates.borrow_and_update().clone();
                            let _ = handle.emit("aisana://update-changed", snapshot.clone());
                            tray::show_update(&handle, snapshot.available.as_ref().map(|a| a.version.as_str()));
                        }
                    });
                    agent.start_update_loop();
                    voice::setup(app.handle(), &agent);
                    island::setup(app.handle(), &agent);
                    let highlighter = highlight::setup(app.handle());
                    if let Some(host) = app.try_state::<aisana_core::voice::host::Host>() {
                        host.attach_screen(highlighter, std::sync::Arc::new(highlight::GuideEmitter(app.handle().clone())), Vec::new());
                        // T72.6: "only show" or the list "Do not touch" changed (by the window or by voice).
                        let window = app.handle().clone();
                        host.on_assist_changed(std::sync::Arc::new(move |info| {
                            let _ = tauri::Emitter::emit(&window, "assist_changed", info);
                        }));
                        host.start_notices();
                        // T29.6: a button that asks for something is finished in the settings window.
                        let handle = app.handle().clone();
                        host.attach_settings(std::sync::Arc::new(move |target: &str| {
                            let (app, target) = (handle.clone(), target.to_string());
                            let _ = handle.run_on_main_thread(move || tray::show_settings_at(&app, &target));
                        }));
                    }

                    // T73.1: the state of the MCP server.
                    let window = app.handle().clone();
                    agent.mcp().on_change(std::sync::Arc::new(move |info| {
                        let _ = tauri::Emitter::emit(&window, "mcp_changed", info);
                    }));

                    // T75.5: an open "Schedules" tab follows what voice or a run changes.
                    let (mut schedules, window) = (agent.automations().subscribe(), app.handle().clone());
                    tauri::async_runtime::spawn(async move {
                        while schedules.changed().await.is_ok() {
                            let _ = tauri::Emitter::emit(&window, "automations_changed", ());
                        }
                    });

                    // T74.1: the wallpaper chosen before the update stays: from the old files, else downloaded.
                    keep_wallpaper(app.handle(), &agent);

                    app.manage(agent);
                }
                Err(e) => tracing::error!("agent did not start: {e}"),
            }

            tray::setup(app.handle())?;

            // For checks of a test copy only (as `AISANA_ISLAND_THEME`): opens the mini panel without a click on the tray.
            if std::env::var_os("AISANA_CONFIG_DIR").is_some() && std::env::var_os("AISANA_OPEN_TRAY").is_some() {
                let handle = app.handle().clone();
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_secs(4));
                    if let Ok(Some(monitor)) = handle.primary_monitor() {
                        let size = monitor.size();
                        mini::toggle(&handle, tauri::PhysicalPosition::new(f64::from(size.width) - 20.0, f64::from(size.height) - 10.0));
                    }
                });
            }

            // For checks of a test copy only: leaves as "Quit" of the tray does, after so many seconds (T37.5; the menu of the
            // tray cannot be pressed by a script).
            if std::env::var_os("AISANA_CONFIG_DIR").is_some() {
                if let Some(seconds) = std::env::var("AISANA_QUIT_AFTER_SEC").ok().and_then(|s| s.parse::<u64>().ok()) {
                    let handle = app.handle().clone();
                    std::thread::spawn(move || {
                        std::thread::sleep(std::time::Duration::from_secs(seconds));
                        tracing::info!("quit asked by AISANA_QUIT_AFTER_SEC");
                        let target = handle.clone();
                        let _ = handle.run_on_main_thread(move || tray::quit(&target));
                    });
                }
            }

            // For checks of a test copy only (T38.4): the file `test-press` in its folder presses the voice hotkey once.
            if std::env::var_os("AISANA_TEST_PRESS").is_some() {
                if let Some(file) = std::env::var_os("AISANA_CONFIG_DIR").map(|d| std::path::PathBuf::from(d).join("test-press")) {
                    let handle = app.handle().clone();
                    std::thread::spawn(move || loop {
                        std::thread::sleep(std::time::Duration::from_millis(200));
                        if std::fs::remove_file(&file).is_ok() {
                            if let Some(host) = handle.try_state::<aisana_core::voice::host::Host>() {
                                host.press();
                            }
                        }
                    });
                }
            }

            // `--minimized` keeps the window hidden, except on the very first run.
            if !minimized || first_run {
                tray::show_settings(app.handle());
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building Aisana")
        .run(|app, event| {
            match event {
                // The last window going away must not end the app: it lives in the tray (`code` is set only by `exit`).
                tauri::RunEvent::ExitRequested { api, code, .. } => {
                    if code.is_none() {
                        api.prevent_exit();
                    }
                }
                // T29.3: sounds that were turned down come back before the process is gone.
                tauri::RunEvent::Exit => {
                    if let Some(host) = app.try_state::<aisana_core::voice::host::Host>() {
                        host.quit();
                    }
                }
                _ => {}
            }
        });
}
