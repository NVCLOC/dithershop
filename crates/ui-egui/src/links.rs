//! Community and project links: the Help menu, the About dialog, the start screen and the title
//! bar all open these. URLs follow the crafting-app pattern (`getartcraft.com/apps/<app>`,
//! `github.com/storytold/<app>`).

use serde_json::{Value, json};

use crate::PhotocraftApp;

/// Help-menu web link commands: (id, url). Dithershop keeps no web links in its Help menu (only
/// the bundled manual), so this is empty; `url_for` still answers for the menu router.
pub const COMMANDS: &[(&str, &str)] = &[];

pub fn url_for(id: &str) -> Option<&'static str> {
    COMMANDS.iter().find(|c| c.0 == id).map(|c| c.1)
}

/// Open `url` in the system browser (a new tab on the web) and note it in the status bar. Prefers
/// the platform `open_url` service (reliable on Windows/macOS/Linux); falls back to `ctx.open_url`.
pub fn open(app: &mut PhotocraftApp, ctx: &egui::Context, url: &str) -> Value {
    let opened = app.services.open_url.as_ref().map(|f| f(url).is_ok()).unwrap_or(false);
    if !opened {
        ctx.open_url(egui::OpenUrl::new_tab(url));
    }
    let template = "Opened {url}";
    app.ui.status = crate::i18n::fmt(tl!(template), &[("url", url)]);
    json!({"url": url})
}

/// Help › Dithershop Manual: opens `manual/index.html` from beside the executable (installed), or
/// from the repository's `dist/manual` when running a development build from `target/<profile>`.
pub fn open_manual(app: &mut PhotocraftApp, ctx: &egui::Context) -> Result<Value, String> {
    let page = manual_page().ok_or("The manual isn't installed. Reinstall Dithershop, or build it with docs/manual/tools/build.py.")?;
    Ok(open(app, ctx, &file_url(&page)))
}

#[cfg(not(target_arch = "wasm32"))]
fn manual_page() -> Option<std::path::PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    let candidates = [dir.join("manual"), dir.join("../../dist/manual")];
    candidates.iter().map(|d| d.join("index.html")).find(|p| p.is_file()).and_then(|p| p.canonicalize().ok())
}

#[cfg(target_arch = "wasm32")]
fn manual_page() -> Option<std::path::PathBuf> {
    None
}

/// A `file:` URL for a local path, with spaces and other unsafe characters escaped.
fn file_url(path: &std::path::Path) -> String {
    let text = path.to_string_lossy().replace('\\', "/");
    // Windows verbatim paths (`\\?\C:\…` from canonicalize) start with `//?/`.
    let text = text.trim_start_matches("//?/").trim_start_matches("/?/");
    let encoded: String = text
        .bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'/' | b':' | b'.' | b'-' | b'_' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect();
    if encoded.starts_with('/') { format!("file://{encoded}") } else { format!("file:///{encoded}") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_open_through_the_platform_service() {
        // Issue #14: links must open in the browser through the `open_url` service rather than
        // the unreliable `ctx.open_url`.
        use std::sync::{Arc, Mutex};
        let opened: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
        let rec = opened.clone();
        let services = crate::Services {
            open_url: Some(Box::new(move |u: &str| {
                rec.lock().unwrap().push(u.to_string());
                Ok(())
            })),
            ..Default::default()
        };
        let mut app = PhotocraftApp::new(photocraft_engine::Session::new(), services);
        let ctx = egui::Context::default();
        open(&mut app, &ctx, "https://example.com/");
        assert_eq!(opened.lock().unwrap().last().map(String::as_str), Some("https://example.com/"));
        assert_eq!(app.ui.status, "Opened https://example.com/");
    }

    #[test]
    fn help_menu_has_the_manual_and_no_web_links() {
        let app = PhotocraftApp::new(photocraft_engine::Session::new(), Default::default());
        let help: Vec<String> = crate::menus::menu_items(&app).into_iter().filter(|i| i.path == ["Help"]).map(|i| i.id).collect();
        assert_eq!(help.first().map(String::as_str), Some("help.manual"));
        assert!(help.iter().any(|i| i == "help.about") && help.iter().any(|i| i == "help.systemInfo"), "{help:?}");
        for gone in ["help.discord", "help.website", "help.artcraftWebsite", "help.github", "help.reportIssue"] {
            assert!(!help.iter().any(|i| i == gone), "{gone} should be gone: {help:?}");
        }
        assert!(url_for("help.discord").is_none());
    }
}

#[cfg(test)]
mod manual_tests {
    #[test]
    fn manual_paths_become_file_urls() {
        let url = super::file_url(std::path::Path::new(r"\?\C:\Users\A B\AppData\Local\Programs\Dithershop\manual\index.html"));
        assert_eq!(url, "file:///C:/Users/A%20B/AppData/Local/Programs/Dithershop/manual/index.html");
        assert_eq!(super::file_url(std::path::Path::new("/opt/dithershop/manual/index.html")), "file:///opt/dithershop/manual/index.html");
    }
}
