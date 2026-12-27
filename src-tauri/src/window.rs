//! The one window: when it appears and where, what it may show, and where it keeps its own data.

use std::{fs, time::Duration};
use tauri::{
    AppHandle, Config, Manager, PhysicalPosition, PhysicalSize, Url, WebviewWindow, Wry, plugin,
    utils::config::AppDirectoriesOverride, window::Color,
};
use tauri_plugin_window_state::StateFlags;
use wishtory_core::place::Place;

/// The page says when it has drawn itself. One that never does must not leave an app nobody can see.
pub const SHOWN_AT_LATEST: Duration = Duration::from_secs(3);

/// What is remembered from the last time. Not whether the window is visible: that is up to [`show`].
pub fn remembered() -> StateFlags {
    StateFlags::SIZE | StateFlags::POSITION | StateFlags::MAXIMIZED
}

/// A copy of Wishtory with a data folder of its own keeps the size of the window and the web view's data there too, and
/// it is not taken for a second start of the installed one. Its window says which data it shows.
pub fn keep_apart(config: &mut Config, place: &Place) {
    let Some(folder) = place.window() else {
        return;
    };
    // The sign that a copy already runs follows from the identifier.
    config.identifier = place.id();
    // A folder that cannot be used must not cost the window, which has to say so.
    if fs::create_dir_all(&folder).is_ok() {
        config.app.app_directories_override = Some(AppDirectoriesOverride::Root(folder));
    }
    for window in &mut config.app.windows {
        window.title = format!("Wishtory, data in {}", place.data().display());
    }
}

/// Cuts the web view off from every network. All it shows comes from the app: the page, the answers to its commands
/// and the pictures never leave the program. [`stay_on_the_page`] alone is not enough on Windows, where a page's
/// request is sent before the app is asked whether the window may go there: the window stayed, but the server had the
/// address with everything a script had put in it.
#[cfg(windows)]
pub fn cut_off(config: &mut Config, developing: bool) {
    // The page comes from the development server then.
    if developing {
        return;
    }
    let switches = [
        // No name and no number leads to a computer, a proxy's included.
        r#"--host-resolver-rules="MAP * ~NOTFOUND""#,
        // Calls between browsers send packets without asking for an address first.
        "--webrtc-ip-handling-policy=disable_non_proxied_udp",
        // What wry sets when an app names no switches. Without it Windows draws a menu over selected text.
        "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection",
    ]
    .join(" ");
    for window in &mut config.app.windows {
        window.additional_browser_args = Some(switches.clone());
    }
}

/// Keeps the window on its own page. The content policy does not cover where a page goes: a script that got into it
/// could take the window to a server and hand over what it had read in the address. (New windows are refused by Tauri
/// unless an app asks for them. Links are opened in the browser, by `open_external`.)
pub fn stay_on_the_page() -> plugin::TauriPlugin<Wry> {
    plugin::Builder::new("stay-on-the-page")
        .on_navigation(|webview, to| {
            let dev = tauri::is_dev()
                .then(|| webview.config().build.dev_url.clone())
                .flatten();
            is_own(to, dev.as_ref())
        })
        .build()
}

/// The page's address on Linux and on Windows, and the development server while developing.
fn is_own(to: &Url, dev: Option<&Url>) -> bool {
    let place = |url: &Url| {
        (
            url.scheme().to_string(),
            url.host_str().map(str::to_string),
            url.port_or_known_default(),
        )
    };
    let own = ["tauri://localhost", "http://tauri.localhost"];
    let mut own = own.iter().filter_map(|own| Url::parse(own).ok());
    let plain = to.username().is_empty() && to.password().is_none();
    plain
        && (own.any(|own| place(&own) == place(to))
            || dev.is_some_and(|dev| place(dev) == place(to)))
}

fn main_window(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window("main")
}

/// The color of the window where the page has not drawn yet. Until the page names its own it is the one in
/// `tauri.conf.json`, which is dark and would flash up before a light page.
pub fn paint(app: &AppHandle, color: Color) {
    if let Some(window) = main_window(app) {
        let _ = window.set_background_color(Some(color));
    }
}

/// The window starts hidden and appears when its page is ready, not as an empty rectangle first.
pub fn show(app: &AppHandle) {
    if let Some(window) = main_window(app)
        && !window.is_visible().unwrap_or_default()
    {
        let _ = bring_onto_a_screen(&window);
        let _ = window.show();
        let _ = window.set_focus();
    }
}

/// What a second start does instead of opening a second window.
pub fn bring_to_front(app: &AppHandle) {
    show(app);
    if let Some(window) = main_window(app) {
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

/// The remembered place can be on a monitor that is gone, or larger than the one that is left.
fn bring_onto_a_screen(window: &WebviewWindow) -> tauri::Result<()> {
    let (outer, inner) = (window.outer_size()?, window.inner_size()?);
    let place = Area::new(window.outer_position()?, outer);
    let screens: Vec<Area> = window
        .available_monitors()?
        .iter()
        .map(|m| Area::new(m.work_area().position, m.work_area().size))
        .collect();
    let Some(new) = fit(place, &screens) else {
        return Ok(());
    };
    // Setting a size takes a window out of its maximized state.
    let maximized = window.is_maximized()?;
    let (frame_width, frame_height) = (
        outer.width.saturating_sub(inner.width),
        outer.height.saturating_sub(inner.height),
    );
    window.set_size(PhysicalSize {
        width: size(new.width).saturating_sub(frame_width),
        height: size(new.height).saturating_sub(frame_height),
    })?;
    window.set_position(PhysicalPosition {
        x: place_on_axis(new.x),
        y: place_on_axis(new.y),
    })?;
    if maximized {
        window.maximize()?;
    }
    Ok(())
}

/// A rectangle in pixels, in wide numbers so that no sum overflows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Area {
    x: i64,
    y: i64,
    width: i64,
    height: i64,
}

impl Area {
    fn new(position: PhysicalPosition<i32>, size: PhysicalSize<u32>) -> Self {
        Self {
            x: position.x.into(),
            y: position.y.into(),
            width: size.width.into(),
            height: size.height.into(),
        }
    }

    fn shared_with(&self, other: &Self) -> i64 {
        let shared =
            |a: i64, a_len: i64, b: i64, b_len: i64| ((a + a_len).min(b + b_len) - a.max(b)).max(0);
        shared(self.x, self.width, other.x, other.width)
            * shared(self.y, self.height, other.y, other.height)
    }
}

fn size(value: i64) -> u32 {
    value.try_into().unwrap_or_default()
}

fn place_on_axis(value: i64) -> i32 {
    value.try_into().unwrap_or_default()
}

/// What a window may reach over the edge of a screen: Windows counts an invisible frame around it.
const FRAME: i64 = 16;

/// Where the window goes instead, or `None` when it can stay. It can when nine tenths of it are on screens, whichever
/// (it may lie across two of them), and it is not too large for them. Otherwise it goes completely onto the screen it
/// shares most with, or the first one, no larger than that screen.
fn fit(window: Area, screens: &[Area]) -> Option<Area> {
    let touched: Vec<&Area> = screens
        .iter()
        .filter(|s| window.shared_with(s) > 0)
        .collect();
    let seen: i64 = touched.iter().map(|s| window.shared_with(s)).sum();
    let all = window.width * window.height;
    let wide = touched.iter().map(|s| s.width).sum::<i64>() + FRAME;
    let tall = touched.iter().map(|s| s.height).max().unwrap_or_default() + FRAME;
    let fits = window.width <= wide && window.height <= tall;
    if all == 0 || seen == all || (fits && seen * 10 >= all * 9) {
        return None;
    }
    // The first of equals, so the main screen when the window is on none.
    let screen = screens
        .iter()
        .rev()
        .max_by_key(|s| window.shared_with(s))
        .copied()?;
    let (width, height) = (
        window.width.min(screen.width),
        window.height.min(screen.height),
    );
    let on_none = seen == 0;
    let along = |at: i64, len: i64, start: i64, room: i64| {
        if on_none {
            start + (room - len) / 2
        } else {
            at.clamp(start, start + room - len)
        }
    };
    Some(Area {
        x: along(window.x, width, screen.x, screen.width),
        y: along(window.y, height, screen.y, screen.height),
        width,
        height,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tauri::test::mock_builder;
    use wishtory_core::place::APP_ID;

    fn area(x: i64, y: i64, width: i64, height: i64) -> Area {
        Area {
            x,
            y,
            width,
            height,
        }
    }

    /// Every folder Tauri has for an app: the size of the window and the web view's data go into two of them. The sign
    /// that a copy already runs is made from the identifier.
    #[test]
    fn a_copy_with_its_own_folder_shares_nothing_of_the_window() {
        let data = std::env::temp_dir().join(format!("wishtory-window-{}", std::process::id()));
        let place = Place::of(&data);
        let mut context = tauri::generate_context!();
        assert_eq!(context.config().identifier, APP_ID, "the installed one");
        keep_apart(context.config_mut(), &place);
        let app = mock_builder().build(context).unwrap();
        let folders = app.path();
        for folder in [
            folders.app_config_dir(),
            folders.app_data_dir(),
            folders.app_local_data_dir(),
            folders.app_cache_dir(),
            folders.app_log_dir(),
        ] {
            let folder = folder.unwrap();
            assert!(folder.starts_with(&data), "{}", folder.display());
        }
        assert_eq!(app.config().identifier, place.id());
        assert_ne!(app.config().identifier, APP_ID);
        let title = &app.config().app.windows[0].title;
        assert!(title.contains(&*data.to_string_lossy()), "{title}");
        fs::remove_dir_all(data).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn the_web_view_has_no_network_except_the_development_server() {
        let config = || -> Config {
            let context: tauri::Context<tauri::test::MockRuntime> = tauri::generate_context!();
            context.config().clone()
        };
        let mut built = config();
        cut_off(&mut built, false);
        assert!(!built.app.windows.is_empty());
        for window in &built.app.windows {
            let switches = window.additional_browser_args.as_deref().unwrap();
            for switch in [
                r#"--host-resolver-rules="MAP * ~NOTFOUND""#,
                "--webrtc-ip-handling-policy=disable_non_proxied_udp",
                // Naming any switch drops the ones wry sets.
                "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection",
            ] {
                assert!(switches.contains(switch), "{switches}");
            }
        }
        let mut developing = config();
        cut_off(&mut developing, true);
        assert_eq!(developing.app.windows[0].additional_browser_args, None);
    }

    #[test]
    fn the_window_stays_on_the_apps_own_page() {
        let url = |text: &str| Url::parse(text).unwrap();
        let dev = url("http://localhost:1420");
        for own in [
            "tauri://localhost",
            "tauri://localhost/index.html?a=b#/history",
            "http://tauri.localhost/",
        ] {
            assert!(is_own(&url(own), None), "{own}");
        }
        for other in [
            "https://example.com/?data",
            "http://127.0.0.1:18943/leak",
            "http://localhost/",
            "http://localhost:1420/",
            "https://tauri.localhost/",
            "http://tauri.localhost:8080/",
            "http://tauri.localhost.example.com/",
            "http://data@tauri.localhost/",
            "tauri://example.com/",
            "http://art.localhost/enka.network/ui/a.png",
            "file:///etc/passwd",
            "data:text/html,a",
            "blob:tauri://localhost/1",
            "about:blank",
            "javascript:alert(1)",
        ] {
            assert!(!is_own(&url(other), None), "{other}");
        }
        assert!(is_own(
            &url("http://localhost:1420/src/main.ts"),
            Some(&dev)
        ));
        assert!(!is_own(&url("http://localhost:1421/"), Some(&dev)));
    }

    #[test]
    fn a_window_from_a_monitor_that_is_gone_comes_back_on_one_that_is_there() {
        let laptop = area(0, 0, 1920, 1040);
        let left = area(-2560, 0, 2560, 1400);
        for (window, screens, new) in [
            // On a second monitor to the right, on the left, and far above.
            (
                area(2100, 200, 1240, 800),
                &[laptop][..],
                Some(area(340, 120, 1240, 800)),
            ),
            (
                area(-1800, 100, 1240, 800),
                &[laptop],
                Some(area(340, 120, 1240, 800)),
            ),
            // Only a corner is left on the screen, with the title bar out of reach.
            (
                area(1800, -700, 1240, 800),
                &[laptop],
                Some(area(680, 0, 1240, 800)),
            ),
            // It filled a 4K monitor.
            (
                area(0, 0, 3840, 2100),
                &[laptop],
                Some(area(0, 0, 1920, 1040)),
            ),
            // The first start on a small screen: only the last lines are missing, but they stay out of reach.
            (
                area(100, -20, 1240, 839),
                &[area(0, 0, 1440, 800)],
                Some(area(100, 0, 1240, 800)),
            ),
            (
                area(-40, 0, 1240, 700),
                &[area(0, 0, 1152, 820)],
                Some(area(0, 0, 1152, 700)),
            ),
            // The left monitor is still there.
            (area(-1800, 100, 1240, 800), &[laptop, left], None),
            (area(300, 100, 1240, 800), &[laptop, left], None),
            // Across both, and snapped to an edge with the frame Windows does not draw.
            (area(-600, 100, 1240, 800), &[laptop, left], None),
            (area(-7, 0, 974, 1047), &[laptop], None),
            (area(-2567, -7, 4494, 1054), &[laptop, left], None),
            // Partly under the left monitor, which it shares more with.
            (
                area(-1000, 1300, 1240, 800),
                &[laptop, left],
                Some(area(-1240, 600, 1240, 800)),
            ),
            // Nothing is known: leave it to the system.
            (area(0, 0, 0, 0), &[laptop], None),
            (area(2100, 200, 1240, 800), &[], None),
        ] {
            assert_eq!(fit(window, screens), new, "{window:?} on {screens:?}");
        }
    }
}
