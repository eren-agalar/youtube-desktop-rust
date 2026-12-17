use super::*;

// Leave the entire client area for YouTube. Secondary commands live in
// the native window menu, available from the title bar or Alt+Space.
pub unsafe fn init(hwnd: HWND, a: &App) {
    let dark = 1i32;
    DwmSetWindowAttribute(
        hwnd,
        DWMWA_USE_IMMERSIVE_DARK_MODE as _,
        &dark as *const _ as _,
        4,
    );
    let menu = GetSystemMenu(hwnd, 0);
    for (id, label) in [
        (SC_RESTORE, "&Restore"),
        (SC_MOVE, "&Move"),
        (SC_SIZE, "&Size"),
        (SC_MINIMIZE, "Mi&nimize"),
        (SC_MAXIMIZE, "Ma&ximize"),
        (SC_CLOSE, "Minimize to &taskbar"),
    ] {
        ModifyMenuW(
            menu,
            id,
            MF_BYCOMMAND | MF_STRING,
            id as usize,
            wide(label).as_ptr(),
        );
    }
    AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
    for (id, label) in [
        (BACK, "Back\tAlt+Left"),
        (FORWARD, "Forward\tAlt+Right"),
        (RELOAD, "Reload\tF5"),
        (HOME, "YouTube home"),
        (MAXIMIZE, "Full screen\tF11"),
        (PLAYER, "Compact player"),
        (ECO, "Memory saver"),
        (SLEEP, "Sleep and minimize"),
        (EXIT_APP, "Exit\tAlt+F4"),
    ] {
        AppendMenuW(menu, MF_STRING, id as usize, wide(label).as_ptr());
    }
    update(hwnd, a);
}
pub unsafe fn update(hwnd: HWND, a: &App) {
    let menu = GetSystemMenu(hwnd, 0);
    CheckMenuItem(
        menu,
        ECO as u32,
        if a.eco() { MF_CHECKED } else { MF_UNCHECKED },
    );
    let (flags, text) = match a.mode.get() {
        Some(true) => (MF_ENABLED, w!("Open on YouTube")),
        Some(false) => (MF_ENABLED, w!("Compact player")),
        None => (MF_GRAYED, w!("Compact player")),
    };
    ModifyMenuW(
        menu,
        PLAYER as u32,
        MF_BYCOMMAND | MF_STRING | flags,
        PLAYER as usize,
        text,
    );
}
pub unsafe fn bounds(hwnd: HWND) -> wry::Rect {
    let mut r = RECT::default();
    GetClientRect(hwnd, &mut r);
    web::bounds(r.right, r.bottom)
}
pub unsafe fn layout(hwnd: HWND, a: &App) {
    // Resizing to the minimized client rect would collapse the player.
    if IsIconic(hwnd) != 0 {
        return;
    }
    if let Some(view) = a.browser() {
        let _ = view.set_bounds(bounds(hwnd));
    }
}
pub unsafe fn paint(hwnd: HWND) {
    let mut ps = PAINTSTRUCT::default();
    let dc = BeginPaint(hwnd, &mut ps);
    let brush = CreateSolidBrush(0x0f0f0f);
    FillRect(dc, &ps.rcPaint, brush);
    DeleteObject(brush);
    EndPaint(hwnd, &ps);
}
