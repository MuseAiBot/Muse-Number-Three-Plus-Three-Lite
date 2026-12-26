#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use std::collections::HashMap;
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use tauri::webview::NewWindowResponse;
use tauri::{AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, State, WebviewBuilder, WebviewUrl};

struct AppState {
    views: Mutex<HashMap<String, tauri::Webview>>,
    chrome: Mutex<(f64, f64)>,
    visible: Mutex<Vec<String>>,
    speaker: Mutex<Option<Child>>,
    slide: Mutex<f64>,
    creating: Mutex<()>,
}

fn url_for(id: &str) -> &'static str {
    match id {
        "surf" => "https://www.google.com",
        "gitfed" => "https://git-fed-embed.fedos.workers.dev/",
        "social" => "https://www.fedpromptly.com/social",
        _ if id.starts_with("mail-") => "https://mail.google.com/",
        _ => "https://muse.ai/",
    }
}

fn is_auth_or_connect(url: &tauri::Url) -> bool {
    let host = url.host_str().unwrap_or("");
    let path = url.path().to_lowercase();
    host == "muse.ai" || host.ends_with(".muse.ai") || host.ends_with(".meta.com") || host == "meta.com"
        || ["oauth", "authorize", "connect", "login", "signin", "sign-in", "/auth", "sso", "saml", "openid", "bootstrap"]
            .iter().any(|p| path.contains(p))
}

fn ensure_view(app: &AppHandle, state: &AppState, id: &str, url: Option<String>) -> Result<(), String> {
    let _creating = state.creating.lock().unwrap();
    if state.views.lock().unwrap().contains_key(id) { return Ok(()); }
    let window = app.get_window("main").ok_or("no main window")?;
    let data_dir = app.path().app_data_dir().map_err(|e| e.to_string())?.join("sessions").join(id);
    let target = url.unwrap_or_else(|| url_for(id).to_string());
    let parsed: tauri::Url = target.parse().map_err(|_| "bad url".to_string())?;
    let nav_app = app.clone();
    let nav_id = id.to_string();
    let win_app = app.clone();
    let win_id = id.to_string();
    let builder = WebviewBuilder::new(id, WebviewUrl::External(parsed))
        .data_directory(data_dir)
        .initialization_script("(()=>{const fix=()=>{document.querySelectorAll('textarea,input,[contenteditable]').forEach(el=>{el.spellcheck=true;el.setAttribute('spellcheck','true');el.lang='en-US';});};fix();new MutationObserver(fix).observe(document.documentElement,{childList:true,subtree:true});})()")
        .on_navigation(move |url| {
            if url.scheme() != "http" && url.scheme() != "https" { return false; }
            if nav_id.starts_with("muse") && !is_auth_or_connect(url) {
                let _ = nav_app.emit("open-surf", url.to_string());
                return false;
            }
            true
        })
        .on_new_window(move |url, _features| {
            // Nothing ever escapes to the default browser. Auth/connect stays in
            // the originating Muse session; ordinary links become Surf Fed tabs.
            if win_id.starts_with("muse") && is_auth_or_connect(&url) {
                let app2 = win_app.clone();
                let id2 = win_id.clone();
                std::thread::spawn(move || {
                    if let Some(state) = app2.try_state::<AppState>() {
                        if let Some(view) = state.views.lock().unwrap().get(&id2) {
                            let _ = view.navigate(url);
                        }
                    }
                });
            } else {
                let _ = win_app.emit("open-surf", url.to_string());
            }
            NewWindowResponse::Deny
        });
    let (top, bottom) = *state.chrome.lock().unwrap();
    let size = window.inner_size().unwrap_or_default();
    let scale = window.scale_factor().unwrap_or(1.0);
    let pos = LogicalPosition::new(0.0, top);
    let sz = LogicalSize::new(size.width as f64 / scale, ((size.height as f64 / scale) - top - bottom).max(100.0));
    let webview = window.add_child(builder, pos, sz).map_err(|e| e.to_string())?;
    state.views.lock().unwrap().insert(id.to_string(), webview);
    Ok(())
}

fn relayout(app: &AppHandle, state: &AppState) {
    let Some(window) = app.get_window("main") else { return };
    let (top, bottom) = *state.chrome.lock().unwrap();
    let size = window.inner_size().unwrap_or_default();
    let scale = window.scale_factor().unwrap_or(1.0);
    let w = size.width as f64 / scale;
    let h = ((size.height as f64 / scale) - top - bottom).max(100.0);
    let visible = state.visible.lock().unwrap().clone();
    let views = state.views.lock().unwrap();
    let slide = *state.slide.lock().unwrap();
    let n = if visible.len() > 3 { 3.0 } else { visible.len().max(1) as f64 };
    for (key, view) in views.iter() {
        if let Some(i) = visible.iter().position(|v| v == key) {
            let _ = view.set_position(LogicalPosition::new(w * (i as f64 - slide) / n, top));
            let _ = view.set_size(LogicalSize::new(w / n, h));
            let _ = view.show();
        } else {
            let _ = view.hide();
        }
    }
}

#[tauri::command]
async fn show_view(app: AppHandle, state: State<'_, AppState>, id: String, url: Option<String>) -> Result<(), String> {
    ensure_view(&app, &state, &id, url)?;
    *state.visible.lock().unwrap() = vec![id.clone()];
    relayout(&app, &state);
    if let Some(view) = state.views.lock().unwrap().get(&id) { let _ = view.set_focus(); }
    Ok(())
}

#[tauri::command]
async fn show_views(app: AppHandle, state: State<'_, AppState>, ids: Vec<String>) -> Result<(), String> {
    if ids.len() <= 3 { *state.slide.lock().unwrap() = 0.0; }
    for id in &ids { ensure_view(&app, &state, id, None)?; }
    *state.visible.lock().unwrap() = ids;
    relayout(&app, &state);
    Ok(())
}

#[tauri::command]
async fn set_slide(app: AppHandle, state: State<'_, AppState>, offset: f64) -> Result<(), String> {
    *state.slide.lock().unwrap() = offset.clamp(0.0, 3.0);
    relayout(&app, &state);
    Ok(())
}

#[tauri::command]
async fn hibernate_view(state: State<'_, AppState>, id: String) -> Result<bool, String> {
    if state.visible.lock().unwrap().contains(&id) { return Ok(false); }
    if let Some(view) = state.views.lock().unwrap().remove(&id) {
        let _ = view.close();
        return Ok(true);
    }
    Ok(false)
}

#[tauri::command]
async fn set_chrome(app: AppHandle, state: State<'_, AppState>, top: f64, bottom: f64) -> Result<(), String> {
    *state.chrome.lock().unwrap() = (top, bottom);
    relayout(&app, &state);
    Ok(())
}

#[tauri::command]
fn nav_view(state: State<'_, AppState>, id: String, action: String, url: Option<String>) -> Result<(), String> {
    let views = state.views.lock().unwrap();
    let view = views.get(&id).ok_or("view not open yet")?;
    match action.as_str() {
        "back" => view.eval("history.back()").map_err(|e| e.to_string()),
        "forward" => view.eval("history.forward()").map_err(|e| e.to_string()),
        "reload" => view.eval("location.reload()").map_err(|e| e.to_string()),
        "home" => view.navigate(url_for(&id).parse().unwrap()).map_err(|e| e.to_string()),
        "goto" => {
            let u = url.ok_or("no url")?;
            if !(u.starts_with("https://") || u.starts_with("http://")) { return Err("only http/https".into()); }
            view.navigate(u.parse().map_err(|_| "bad url".to_string())?).map_err(|e| e.to_string())
        }
        _ => Err("unknown action".into()),
    }
}

#[tauri::command]
async fn refresh_all(app: AppHandle, state: State<'_, AppState>) -> Result<usize, String> {
    // Some instances occasionally do not show. Reload every open instance
    // and re-run layout so blank or stuck views come back.
    let views = state.views.lock().unwrap();
    let mut count = 0;
    for view in views.values() {
        if view.eval("location.reload()").is_ok() { count += 1; }
    }
    drop(views);
    relayout(&app, &state);
    Ok(count)
}

#[tauri::command]
fn insert_text(state: State<'_, AppState>, id: String, text: String) -> Result<(), String> {
    let views = state.views.lock().unwrap();
    let view = views.get(&id).ok_or("view not open yet")?;
    let js = format!(
        "(()=>{{const t={};const el=document.activeElement;if(el&&(el.tagName==='TEXTAREA'||el.tagName==='INPUT'||el.isContentEditable)){{document.execCommand('insertText',false,t);}}else{{navigator.clipboard&&navigator.clipboard.writeText(t);}}}})()",
        serde_json::to_string(&text).unwrap()
    );
    view.eval(&js).map_err(|e| e.to_string())
}

#[tauri::command]
fn speak(state: State<'_, AppState>, text: String) -> Result<(), String> {
    let mut slot = state.speaker.lock().unwrap();
    if let Some(mut old) = slot.take() { let _ = old.kill(); }
    let child = Command::new("powershell")
        .args(["-NoProfile", "-Command", "Add-Type -AssemblyName System.Speech; $s=New-Object System.Speech.Synthesis.SpeechSynthesizer; $s.Speak($env:LITE_SPEAK_TEXT)"])
        .env("LITE_SPEAK_TEXT", text)
        .stdout(Stdio::null()).stderr(Stdio::null())
        .spawn().map_err(|e| e.to_string())?;
    *slot = Some(child);
    Ok(())
}

#[tauri::command]
fn stop_speak(state: State<'_, AppState>) -> Result<(), String> {
    if let Some(mut old) = state.speaker.lock().unwrap().take() { let _ = old.kill(); }
    Ok(())
}

#[tauri::command]
async fn dictate() -> Result<String, String> {
    // Windows 11 voice typing (Win+H) into the focused field. The old
    // dictation path did not work on Git-FED's machine; this uses the
    // operating system's own dictation, same engine as the Muse record button.
    tauri::async_runtime::spawn_blocking(|| {
        let ps = "Add-Type -TypeDefinition 'using System;using System.Runtime.InteropServices;public class K{[DllImport(\"user32.dll\")]public static extern void keybd_event(byte b,byte s,uint f,UIntPtr e);}'; [K]::keybd_event(0x5B,0,0,[UIntPtr]::Zero); [K]::keybd_event(0x48,0,0,[UIntPtr]::Zero); [K]::keybd_event(0x48,0,2,[UIntPtr]::Zero); [K]::keybd_event(0x5B,0,2,[UIntPtr]::Zero)";
        Command::new("powershell").args(["-NoProfile", "-Command", ps]).output().map_err(|e| e.to_string())?;
        Ok("voice-typing".to_string())
    }).await.map_err(|e| e.to_string())?
}

fn toggle_window(app: &AppHandle) {
    if let Some(w) = app.get_window("main") {
        if w.is_visible().unwrap_or(false) { let _ = w.hide(); }
        else { let _ = w.show(); let _ = w.set_focus(); }
    }
}

fn main() {
    tauri::Builder::default()
        .manage(AppState { views: Mutex::new(HashMap::new()), chrome: Mutex::new((60.0, 64.0)), visible: Mutex::new(vec![]), speaker: Mutex::new(None), slide: Mutex::new(0.0), creating: Mutex::new(()) })
        .plugin(tauri_plugin_global_shortcut::Builder::new().with_handler(|app, _shortcut, event| {
            if event.state() == tauri_plugin_global_shortcut::ShortcutState::Pressed { toggle_window(app); }
        }).build())
        .setup(|app| {
            use tauri::menu::{Menu, MenuItem};
            use tauri::tray::TrayIconBuilder;
            use tauri_plugin_global_shortcut::GlobalShortcutExt;
            let show = MenuItem::with_id(app, "show", "Show / Hide", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show, &quit])?;
            let mut tray = TrayIconBuilder::new().menu(&menu).tooltip("Muse Number Three Plus Three Lite")
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => toggle_window(app),
                    "quit" => app.exit(0),
                    _ => {}
                });
            if let Some(icon) = app.default_window_icon() { tray = tray.icon(icon.clone()); }
            tray.build(app)?;
            let _ = app.global_shortcut().register("ctrl+alt+space");
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::Resized(_) = event {
                if let Some(state) = window.try_state::<AppState>() {
                    relayout(window.app_handle(), &state);
                }
            }
        })
        .invoke_handler(tauri::generate_handler![show_view, show_views, set_slide, hibernate_view, set_chrome, nav_view, refresh_all, insert_text, speak, stop_speak, dictate])
        .run(tauri::generate_context!())
        .expect("error while running Muse Number Three Plus Three Lite");
}
