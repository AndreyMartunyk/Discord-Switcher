use crate::state::{AppState, TrayItems};
use crate::windows;
use discord_ipc::{Link, Snapshot};
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};

/// Tray menu texts. Only two languages exist, so a tiny `match` beats a dependency.
fn menu_labels(lang: &str) -> (&'static str, &'static str) {
    match lang {
        "uk" => ("Налаштування…", "Вийти"),
        _ => ("Settings…", "Quit"),
    }
}

pub fn status_text(s: &Snapshot, lang: &str) -> String {
    let uk = lang == "uk";
    match &s.link {
        Link::Ready => match s.channel.as_ref().and_then(|c| c.name.as_deref()) {
            Some(name) => format!("● {name}"),
            None if uk => "● Підключено (не в голосовому)".into(),
            None => "● Connected (not in voice)".into(),
        },
        Link::WaitingForDiscord if uk => "○ Очікування Discord".into(),
        Link::WaitingForDiscord => "○ Waiting for Discord".into(),
        Link::Connecting if uk => "… Підключення".into(),
        Link::Connecting => "… Connecting".into(),
        Link::AwaitingApproval if uk => "… Підтвердьте запит у Discord".into(),
        Link::AwaitingApproval => "… Approve the request in Discord".into(),
        Link::Error { .. } if uk => "! Проблема зі з'єднанням (див. Налаштування)".into(),
        Link::Error { .. } => "! Connection problem (see Settings)".into(),
    }
}

fn current_language(app: &AppHandle) -> String {
    app.state::<AppState>().settings.read().unwrap().language.clone()
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let lang = current_language(app);
    let (settings_label, quit_label) = menu_labels(&lang);
    let status = MenuItem::with_id(app, "status", "…", false, None::<&str>)?;
    let settings = MenuItem::with_id(app, "settings", settings_label, true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", quit_label, true, None::<&str>)?;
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

    *app.state::<AppState>().tray_items.lock().unwrap() = Some(TrayItems { status, settings, quit });
    apply_language(app);
    Ok(())
}

/// Re-texts the whole menu from the saved language and the current connection state.
pub fn apply_language(app: &AppHandle) {
    let lang = current_language(app);
    let snapshot = app.state::<AppState>().session.snapshot();
    let (settings_label, quit_label) = menu_labels(&lang);
    if let Some(items) = app.state::<AppState>().tray_items.lock().unwrap().as_ref() {
        let _ = items.status.set_text(status_text(&snapshot, &lang));
        let _ = items.settings.set_text(settings_label);
        let _ = items.quit.set_text(quit_label);
    }
}

pub fn update(app: &AppHandle, s: &Snapshot) {
    let lang = current_language(app);
    if let Some(items) = app.state::<AppState>().tray_items.lock().unwrap().as_ref() {
        let _ = items.status.set_text(status_text(s, &lang));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use discord_ipc::ChannelInfo;

    fn snap(link: Link, channel: Option<&str>) -> Snapshot {
        Snapshot {
            link,
            channel: channel.map(|n| ChannelInfo { id: "1".into(), guild_id: None, name: Some(n.into()) }),
            ..Snapshot::default()
        }
    }

    #[test]
    fn every_link_state_has_text_in_both_languages() {
        let states = [Link::Ready, Link::WaitingForDiscord, Link::Connecting, Link::AwaitingApproval, Link::Error { message: "x".into() }];
        for l in states {
            let en = status_text(&snap(l.clone(), None), "en");
            let uk = status_text(&snap(l, None), "uk");
            assert!(!en.is_empty() && !uk.is_empty());
            assert_ne!(en, uk, "Ukrainian text must differ from English");
        }
    }

    #[test]
    fn channel_name_is_shown_untranslated() {
        let s = snap(Link::Ready, Some("General"));
        assert_eq!(status_text(&s, "uk"), "● General");
        assert_eq!(status_text(&s, "en"), "● General");
    }

    #[test]
    fn unknown_language_means_english() {
        assert_eq!(menu_labels("xx"), ("Settings…", "Quit"));
        assert_eq!(menu_labels("uk"), ("Налаштування…", "Вийти"));
    }
}
