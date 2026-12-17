use super::*;
use raw_window_handle::{
    HandleError, HasWindowHandle, RawWindowHandle, Win32WindowHandle, WindowHandle,
};
use std::num::NonZeroIsize;
use url::Url;
use webview2_com::{
    AcceleratorKeyPressedEventHandler, ContainsFullScreenElementChangedEventHandler,
    Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN, COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN,
    },
};
use wry::{NewWindowResponse, Theme, WebViewBuilder, WebViewBuilderExtWindows};

pub const HOME: &str = "https://www.youtube.com/?hl=en";

// Request English on app-initiated pages without changing account preferences.
pub fn english(url: &str) -> String {
    let Ok(mut u) = Url::parse(url) else {
        return url.to_owned();
    };
    if !youtube(&u) || u.host_str() == Some("consent.youtube.com") {
        return url.to_owned();
    }
    if u.query_pairs().any(|(k, _)| k == "hl") {
        let params: Vec<_> = u
            .query_pairs()
            .filter(|(k, _)| k != "hl")
            .map(|(k, v)| (k.into_owned(), v.into_owned()))
            .collect();
        u.query_pairs_mut().clear().extend_pairs(params);
    }
    u.query_pairs_mut().append_pair("hl", "en");
    u.into()
}
fn youtube(u: &Url) -> bool {
    u.scheme() == "https"
        && u.username().is_empty()
        && u.password().is_none()
        && u.port().is_none()
        && matches!(
            u.host_str(),
            Some(
                "youtube.com"
                    | "www.youtube.com"
                    | "m.youtube.com"
                    | "music.youtube.com"
                    | "youtu.be"
                    | "consent.youtube.com"
            )
        )
}
fn allowed(s: &str) -> bool {
    Url::parse(s).is_ok_and(|u| {
        youtube(&u)
            || (u.scheme() == "https"
                && u.port().is_none()
                && u.username().is_empty()
                && u.password().is_none()
                && matches!(
                    u.host_str(),
                    Some("accounts.google.com" | "consent.google.com")
                ))
    })
}
pub fn destination(input: &str) -> Option<String> {
    let q = input.trim();
    if q.is_empty() {
        return Some(HOME.into());
    }
    let url = if q.contains("://") {
        Url::parse(q).ok()
    } else {
        Url::parse(&format!("https://{q}")).ok().filter(youtube)
    };
    if let Some(mut u) = url {
        if u.scheme() == "http" {
            u.set_scheme("https").ok()?;
        }
        return youtube(&u).then(|| u.into());
    }
    if q.contains("://") {
        return None;
    }
    let mut u = Url::parse("https://www.youtube.com/results").unwrap();
    u.query_pairs_mut().append_pair("search_query", q);
    Some(u.into())
}
pub fn last_url(view: &WebView) -> Option<String> {
    let u = Url::parse(&view.url().ok()?).ok()?;
    (youtube(&u) && u.host_str() != Some("consent.youtube.com")).then(|| u.into())
}

struct Parent(HWND);
impl HasWindowHandle for Parent {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        let hwnd = NonZeroIsize::new(self.0 as isize).ok_or(HandleError::Unavailable)?;
        // Parent is valid on the UI thread until the owned child is closed.
        unsafe {
            Ok(WindowHandle::borrow_raw(RawWindowHandle::Win32(
                Win32WindowHandle::new(hwnd),
            )))
        }
    }
}
pub fn bounds(w: i32, h: i32, top: i32) -> wry::Rect {
    wry::Rect {
        position: wry::dpi::PhysicalPosition::new(0, top).into(),
        size: wry::dpi::PhysicalSize::new(w.max(1) as u32, (h - top).max(1) as u32).into(),
    }
}
// Wry otherwise inherits the OS display language. Use a dedicated English
// WebView2 environment without changing Windows or the user's other browsers.
unsafe fn environment(
    dir: &std::path::Path,
    eco: bool,
) -> Result<
    webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Environment,
    Box<dyn std::error::Error>,
> {
    use webview2_com::{
        CoreWebView2EnvironmentOptions, CreateCoreWebView2EnvironmentCompletedHandler,
        Microsoft::Web::WebView2::Win32::{
            CreateCoreWebView2EnvironmentWithOptions, ICoreWebView2EnvironmentOptions,
        },
    };
    let options = CoreWebView2EnvironmentOptions::default();
    options.set_language("en-US".into());
    let mut args = String::from("--autoplay-policy=no-user-gesture-required");
    if eco {
        args.push_str(" --disable-gpu");
    }
    options.set_additional_browser_arguments(args);
    let (send, recv) = std::sync::mpsc::channel();
    let handler =
        CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(move |status, env| {
            let _ = send.send((status, env));
            Ok(())
        }));
    CreateCoreWebView2EnvironmentWithOptions(
        windows::core::PCWSTR::null(),
        &windows::core::HSTRING::from(dir),
        &ICoreWebView2EnvironmentOptions::from(options),
        &handler,
    )?;
    let (status, env) = webview2_com::wait_with_pump(recv)?;
    status?;
    env.ok_or_else(|| "WebView2 did not create a browser environment.".into())
}
// Keep WebView2's normal link menu and insert a native tab command.
unsafe fn link_menu(v: &WebView, hwnd: HWND, id: usize) -> windows::core::Result<()> {
    use webview2_com::{
        take_pwstr, ContextMenuRequestedEventHandler, CustomItemSelectedEventHandler,
        Microsoft::Web::WebView2::Win32::{
            ICoreWebView2Environment9, ICoreWebView2_11,
            COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_COMMAND,
        },
    };
    use windows::core::{Interface, BOOL, PWSTR};
    let env = v.environment().cast::<ICoreWebView2Environment9>()?;
    let core = v.webview().cast::<ICoreWebView2_11>()?;
    core.add_ContextMenuRequested(
        &ContextMenuRequestedEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args else { return Ok(()) };
            let target = args.ContextMenuTarget()?;
            let mut has = BOOL::default();
            target.HasLinkUri(&mut has)?;
            if !has.as_bool() {
                return Ok(());
            }
            let mut raw = PWSTR::null();
            target.LinkUri(&mut raw)?;
            let link = take_pwstr(raw);
            if !Url::parse(&link).is_ok_and(|u| youtube(&u)) {
                return Ok(());
            }
            target.HasLinkText(&mut has)?;
            let title = if has.as_bool() {
                let mut t = PWSTR::null();
                target.LinkText(&mut t)?;
                take_pwstr(t)
            } else {
                String::new()
            };
            let item = env.CreateContextMenuItem(
                windows::core::w!("Open link in new tab"),
                None,
                COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_COMMAND,
            )?;
            item.add_CustomItemSelected(
                &CustomItemSelectedEventHandler::create(Box::new(move |_, _| {
                    tabs::background(hwnd, id, link.clone(), &title);
                    Ok(())
                })),
                &mut 0,
            )?;
            args.MenuItems()?.InsertValueAtIndex(0, &item)
        })),
        &mut 0,
    )
}

pub unsafe fn create(
    hwnd: HWND,
    url: String,
    rect: wry::Rect,
    eco: bool,
    id: usize,
    shared: Option<&WebView>,
) -> Result<WebView, Box<dyn std::error::Error>> {
    let env = if let Some(v) = shared {
        v.environment()
    } else {
        let dir = std::env::current_exe()?
            .parent()
            .unwrap()
            .join("YouTubeData");
        std::fs::create_dir_all(&dir)?;
        environment(&dir, eco)?
    };
    let v = WebViewBuilder::new()
        .with_environment(env)
        .with_bounds(rect)
        .with_theme(Theme::Dark)
        .with_background_color((15, 15, 15, 255))
        .with_devtools(false)
        .with_general_autofill_enabled(false)
        .with_navigation_handler(|s| allowed(&s))
        .with_initialization_script(include_str!("tabs.js"))
        .with_ipc_handler(move |request| {
            if !Url::parse(&request.uri().to_string()).is_ok_and(|u| youtube(&u)) {
                return;
            }
            let body = request.body();
            if body == "playing" {
                PostMessageW(hwnd, PLAYING, id, 0);
            } else if let Some((link, title)) = body.split_once('\n') {
                if link.len() <= 8192 && Url::parse(link).is_ok_and(|u| youtube(&u)) {
                    tabs::background(hwnd, id, link.into(), title);
                }
            }
        })
        .with_document_title_changed_handler(move |title| {
            APP.with(|a| a.tabs.borrow_mut().title(id, &title));
            InvalidateRect(hwnd, std::ptr::null(), 0);
        })
        .with_new_window_req_handler(move |s, _| {
            if allowed(&s) {
                tabs::background(hwnd, id, s, "YouTube");
            }
            NewWindowResponse::Deny
        })
        .build_as_child(&Parent(hwnd))?;
    // Older runtimes still support middle-click and Ctrl+click.
    let _ = link_menu(&v, hwnd, id);
    let mut token = 0;
    // Apply the app identity at request time, including retries and history navigation.
    let core = v.webview();
    core.AddWebResourceRequestedFilter(
        windows::core::w!("https://www.youtube.com/embed/*"),
        webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT,
    )?;
    core.add_WebResourceRequested(
        &webview2_com::WebResourceRequestedEventHandler::create(Box::new(move |_, args| {
            if let Some(args) = args {
                args.Request()?.Headers()?.SetHeader(
                    windows::core::w!("Referer"),
                    windows::core::w!("https://local.youtube.desktop/"),
                )?;
            }
            Ok(())
        })),
        &mut token,
    )?;
    v.webview().add_SourceChanged(
        &webview2_com::SourceChangedEventHandler::create(Box::new(move |_, _| {
            PostMessageW(hwnd, SOURCE, id, 0);
            Ok(())
        })),
        &mut token,
    )?;
    v.webview().add_ContainsFullScreenElementChanged(
        &ContainsFullScreenElementChangedEventHandler::create(Box::new(move |sender, _| {
            if let Some(core) = sender {
                let mut full = windows::core::BOOL::default();
                core.ContainsFullScreenElement(&mut full)?;
                PostMessageW(hwnd, FULL, full.as_bool() as usize, id as isize);
            }
            Ok(())
        })),
        &mut token,
    )?;
    v.controller().add_AcceleratorKeyPressed(
        &AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args| {
            if let Some(args) = args {
                let mut key = 0;
                let mut kind = COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN;
                args.KeyEventKind(&mut kind)?;
                args.VirtualKey(&mut key)?;
                if kind == COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN
                    && GetKeyState(VK_CONTROL as i32) < 0
                    && GetKeyState(VK_MENU as i32) >= 0
                {
                    let command = match key as u16 {
                        VK_T => NEW_TAB,
                        VK_W => CLOSE_TAB,
                        VK_TAB if GetKeyState(VK_SHIFT as i32) < 0 => PREV_TAB,
                        VK_TAB => NEXT_TAB,
                        _ => 0,
                    };
                    if command != 0 {
                        args.SetHandled(true)?;
                        PostMessageW(hwnd, WM_COMMAND, command as usize, 0);
                    }
                }
                if kind == COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN
                    && key == VK_F4 as u32
                    && GetKeyState(VK_MENU as i32) < 0
                {
                    args.SetHandled(true)?;
                    PostMessageW(hwnd, QUIT_APP, 0, 0);
                }
                if kind == COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN && key == VK_F11 as u32 {
                    args.SetHandled(true)?;
                    PostMessageW(hwnd, WM_COMMAND, MAXIMIZE as usize, 0);
                }
            }
            Ok(())
        })),
        &mut token,
    )?;
    v.load_url(&english(&url))?;
    Ok(v)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn search() {
        let q = "lake & sunset + 4K";
        let u = Url::parse(&destination(q).unwrap()).unwrap();
        assert_eq!(u.path(), "/results");
        assert_eq!(u.query_pairs().next().unwrap().1, q);
        assert_eq!(destination("  ").unwrap(), HOME);
    }
    #[test]
    fn links() {
        assert_eq!(
            destination("youtu.be/ABC?t=34").unwrap(),
            "https://youtu.be/ABC?t=34"
        );
        assert_eq!(
            destination("http://youtube.com/watch?v=test").unwrap(),
            "https://youtube.com/watch?v=test"
        );
        assert!(allowed(HOME));
        assert!(allowed("https://music.youtube.com/"));
    }
    #[test]
    fn english_interface() {
        assert_eq!(english(HOME), HOME);
        assert_eq!(
            english("https://www.youtube.com/watch?v=test&hl=fr#t"),
            "https://www.youtube.com/watch?v=test&hl=en#t"
        );
        assert_eq!(
            english("https://www.youtube.com/embed/test?start=30"),
            "https://www.youtube.com/embed/test?start=30&hl=en"
        );
        let account = "https://accounts.google.com/";
        assert_eq!(english(account), account);
    }
    #[test]
    fn unrelated_links() {
        for s in [
            "https://youtube.com.invalid/watch",
            "https://youtube.com@invalid.org/",
            "file:///test",
            "https://www.youtube.com:8080/",
            "javascript:alert(1)",
        ] {
            assert!(!allowed(s));
        }
        assert!(destination("https://example.com/").is_none());
    }
}
