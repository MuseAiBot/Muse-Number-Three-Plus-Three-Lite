#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use std::collections::HashMap;
use std::sync::Mutex;
use tauri::{AppHandle, LogicalPosition, LogicalSize, Manager, State, WebviewBuilder, WebviewUrl, Window};

struct AppState {
    views: Mutex<HashMap<String, tauri::Webview>>,
    chrome: Mutex<(f64, f64)>, // top, bottom heights in logical px
}

fn view_area(window: &Window, top: f64, bottom: f64) -> (LogicalPosition<f64>, LogicalSize<f64>) {
    let size = window.inner_size().unwrap_or_default();
    let scale = window.scale_factor().unwrap_or(1.0);
    let w = size.width as f64 / scale;
    let h = size.height as f64 / scale;
    (LogicalPosition::new(0.0, top), LogicalSize::new(w, (h - top - bottom).max(100.0)))
}

fn url_for(id: &str) -> &'static str {
    match id {
        "surf" => "https://www.google.com",
        "gitfed" => "https://git-fed-embed.fedos.workers.dev/",
        "mail" => "https://mail.google.com/",
        "social" => "https://www.fedpromptly.com/social",
        _ => "https://muse.ai/",
    }
}

#[tauri::command]
fn show_view(app: AppHandle, state: State<AppState>, id: String) -> Result<(), String> {
    let window = app.get_window("main").ok_or("no main window")?;
    let mut views = state.views.lock().unwrap();
    if !views.contains_key(&id) {
        let data_dir = app.path().app_data_dir().map_err(|e| e.to_string())?.join("sessions").join(&id);
        let (top, bottom) = *state.chrome.lock().unwrap();
        let (pos, size) = view_area(&window, top, bottom);
        let builder = WebviewBuilder::new(&id, WebviewUrl::External(url_for(&id).parse().unwrap()))
            .data_directory(data_dir)
            .auto_resize();
        let webview = window.add_child(builder, pos, size).map_err(|e| e.to_string())?;
        views.insert(id.clone(), webview);
    }
    for (key, view) in views.iter() {
        if key == &id { let _ = view.show(); let _ = view.set_focus(); } else { let _ = view.hide(); }
    }
    Ok(())
}

#[tauri::command]
fn set_chrome(app: AppHandle, state: State<AppState>, top: f64, bottom: f64) -> Result<(), String> {
    let window = app.get_window("main").ok_or("no main window")?;
    *state.chrome.lock().unwrap() = (top, bottom);
    let (pos, size) = view_area(&window, top, bottom);
    for view in state.views.lock().unwrap().values() {
        let _ = view.set_position(pos);
        let _ = view.set_size(size);
    }
    Ok(())
}

#[tauri::command]
fn nav_view(state: State<AppState>, id: String, action: String, url: Option<String>) -> Result<(), String> {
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

fn main() {
    tauri::Builder::default()
        .manage(AppState { views: Mutex::new(HashMap::new()), chrome: Mutex::new((60.0, 64.0)) })
        .invoke_handler(tauri::generate_handler![show_view, set_chrome, nav_view])
        .run(tauri::generate_context!())
        .expect("error while running Muse Number Three Plus Three Lite");
}
