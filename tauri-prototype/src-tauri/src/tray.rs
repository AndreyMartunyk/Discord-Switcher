use crate::state::AppState;
use crate::windows;
use discord_ipc::{Link, Snapshot};
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let status = MenuItem::with_id(app, "status", "Starting…", false, None::<&str>)?;
    let settings = MenuItem::with_id(app, "settings", "Settings…", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(app, &[&status, &sep, &settings, &quit])?;

    TrayIconBuilder::with_id("main")
        .icon(Image::from_bytes(include_bytes!("../icons/tray.png"))?)
        .tooltip("GP Discord Switcher")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "settings" => windows::show_main(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                windows::show_main(tray.app_handle());
            }
        })
        .build(app)?;

    *app.state::<AppState>().tray_status.lock().unwrap() = Some(status);
    Ok(())
}

pub fn status_text(s: &Snapshot) -> String {
    match &s.link {
        Link::Ready => match s.channel.as_ref().and_then(|c| c.name.as_deref()) {
            Some(name) => format!("● {name}"),
            None => "● Connected (not in voice)".into(),
        },
        Link::WaitingForDiscord => "○ Waiting for Discord".into(),
        Link::Connecting => "… Connecting".into(),
        Link::AwaitingApproval => "… Approve the request in Discord".into(),
        Link::Error { .. } => "! Connection problem (see Settings)".into(),
    }
}

pub fn update(app: &AppHandle, s: &Snapshot) {
    if let Some(item) = app.state::<AppState>().tray_status.lock().unwrap().as_ref() {
        let _ = item.set_text(status_text(s));
    }
}
