use tauri::menu::{Menu, MenuBuilder, MenuItemBuilder, PredefinedMenuItem, SubmenuBuilder};
use tauri::{App, Emitter};

pub fn create_menu(app: &App) -> Result<Menu<tauri::Wry>, Box<dyn std::error::Error>> {
    let app_menu = SubmenuBuilder::new(app, "Siren Downloader")
        .item(&MenuItemBuilder::with_id("about", "About Siren Downloader").build(app)?)
        .separator()
        .item(
            &MenuItemBuilder::with_id("settings", "Settings")
                .accelerator("Cmd+,")
                .build(app)?,
        )
        .separator()
        .item(&PredefinedMenuItem::hide(app, Some("Hide Siren Downloader"))?)
        .item(&PredefinedMenuItem::hide_others(app, Some("Hide Others"))?)
        .item(&PredefinedMenuItem::show_all(app, Some("Show All"))?)
        .separator()
        .item(&PredefinedMenuItem::quit(app, Some("Quit Siren Downloader"))?)
        .build()?;

    let music_menu = SubmenuBuilder::new(app, "Download")
        .item(
            &MenuItemBuilder::with_id("refresh", "Refresh Song List")
                .accelerator("Cmd+R")
                .build(app)?,
        )
        .separator()
        .item(&MenuItemBuilder::with_id("download_all", "Download All Songs").build(app)?)
        .build()?;

    let view_menu = SubmenuBuilder::new(app, "View")
        .item(&PredefinedMenuItem::fullscreen(app, Some("Enter Full Screen"))?)
        .build()?;

    let window_menu = SubmenuBuilder::new(app, "Window")
        .item(&PredefinedMenuItem::minimize(app, Some("Minimize"))?)
        .item(&PredefinedMenuItem::maximize(app, Some("Zoom"))?)
        .separator()
        .item(&PredefinedMenuItem::close_window(app, Some("Close Window"))?)
        .build()?;

    let menu = MenuBuilder::new(app)
        .item(&app_menu)
        .item(&music_menu)
        .item(&view_menu)
        .item(&window_menu)
        .build()?;

    // 设置菜单事件监听
    app.on_menu_event(|app, event| match event.id().as_ref() {
        "about" => {
            let _ = app.emit("navigate", "/about");
        }
        "settings" => {
            let _ = app.emit("navigate", "/settings");
        }
        "refresh" => {
            let _ = app.emit("menu-action", "refresh");
        }
        "download_all" => {
            let _ = app.emit("menu-action", "download_all");
        }
        _ => {}
    });

    Ok(menu)
}
