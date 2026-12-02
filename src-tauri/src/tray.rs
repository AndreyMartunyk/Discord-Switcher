use crate::state::{AppState, TrayItems};
use crate::updater::{self, UpdateStatus};
use crate::windows;
use discord_ipc::{Link, Snapshot};
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};

/// The interface languages. Unknown codes mean English, like on the frontend.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Lang {
    En,
    Uk,
    Ru,
}

impl Lang {
    fn from_code(code: &str) -> Self {
        match code {
            "uk" => Lang::Uk,
            "ru" => Lang::Ru,
            _ => Lang::En,
        }
    }

    /// Picks the text for this language; a tiny `match` beats a translation dependency for a dozen strings.
    fn pick<T>(self, en: T, uk: T, ru: T) -> T {
        match self {
            Lang::En => en,
            Lang::Uk => uk,
            Lang::Ru => ru,
        }
    }
}

/// Tray menu texts: (settings, quit).
fn menu_labels(lang: &str) -> (&'static str, &'static str) {
    Lang::from_code(lang).pick(("Settings…", "Quit"), ("Налаштування…", "Вийти"), ("Настройки…", "Выход"))
}

/// Text of the "updates" entry: a plain action normally, a call to action when an update is waiting.
pub fn update_label(lang: &str, status: &UpdateStatus) -> String {
    let l = Lang::from_code(lang);
    match status {
        UpdateStatus::Available { version, .. } => l.pick(
            format!("⬆ Update available: v{version}"),
            format!("⬆ Доступне оновлення: v{version}"),
            format!("⬆ Доступно обновление: v{version}"),
        ),
        UpdateStatus::Downloading { percent } => l.pick(
            format!("Downloading update… {percent}%"),
            format!("Завантаження оновлення… {percent}%"),
            format!("Загрузка обновления… {percent}%"),
        ),
        UpdateStatus::Installing => l.pick("Installing update…", "Встановлення оновлення…", "Установка обновления…").into(),
        UpdateStatus::Checking => l.pick("Checking for updates…", "Перевірка оновлень…", "Проверка обновлений…").into(),
        _ => l.pick("Check for updates…", "Перевірити оновлення…", "Проверить обновления…").into(),
    }
}

pub fn status_text(s: &Snapshot, lang: &str) -> String {
    let l = Lang::from_code(lang);
    match &s.link {
        Link::Ready => match s.channel.as_ref().and_then(|c| c.name.as_deref()) {
            Some(name) => format!("● {name}"),
            None => l.pick("● Connected (not in voice)", "● Підключено (не в голосовому)", "● Подключено (не в голосовом)").into(),
        },
        Link::WaitingForDiscord => l.pick("○ Waiting for Discord", "○ Очікування Discord", "○ Ожидание Discord").into(),
        Link::Connecting => l.pick("… Connecting", "… Підключення", "… Подключение").into(),
        Link::AwaitingApproval => {
            l.pick("… Approve the request in Discord", "… Підтвердьте запит у Discord", "… Подтвердите запрос в Discord").into()
        }
        Link::Error { .. } => l
            .pick(
                "! Connection problem (see Settings)",
                "! Проблема зі з'єднанням (див. Налаштування)",
                "! Проблема с соединением (см. Настройки)",
            )
            .into(),
    }
}

fn current_language(app: &AppHandle) -> String {
    app.state::<AppState>().settings.read().unwrap().language.clone()
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let lang = current_language(app);
    let (settings_label, quit_label) = menu_labels(&lang);
    let status = MenuItem::with_id(app, "status", "…", false, None::<&str>)?;
    let update = MenuItem::with_id(app, "update", update_label(&lang, &updater::current(app)), true, None::<&str>)?;
    let settings = MenuItem::with_id(app, "settings", settings_label, true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", quit_label, true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(app, &[&status, &sep, &update, &settings, &quit])?;

    TrayIconBuilder::with_id("main")
        .icon(Image::from_bytes(include_bytes!("../icons/tray.png"))?)
        .tooltip("GP Discord Switcher")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "settings" => windows::show_main(app),
            "update" => {
                // Show the result where the details and the Install button live.
                windows::show_main(app);
                if !matches!(updater::current(app), UpdateStatus::Available { .. }) {
                    let app = app.clone();
                    tauri::async_runtime::spawn(async move { updater::check(&app, true).await });
                }
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                windows::show_main(tray.app_handle());
            }
        })
        .build(app)?;

    *app.state::<AppState>().tray_items.lock().unwrap() = Some(TrayItems { status, update, settings, quit });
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
        let _ = items.update.set_text(update_label(&lang, &updater::current(app)));
        let _ = items.settings.set_text(settings_label);
        let _ = items.quit.set_text(quit_label);
    }
}

/// The update state changed (checking / found / downloading ...): refresh the tray entry.
pub fn apply_update(app: &AppHandle, status: &UpdateStatus) {
    let lang = current_language(app);
    if let Some(items) = app.state::<AppState>().tray_items.lock().unwrap().as_ref() {
        let _ = items.update.set_text(update_label(&lang, status));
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

    const TRANSLATED: [&str; 2] = ["uk", "ru"];

    #[test]
    fn every_link_state_has_text_in_every_language() {
        let states = [Link::Ready, Link::WaitingForDiscord, Link::Connecting, Link::AwaitingApproval, Link::Error { message: "x".into() }];
        for l in states {
            let en = status_text(&snap(l.clone(), None), "en");
            let uk = status_text(&snap(l.clone(), None), "uk");
            let ru = status_text(&snap(l, None), "ru");
            assert!(!en.is_empty() && !uk.is_empty() && !ru.is_empty());
            assert_ne!(en, uk, "Ukrainian text must differ from English");
            assert_ne!(en, ru, "Russian text must differ from English");
            assert_ne!(uk, ru, "Russian text must differ from Ukrainian");
        }
    }

    #[test]
    fn channel_name_is_shown_untranslated() {
        let s = snap(Link::Ready, Some("General"));
        for lang in ["en", "uk", "ru"] {
            assert_eq!(status_text(&s, lang), "● General");
        }
    }

    #[test]
    fn update_entry_has_text_in_every_language_and_shows_the_version() {
        let found = UpdateStatus::Available { version: "2.1.0".into(), notes: None };
        for lang in ["en", "uk", "ru"] {
            assert!(update_label(lang, &found).contains("v2.1.0"), "{lang}");
        }
        for st in [UpdateStatus::Idle, UpdateStatus::UpToDate, UpdateStatus::Checking, UpdateStatus::Installing, UpdateStatus::Downloading { percent: 40 }, found] {
            for lang in TRANSLATED {
                assert_ne!(update_label("en", &st), update_label(lang, &st), "{lang} {st:?}");
            }
            assert_ne!(update_label("uk", &st), update_label("ru", &st), "{st:?}");
        }
        for lang in ["uk", "ru"] {
            assert!(update_label(lang, &UpdateStatus::Downloading { percent: 40 }).contains("40%"));
        }
    }

    #[test]
    fn menu_labels_per_language_and_unknown_means_english() {
        assert_eq!(menu_labels("xx"), ("Settings…", "Quit"));
        assert_eq!(menu_labels("uk"), ("Налаштування…", "Вийти"));
        assert_eq!(menu_labels("ru"), ("Настройки…", "Выход"));
    }
}
