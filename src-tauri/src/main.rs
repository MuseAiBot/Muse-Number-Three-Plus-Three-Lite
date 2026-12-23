#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use std::collections::HashMap;
use std::sync::Mutex;
use tauri::{AppHandle, LogicalPosition, LogicalSize, Manager, State, WebviewBuilder, WebviewUrl, Window};

struct Views(Mutex<HashMap<String, tauri::Webview>>);

fn view_area(window: &Window) -> (LogicalPosition<f64>, LogicalSize<f64>) {
    let size = window.inner_size().unwrap_or_default();
    let scale = window.scale_factor().unwrap_or(1.0);
    let w = size.width as f64 / scale;
    let h = size.height as f64 / scale;
    (LogicalPosition::new(0.0, 52.0), LogicalSize::new(w, (h - 108.0).max(100.0)))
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
fn show_view(app: AppHandle, state: State<Views>, id: String) -> Result<(), String> {
    let window = app.get_window("main").ok_or("no main window")?;
    let mut views = state.0.lock().unwrap();
    if !views.contains_key(&id) {
        let data_dir = app.path().app_data_dir().map_err(|e| e.to_string())?.join("sessions").join(&id);
        let (pos, size) = view_area(&window);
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

fn main() {
    tauri::Builder::default()
        .manage(Views(Mutex::new(HashMap::new())))
        .invoke_handler(tauri::generate_handler![show_view])
        .run(tauri::generate_context!())
        .expect("error while running Muse Number Three Plus Three Lite");
}
