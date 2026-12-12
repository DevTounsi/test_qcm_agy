mod qcm_core;

use qcm_core::{
    ask_agy_image, ask_agy_text, capture_fullscreen, check_and_install_update,
    clipboard_sequence_number, default_catalogue, find_agy, find_family_and_effort,
    list_agy_models, load_config, open_agy_login, read_clipboard_content, save_config, AppConfig,
    Catalogue, ClipboardContent, UpdateResult, APP_VERSION,
};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, State};

enum TaskPayload {
    Text(String),
    Image(PathBuf),
}

struct TaskItem {
    idx: usize,
    payload: TaskPayload,
}

#[derive(Clone, Serialize)]
struct StatusEvent {
    busy: bool,
    queued: usize,
}

#[derive(Clone, Serialize)]
struct ResultEvent {
    idx: usize,
    answer: String,
    duration: f64,
    is_error: bool,
}

#[derive(Clone, Serialize)]
struct CatalogueEvent {
    catalogue: Catalogue,
    family: String,
    effort: String,
}

#[derive(Clone, Serialize)]
struct SettingsPayload {
    family: String,
    effort: String,
    model: String,
    clipboard_watch: bool,
    text_theme: String,
    ephemeral: bool,
}

#[derive(Serialize)]
struct InitialState {
    catalogue: Catalogue,
    family: String,
    effort: String,
    model: String,
    clipboard_watch: bool,
    text_theme: String,
    ephemeral: bool,
    agy_installed: bool,
    version: String,
}

#[derive(Serialize)]
struct AccountResponse {
    ok: bool,
    message: String,
}

struct AppState {
    catalogue: Mutex<Catalogue>,
    model: Mutex<String>,
    effort: Mutex<String>,
    clipboard_watch: AtomicBool,
    text_theme: Mutex<String>,
    ephemeral: AtomicBool,
    overlay_visible: AtomicBool,
    busy: AtomicBool,
    queued: AtomicUsize,
    counter: AtomicUsize,
    last_seq: AtomicU32,
    capturing: AtomicBool,
    tx: mpsc::Sender<TaskItem>,
}

impl AppState {
    fn emit_status(&self, app: &AppHandle) {
        let payload = StatusEvent {
            busy: self.busy.load(Ordering::Relaxed) || self.capturing.load(Ordering::Relaxed),
            queued: self.queued.load(Ordering::Relaxed),
        };
        let _ = app.emit("qcm:status", payload);
    }

    fn persist_config(&self) {
        let cfg = AppConfig {
            model: self.model.lock().unwrap().clone(),
            effort: self.effort.lock().unwrap().clone(),
            clipboard_watch: self.clipboard_watch.load(Ordering::Relaxed),
            text_theme: self.text_theme.lock().unwrap().clone(),
            ephemeral: self.ephemeral.load(Ordering::Relaxed),
        };
        save_config(&cfg);
    }

    fn current_settings(&self) -> SettingsPayload {
        let cat = self.catalogue.lock().unwrap();
        let model = self.model.lock().unwrap().clone();
        let (family, effort) = find_family_and_effort(&cat, &model);
        drop(cat);
        SettingsPayload {
            family,
            effort,
            model,
            clipboard_watch: self.clipboard_watch.load(Ordering::Relaxed),
            text_theme: self.text_theme.lock().unwrap().clone(),
            ephemeral: self.ephemeral.load(Ordering::Relaxed),
        }
    }

    fn emit_settings(&self, app: &AppHandle) {
        let _ = app.emit("qcm:settings-updated", self.current_settings());
    }

    fn enqueue(&self, app: &AppHandle, payload: TaskPayload) {
        let idx = self.counter.fetch_add(1, Ordering::Relaxed) + 1;
        self.queued.fetch_add(1, Ordering::Relaxed);
        self.emit_status(app);
        let _ = self.tx.send(TaskItem { idx, payload });
    }

    fn process_current_clipboard(&self, app: &AppHandle) -> bool {
        match read_clipboard_content() {
            ClipboardContent::Locked => false,
            ClipboardContent::Empty => true,
            ClipboardContent::Text(txt) => {
                self.enqueue(app, TaskPayload::Text(txt));
                true
            }
            ClipboardContent::ImagePath(path) => {
                self.enqueue(app, TaskPayload::Image(path));
                true
            }
        }
    }
}

fn show_settings_window(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("settings") {
        let _ = win.show();
        let _ = win.unminimize();
        let _ = win.set_focus();
    }
}

fn toggle_settings_window(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("settings") {
        if win.is_visible().unwrap_or(false) {
            let _ = win.hide();
        } else {
            let _ = win.show();
            let _ = win.unminimize();
            let _ = win.set_focus();
        }
    }
}

#[tauri::command]
fn get_initial_state(state: State<'_, Arc<AppState>>) -> InitialState {
    let cat = state.catalogue.lock().unwrap().clone();
    let model_id = state.model.lock().unwrap().clone();
    let (family, effort) = find_family_and_effort(&cat, &model_id);
    InitialState {
        catalogue: cat,
        family,
        effort,
        model: model_id,
        clipboard_watch: state.clipboard_watch.load(Ordering::Relaxed),
        text_theme: state.text_theme.lock().unwrap().clone(),
        ephemeral: state.ephemeral.load(Ordering::Relaxed),
        agy_installed: find_agy().is_some(),
        version: APP_VERSION.to_string(),
    }
}

#[tauri::command]
fn close_app(app: AppHandle) {
    app.exit(0);
}

#[tauri::command]
fn open_settings(app: AppHandle) {
    show_settings_window(&app);
}

#[tauri::command]
fn close_settings(app: AppHandle) {
    if let Some(win) = app.get_webview_window("settings") {
        let _ = win.hide();
    }
}

#[tauri::command]
fn set_overlay_size(app: AppHandle, width: f64, height: f64) {
    if let Some(win) = app.get_webview_window("main") {
        let w = width.clamp(36.0, 420.0);
        let h = height.clamp(36.0, 260.0);
        let _ = win.set_size(tauri::Size::Logical(tauri::LogicalSize::new(w, h)));
    }
}

#[tauri::command]
fn save_settings(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    family: String,
    effort: String,
    clipboard_watch: bool,
    text_theme: String,
    ephemeral: bool,
) -> SettingsPayload {
    {
        let cat = state.catalogue.lock().unwrap();
        if let Some(efforts) = cat.get(&family) {
            let chosen_effort = if efforts.contains_key(&effort) {
                effort
            } else if efforts.contains_key("Low") {
                "Low".to_string()
            } else if efforts.contains_key("Medium") {
                "Medium".to_string()
            } else {
                efforts.keys().next().cloned().unwrap_or(effort)
            };
            if let Some(model_id) = efforts.get(&chosen_effort) {
                *state.model.lock().unwrap() = model_id.clone();
                *state.effort.lock().unwrap() = chosen_effort;
            }
        }
    }

    let prev_watch = state.clipboard_watch.swap(clipboard_watch, Ordering::Relaxed);
    if clipboard_watch && !prev_watch {
        state
            .last_seq
            .store(clipboard_sequence_number(), Ordering::Relaxed);
    }

    let clean_theme = if text_theme == "light" {
        "light".to_string()
    } else {
        "dark".to_string()
    };
    *state.text_theme.lock().unwrap() = clean_theme;
    state.ephemeral.store(ephemeral, Ordering::Relaxed);

    state.persist_config();
    state.emit_settings(&app);
    state.current_settings()
}

#[tauri::command]
async fn check_update(app: AppHandle) -> UpdateResult {
    let res = tauri::async_runtime::spawn_blocking(check_and_install_update)
        .await
        .unwrap_or(UpdateResult {
            ok: false,
            updated: false,
            message: "Erreur interne lors de la vérification.".to_string(),
        });

    if res.updated {
        let app_clone = app.clone();
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(450));
            app_clone.exit(0);
        });
    }
    res
}

#[tauri::command]
fn open_account() -> AccountResponse {
    let (ok, message) = open_agy_login();
    AccountResponse { ok, message }
}

#[tauri::command]
fn capture_screen(app: AppHandle, state: State<'_, Arc<AppState>>) {
    if state.capturing.swap(true, Ordering::SeqCst) {
        return;
    }
    state.emit_status(&app);

    let state_arc = Arc::clone(&state);
    thread::spawn(move || {
        let settings_was_visible = app
            .get_webview_window("settings")
            .map(|w| w.is_visible().unwrap_or(false))
            .unwrap_or(false);

        if let Some(win) = app.get_webview_window("main") {
            let _ = win.hide();
        }
        if settings_was_visible {
            if let Some(win) = app.get_webview_window("settings") {
                let _ = win.hide();
            }
        }

        thread::sleep(Duration::from_millis(220));
        let captured = capture_fullscreen();

        if state_arc.overlay_visible.load(Ordering::Relaxed) {
            if let Some(win) = app.get_webview_window("main") {
                let _ = win.show();
                let _ = win.set_always_on_top(true);
            }
        }
        if settings_was_visible {
            if let Some(win) = app.get_webview_window("settings") {
                let _ = win.show();
            }
        }

        state_arc.capturing.store(false, Ordering::SeqCst);

        match captured {
            Some(path) => state_arc.enqueue(&app, TaskPayload::Image(path)),
            None => {
                state_arc.emit_status(&app);
                let _ = app.emit(
                    "qcm:result",
                    ResultEvent {
                        idx: 0,
                        answer: "Erreur capture".to_string(),
                        duration: 0.0,
                        is_error: true,
                    },
                );
            }
        }
    });
}

#[cfg(windows)]
fn start_global_hotkeys(app: AppHandle, state: Arc<AppState>) {
    use std::ptr::null_mut;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        RegisterHotKey, UnregisterHotKey, MOD_CONTROL, MOD_NOREPEAT,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetMessageW, MSG, WM_HOTKEY};

    const HOTKEY_TOGGLE: i32 = 1; // Ctrl + W (afficher / masquer le rond)
    const HOTKEY_CONFIG: i32 = 2; // Ctrl + M (configuration quand le rond est sur l'écran)
    const VK_W: u32 = 0x57;
    const VK_M: u32 = 0x4D;

    thread::spawn(move || unsafe {
        let _ = RegisterHotKey(
            null_mut(),
            HOTKEY_TOGGLE,
            MOD_CONTROL | MOD_NOREPEAT,
            VK_W,
        );

        let mut config_registered = false;
        if state.overlay_visible.load(Ordering::Relaxed) {
            config_registered =
                RegisterHotKey(null_mut(), HOTKEY_CONFIG, MOD_CONTROL | MOD_NOREPEAT, VK_M) != 0;
        }

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            if msg.message == WM_HOTKEY {
                match msg.wParam as i32 {
                    HOTKEY_TOGGLE => {
                        let now_visible = !state.overlay_visible.load(Ordering::Relaxed);
                        state.overlay_visible.store(now_visible, Ordering::Relaxed);

                        if now_visible {
                            if let Some(win) = app.get_webview_window("main") {
                                let _ = win.show();
                                let _ = win.set_always_on_top(true);
                            }
                            if !config_registered {
                                config_registered = RegisterHotKey(
                                    null_mut(),
                                    HOTKEY_CONFIG,
                                    MOD_CONTROL | MOD_NOREPEAT,
                                    VK_M,
                                ) != 0;
                            }
                        } else {
                            if let Some(win) = app.get_webview_window("main") {
                                let _ = win.hide();
                            }
                            if let Some(win) = app.get_webview_window("settings") {
                                let _ = win.hide();
                            }
                            if config_registered {
                                let _ = UnregisterHotKey(null_mut(), HOTKEY_CONFIG);
                                config_registered = false;
                            }
                        }
                    }
                    HOTKEY_CONFIG => {
                        if state.overlay_visible.load(Ordering::Relaxed) {
                            toggle_settings_window(&app);
                        }
                    }
                    _ => {}
                }
            }
        }

        let _ = UnregisterHotKey(null_mut(), HOTKEY_TOGGLE);
        if config_registered {
            let _ = UnregisterHotKey(null_mut(), HOTKEY_CONFIG);
        }
    });
}

#[cfg(not(windows))]
fn start_global_hotkeys(_app: AppHandle, _state: Arc<AppState>) {}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let cfg = load_config();
    let cat = default_catalogue();
    let (fam, eff) = find_family_and_effort(&cat, &cfg.model);
    let initial_model = cat
        .get(&fam)
        .and_then(|m| m.get(&eff))
        .cloned()
        .unwrap_or(cfg.model);

    let (tx, rx) = mpsc::channel::<TaskItem>();
    let state = Arc::new(AppState {
        catalogue: Mutex::new(cat),
        model: Mutex::new(initial_model),
        effort: Mutex::new(eff),
        clipboard_watch: AtomicBool::new(cfg.clipboard_watch),
        text_theme: Mutex::new(cfg.text_theme),
        ephemeral: AtomicBool::new(cfg.ephemeral),
        overlay_visible: AtomicBool::new(true),
        busy: AtomicBool::new(false),
        queued: AtomicUsize::new(0),
        counter: AtomicUsize::new(0),
        last_seq: AtomicU32::new(clipboard_sequence_number()),
        capturing: AtomicBool::new(false),
        tx,
    });

    let state_setup = Arc::clone(&state);

    tauri::Builder::default()
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            get_initial_state,
            close_app,
            open_settings,
            close_settings,
            set_overlay_size,
            save_settings,
            check_update,
            open_account,
            capture_screen
        ])
        .setup(move |app| {
            // Fermer la fenêtre de configuration la masque au lieu de la détruire
            if let Some(settings_win) = app.get_webview_window("settings") {
                let win_clone = settings_win.clone();
                settings_win.on_window_event(move |event| {
                    if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                        api.prevent_close();
                        let _ = win_clone.hide();
                    }
                });
            }

            // Raccourcis globaux Windows : Alt+Espace (afficher/masquer) et Ctrl+M (configuration)
            start_global_hotkeys(app.handle().clone(), Arc::clone(&state_setup));

            // Worker agy
            let app_worker = app.handle().clone();
            let state_worker = Arc::clone(&state_setup);
            thread::spawn(move || {
                while let Ok(item) = rx.recv() {
                    state_worker.queued.fetch_sub(1, Ordering::Relaxed);
                    state_worker.busy.store(true, Ordering::Relaxed);
                    state_worker.emit_status(&app_worker);

                    let model = state_worker.model.lock().unwrap().clone();
                    let effort = state_worker.effort.lock().unwrap().clone();
                    let ephemeral = state_worker.ephemeral.load(Ordering::Relaxed);
                    let start = Instant::now();

                    let (ok, answer) = match item.payload {
                        TaskPayload::Text(q) => ask_agy_text(&q, &model, Some(&effort), ephemeral),
                        TaskPayload::Image(path) => {
                            ask_agy_image(&path, &model, Some(&effort), ephemeral)
                        }
                    };

                    let duration = start.elapsed().as_secs_f64();
                    state_worker.busy.store(false, Ordering::Relaxed);

                    let _ = app_worker.emit(
                        "qcm:result",
                        ResultEvent {
                            idx: item.idx,
                            answer,
                            duration,
                            is_error: !ok,
                        },
                    );
                    state_worker.emit_status(&app_worker);
                }
            });

            // Surveillance presse-papiers (optionnelle, activable dans Ctrl+M)
            let app_clip = app.handle().clone();
            let state_clip = Arc::clone(&state_setup);
            thread::spawn(move || loop {
                thread::sleep(Duration::from_millis(180));
                if !state_clip.clipboard_watch.load(Ordering::Relaxed) {
                    continue;
                }
                let seq = clipboard_sequence_number();
                if seq != state_clip.last_seq.load(Ordering::Relaxed)
                    && state_clip.process_current_clipboard(&app_clip)
                {
                    state_clip
                        .last_seq
                        .store(clipboard_sequence_number(), Ordering::Relaxed);
                }
            });

            // Chargement dynamique des modèles disponibles depuis `agy models`
            let app_cat = app.handle().clone();
            let state_cat = Arc::clone(&state_setup);
            thread::spawn(move || {
                let fresh = list_agy_models();
                let current_model = state_cat.model.lock().unwrap().clone();
                let (family, effort) = find_family_and_effort(&fresh, &current_model);
                let resolved = fresh
                    .get(&family)
                    .and_then(|m| m.get(&effort))
                    .cloned()
                    .unwrap_or(current_model);
                *state_cat.catalogue.lock().unwrap() = fresh.clone();
                *state_cat.model.lock().unwrap() = resolved;
                *state_cat.effort.lock().unwrap() = effort.clone();
                let _ = app_cat.emit(
                    "qcm:catalogue",
                    CatalogueEvent {
                        catalogue: fresh,
                        family,
                        effort,
                    },
                );
            });

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
