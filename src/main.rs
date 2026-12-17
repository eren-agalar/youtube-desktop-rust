#![windows_subsystem = "windows"]
mod player;
mod tabs;
mod ui;
mod web;
use std::{
    cell::{Cell, RefCell},
    ptr::null_mut,
    rc::Rc,
};
use windows_sys::{
    w,
    Win32::{
        Foundation::*,
        Graphics::{Dwm::*, Gdi::*},
        System::{Com::*, LibraryLoader::GetModuleHandleW},
        UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};
use wry::{MemoryUsageLevel, WebView, WebViewExtWindows};

// WM_SYSCOMMAND reserves the low four bits.
const BACK: i32 = 0x1000;
const FORWARD: i32 = 0x1010;
const RELOAD: i32 = 0x1020;
const HOME: i32 = 0x1030;
const MAXIMIZE: i32 = 0x1040;
const PLAYER: i32 = 0x1050;
const ECO: i32 = 0x1060;
const SLEEP: i32 = 0x1070;
const EXIT_APP: i32 = 0x1080;
const MAX_TABS: usize = 64;
const NEW_TAB: i32 = 0x1090;
const CLOSE_TAB: i32 = 0x10a0;
const NEXT_TAB: i32 = 0x10b0;
const PREV_TAB: i32 = 0x10c0;
const TABS_CHANGED: u32 = WM_APP + 7;
const PLAYING: u32 = WM_APP + 8;
const ECO_TIMER: usize = usize::MAX - 1;
const WAKE: u32 = WM_APP + 6;
const QUIT_APP: u32 = WM_APP + 5;
const POSITION: u32 = WM_APP + 4;
const SOURCE: u32 = WM_APP + 3;
const FULL: u32 = WM_APP + 1;

// WebView2 pumps nested Windows messages while starting. Keep state on this
// thread and never hold a RefCell borrow while calling Windows or the browser.
#[derive(Default)]
struct App {
    tabs: RefCell<tabs::Tabs>,
    loading: Cell<bool>,
    quit_pending: Cell<bool>,
    hardware: Cell<bool>,
    low_active: Cell<bool>,
    mode: Cell<Option<bool>>,
    playing: Cell<Option<usize>>,
    sequence: Cell<usize>,
    transition: Cell<Option<(usize, i32)>>,
    previous: RefCell<Option<String>>,
    restore: Cell<Option<WINDOWPLACEMENT>>,
}
thread_local! {static APP:App=App::default();}
impl App {
    fn browser(&self) -> Option<Rc<WebView>> {
        self.tabs.borrow().active().view.clone()
    }
    fn active_id(&self) -> usize {
        self.tabs.borrow().active().id
    }
    fn eco(&self) -> bool {
        !self.hardware.get()
    }
    fn full(&self) -> bool {
        self.restore.get().is_some()
    }
    fn online(&self) -> bool {
        self.loading.get() || self.browser().is_some()
    }
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
unsafe fn message(hwnd: HWND, s: &str) {
    MessageBoxW(
        hwnd,
        wide(s).as_ptr(),
        w!("YouTube"),
        MB_OK | MB_ICONINFORMATION,
    );
}
unsafe fn full_screen(hwnd: HWND, a: &App, yes: bool) {
    if yes == a.full() {
        return;
    }
    let flags = SWP_FRAMECHANGED | SWP_NOOWNERZORDER | SWP_NOZORDER;
    if yes {
        let mut place = WINDOWPLACEMENT {
            length: size_of::<WINDOWPLACEMENT>() as u32,
            ..Default::default()
        };
        let mut m = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetWindowPlacement(hwnd, &mut place) == 0
            || GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut m) == 0
        {
            return;
        }
        a.restore.set(Some(place));
        SetWindowLongW(
            hwnd,
            GWL_STYLE,
            GetWindowLongW(hwnd, GWL_STYLE) & !(WS_OVERLAPPEDWINDOW as i32),
        );
        let r = m.rcMonitor;
        SetWindowPos(
            hwnd,
            null_mut(),
            r.left,
            r.top,
            r.right - r.left,
            r.bottom - r.top,
            flags,
        );
    } else if let Some(place) = a.restore.take() {
        SetWindowLongW(
            hwnd,
            GWL_STYLE,
            GetWindowLongW(hwnd, GWL_STYLE) | WS_OVERLAPPEDWINDOW as i32,
        );
        SetWindowPlacement(hwnd, &place);
        SetWindowPos(
            hwnd,
            null_mut(),
            0,
            0,
            0,
            0,
            flags | SWP_NOMOVE | SWP_NOSIZE,
        );
    }
    ui::layout(hwnd, a);
}
unsafe fn start(hwnd: HWND, a: &App, url: String) {
    if a.online() {
        return;
    }
    a.loading.set(true);
    ui::layout(hwnd, a);
    UpdateWindow(hwnd);
    let rect = ui::bounds(hwnd, a);
    let shared = a
        .tabs
        .borrow()
        .items
        .iter()
        .find_map(|tab| tab.view.clone());
    let id = a.active_id();
    a.tabs.borrow_mut().active_mut().url = url.clone();
    let result = web::create(hwnd, url, rect, a.eco(), id, shared.as_deref());
    drop(shared);
    a.loading.set(false);
    if a.quit_pending.take() {
        drop(result);
        PostMessageW(hwnd, QUIT_APP, 0, 0);
        return;
    }
    match result {
        Ok(v) => {
            let v = Rc::new(v);
            a.tabs.borrow_mut().active_mut().view = Some(v.clone());
            PostMessageW(hwnd, SOURCE, id, 0);
            ui::layout(hwnd, a);
            if IsIconic(hwnd) == 0 {
                let _ = v.focus();
            }
        }
        Err(e) => {
            ui::layout(hwnd, a);
            message(hwnd,&format!("Could not open YouTube. Check that Microsoft Edge WebView2 is installed and the application folder is writable.\n\n{e}"));
            if a.tabs.borrow().items.len() > 1 {
                let index = a.tabs.borrow().current;
                tabs::select(hwnd, a, index, true);
            } else {
                PostMessageW(hwnd, QUIT_APP, 0, 0);
            }
        }
    }
}
// A one-shot read before sleep or mode changes avoids polling the player.
unsafe fn request_position(hwnd: HWND, a: &App, v: &WebView, id: i32) {
    if a.transition.get().is_some() {
        return;
    }
    let seq = ((a.sequence.get() + 1) % ECO_TIMER).max(1);
    a.sequence.set(seq);
    a.transition.set(Some((seq, id)));
    let h = hwnd as usize;
    let js="(()=>{const v=document.querySelector('video');return v && Number.isFinite(v.duration) && !document.querySelector('.ad-showing') ? Math.floor(v.currentTime):0})()";
    if a.mode.get().is_none()
        || SetTimer(hwnd, seq, 500, None) == 0
        || v.evaluate_script_with_callback(js, move |s| {
            let seconds = s.parse::<u32>().unwrap_or_default();
            PostMessageW(h as HWND, POSITION, seq, seconds as isize);
        })
        .is_err()
    {
        PostMessageW(hwnd, POSITION, seq, 0);
    }
}
unsafe fn transition(hwnd: HWND, a: &App, seq: usize, time: u32) {
    let Some((ticket, id)) = a.transition.get() else {
        return;
    };
    if ticket != seq {
        return;
    }
    KillTimer(hwnd, seq);
    a.transition.set(None);
    let Some(v) = a.browser() else { return };
    let current = web::last_url(&v);
    let mut next = None;
    if id == PLAYER {
        let Some(target) = current.as_deref().and_then(player::switch) else {
            return;
        };
        let target = player::at_time(target, time);
        if !player::embedded(&target) {
            let _ = v.load_url(&web::english(&target));
            return;
        }
        // A fresh controller releases the full page's DOM, JS heap and history.
        next = Some(target);
    }
    if id == ECO {
        a.hardware.set(!a.hardware.get());
        next = Some(
            current
                .clone()
                .map(|s| player::at_time(s, time))
                .unwrap_or_else(|| web::HOME.into()),
        );
    }
    KillTimer(hwnd, ECO_TIMER);
    a.low_active.set(false);
    a.mode.set(None);
    full_screen(hwnd, a, false);
    ui::update(hwnd, a);
    if id == SLEEP || id == ECO {
        let others = a.tabs.borrow_mut().unload_others();
        drop(others);
    }
    if id != PLAYER || a.playing.get() == Some(a.active_id()) {
        a.playing.set(None);
    }
    let old = a.tabs.borrow_mut().active_mut().view.take();
    drop(old);
    drop(v);
    if let Some(url) = next {
        start(hwnd, a, url);
    } else {
        // Sleep is a separate explicit action. The X button never takes this path.
        a.previous.replace(Some(
            current
                .map(|s| player::at_time(s, time))
                .unwrap_or_else(|| web::HOME.into()),
        ));
        ShowWindow(hwnd, SW_MINIMIZE);
    }
}
// Only the current tab can take playback from another tab. A late event
// from a hidden page must not interrupt the new player.
unsafe fn playing(a: &App, id: usize) {
    if a.playing.get() == Some(id) || a.tabs.borrow().view(id).is_none() {
        return;
    }
    let pause = if id == a.active_id() {
        a.playing.replace(Some(id))
    } else {
        Some(id)
    };
    if let Some(id) = pause {
        let target = a.tabs.borrow().view(id);
        if let Some(view) = target {
            let _ = view.evaluate_script(
                "document.querySelectorAll('video,audio').forEach(m=>{if(!m.paused)m.pause()})",
            );
        }
    }
}

unsafe fn action(hwnd: HWND, a: &App, id: i32) {
    if id == EXIT_APP {
        PostMessageW(hwnd, QUIT_APP, 0, 0);
        return;
    }
    if a.loading.get() || a.transition.get().is_some() || !a.online() {
        return;
    }
    if (NEW_TAB..=PREV_TAB).contains(&id) {
        let index = match id {
            NEW_TAB => {
                if a.tabs.borrow().items.len() >= MAX_TABS {
                    message(hwnd, "Close a tab before opening another one.");
                    return;
                }
                a.tabs.borrow_mut().add(web::HOME.into(), "YouTube")
            }
            CLOSE_TAB => a.tabs.borrow().current,
            _ => a.tabs.borrow().adjacent(id == PREV_TAB),
        };
        tabs::select(hwnd, a, index, id == CLOSE_TAB);
        return;
    }
    if let Some(v) = a.browser() {
        match id {
            BACK => {
                let _ = v.webview().GoBack();
            }
            FORWARD => {
                let _ = v.webview().GoForward();
            }
            RELOAD => {
                let _ = v.reload();
            }
            HOME => {
                let _ = v.load_url(web::HOME);
            }
            MAXIMIZE => {
                full_screen(hwnd, a, !a.full());
            }
            PLAYER | SLEEP | ECO => request_position(hwnd, a, &v, id),
            _ => return,
        }
        let _ = v.focus();
    }
}
unsafe extern "system" fn procedure(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    APP.with(|a| {
        match msg {
            WM_CREATE => ui::init(hwnd, a),
            WM_GETMINMAXINFO => {
                let m = &mut *(lp as *mut MINMAXINFO);
                let dpi = GetDpiForWindow(hwnd).max(96) as i32;
                m.ptMinTrackSize = POINT {
                    x: 590 * dpi / 96,
                    y: 490 * dpi / 96,
                };
            }
            WM_DPICHANGED => {
                let r = &*(lp as *const RECT);
                SetWindowPos(
                    hwnd,
                    null_mut(),
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
            WM_SIZE => {
                if wp != SIZE_MINIMIZED as usize {
                    ui::layout(hwnd, a);
                    if a.previous.borrow().is_some() {
                        PostMessageW(hwnd, WAKE, 0, 0);
                    }
                }
                // Keep the existing controller, its visibility and its last size on
                // minimize. Never start a paused video or manufacture play events.
            }
            WAKE => {
                if IsIconic(hwnd) == 0 && !a.online() {
                    if let Some(url) = a.previous.take() {
                        start(hwnd, a, url);
                    }
                }
            }
            WM_SETFOCUS => {
                if let Some(v) = a.browser() {
                    let _ = v.focus();
                }
            }
            WM_SYSCOMMAND if (BACK..=PREV_TAB).contains(&((wp & 0xfff0) as i32)) => {
                PostMessageW(hwnd, WM_COMMAND, wp & 0xfff0, 0);
            }
            WM_COMMAND if (wp >> 16) == 0 => action(hwnd, a, (wp & 0xffff) as i32),
            POSITION => transition(hwnd, a, wp, lp as u32),
            WM_TIMER if wp == ECO_TIMER => {
                KillTimer(hwnd, ECO_TIMER);
                if a.eco() && a.mode.get() == Some(true) {
                    if let Some(view) = a.browser() {
                        a.low_active
                            .set(view.set_memory_usage_level(MemoryUsageLevel::Low).is_ok());
                    }
                }
            }
            WM_TIMER if a.transition.get().is_some_and(|(seq, _)| seq == wp) => {
                transition(hwnd, a, wp, 0)
            }
            SOURCE => {
                let target = a.tabs.borrow().view(wp);
                if let Some(v) = target {
                    let url = web::last_url(&v);
                    if let Some(tab) = a.tabs.borrow_mut().items.iter_mut().find(|t| t.id == wp) {
                        tab.url = url.clone().unwrap_or_else(|| web::HOME.into());
                    }
                    if wp != a.active_id() {
                        return 0;
                    }
                    let mode = url
                        .filter(|s| player::switch(s).is_some())
                        .map(|s| player::embedded(&s));
                    if a.mode.replace(mode) != mode {
                        KillTimer(hwnd, ECO_TIMER);
                        if a.low_active.replace(false) {
                            let _ = v.set_memory_usage_level(MemoryUsageLevel::Normal);
                        }
                        // Allow startup and initial video decoding to settle before
                        // asking WebView2 once for a smaller resident footprint.
                        if mode == Some(true) && a.eco() {
                            SetTimer(hwnd, ECO_TIMER, 12_000, None);
                        }
                        ui::update(hwnd, a);
                    }
                }
            }
            TABS_CHANGED => {
                ui::update(hwnd, a);
                InvalidateRect(hwnd, std::ptr::null(), 0);
            }
            PLAYING => playing(a, wp),
            WM_LBUTTONUP | WM_MBUTTONUP => ui::click(
                hwnd,
                a,
                lp as i16 as i32,
                (lp >> 16) as i16 as i32,
                msg == WM_MBUTTONUP,
            ),
            FULL if a.browser().is_some() && lp as usize == a.active_id() => {
                full_screen(hwnd, a, wp != 0)
            }
            WM_ERASEBKGND => return 1,
            WM_PAINT => ui::paint(hwnd, a),
            WM_SYSCOMMAND
                if (wp as u32 & 0xfff0) == SC_CLOSE && GetKeyState(VK_MENU as i32) < 0 =>
            {
                PostMessageW(hwnd, QUIT_APP, 0, 0);
            }
            WM_CLOSE => {
                // The title-bar X keeps the existing window and WebView alive.
                // Closing an already minimized window from the taskbar exits.
                if IsIconic(hwnd) != 0 || GetKeyState(VK_MENU as i32) < 0 {
                    PostMessageW(hwnd, QUIT_APP, 0, 0);
                } else {
                    ShowWindow(hwnd, SW_MINIMIZE);
                }
            }
            QUIT_APP => {
                if a.loading.get() {
                    a.quit_pending.set(true);
                } else {
                    let old = a.tabs.take();
                    drop(old);
                    DestroyWindow(hwnd);
                }
            }
            WM_DESTROY => {
                PostQuitMessage(0);
            }
            _ => return DefWindowProcW(hwnd, msg, wp, lp),
        }
        0
    })
}
fn main() {
    unsafe {
        // Use English for Windows-provided controls when English resources exist.
        windows_sys::Win32::Globalization::SetThreadUILanguage(0x0409);
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        CoInitializeEx(null_mut(), COINIT_APARTMENTTHREADED as u32);
        let instance = GetModuleHandleW(std::ptr::null());
        let class = w!("LocalYouTubeDesktopWindow");
        let wc = WNDCLASSW {
            hInstance: instance,
            lpfnWndProc: Some(procedure),
            lpszClassName: class,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hIcon: LoadIconW(instance, 1usize as _),
            style: CS_HREDRAW | CS_VREDRAW,
            ..Default::default()
        };
        RegisterClassW(&wc);
        let dpi = GetDpiForSystem() as i32;
        let mut r = RECT::default();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut r as *mut _ as _, 0);
        let (w, h) = (
            (1120 * dpi / 96).min(r.right - r.left),
            (740 * dpi / 96).min(r.bottom - r.top),
        );
        let hwnd = CreateWindowExW(
            0,
            class,
            w!("YouTube"),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            (r.left + r.right - w) / 2,
            (r.top + r.bottom - h) / 2,
            w,
            h,
            null_mut(),
            null_mut(),
            instance,
            null_mut(),
        );
        if hwnd.is_null() {
            message(null_mut(), "YouTube could not start.");
            return;
        }
        ShowWindow(hwnd, SW_SHOW);
        let url = std::env::args()
            .nth(1)
            .and_then(|s| web::destination(&s))
            .map(player::direct)
            .unwrap_or_else(|| web::HOME.into());
        APP.with(|a| start(hwnd, a, url));
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            if msg.message == WM_SYSKEYDOWN
                && msg.wParam == VK_F4 as usize
                && GetKeyState(VK_MENU as i32) < 0
            {
                PostMessageW(hwnd, QUIT_APP, 0, 0);
                continue;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        CoUninitialize();
    }
}
