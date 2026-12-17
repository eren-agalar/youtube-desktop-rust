use super::*;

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
        (NEW_TAB, "New tab\tCtrl+T"),
        (CLOSE_TAB, "Close tab\tCtrl+W"),
        (NEXT_TAB, "Next tab\tCtrl+Tab"),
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
    let multiple = a.tabs.borrow().items.len() > 1;
    for id in [CLOSE_TAB, NEXT_TAB] {
        EnableMenuItem(
            menu,
            id as u32,
            if multiple { MF_ENABLED } else { MF_GRAYED },
        );
    }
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

struct Strip {
    dpi: i32,
    width: i32,
    height: i32,
    first: usize,
    shown: usize,
    tab: i32,
    overflow: bool,
}
impl Strip {
    fn px(&self, n: i32) -> i32 {
        (n * self.dpi + 48) / 96
    }
    fn new(width: i32, dpi: i32, count: usize, active: usize, full: bool) -> Self {
        let mut s = Self {
            dpi,
            width,
            height: 0,
            first: 0,
            shown: 0,
            tab: 0,
            overflow: false,
        };
        if full {
            return s;
        }
        s.height = s.px(38);
        s.overflow = width - s.px(54) < s.px(114) * count as i32;
        let area = width - s.px(if s.overflow { 122 } else { 54 });
        s.shown = count.min((area / s.px(114)).max(1) as usize);
        s.first = (active + 1).saturating_sub(s.shown);
        s.tab = (area / s.shown as i32).clamp(1, s.px(232));
        s
    }
    fn left(&self, index: usize) -> i32 {
        self.px(7) + index as i32 * self.tab
    }
}
unsafe fn strip(hwnd: HWND, a: &App) -> Strip {
    let mut r = RECT::default();
    GetClientRect(hwnd, &mut r);
    let dpi = GetDpiForWindow(hwnd).max(96) as i32;
    let tabs = a.tabs.borrow();
    Strip::new(r.right, dpi, tabs.items.len(), tabs.current, a.full())
}
pub unsafe fn bounds(hwnd: HWND, a: &App) -> wry::Rect {
    let mut r = RECT::default();
    GetClientRect(hwnd, &mut r);
    web::bounds(r.right, r.bottom, strip(hwnd, a).height)
}
pub unsafe fn layout(hwnd: HWND, a: &App) {
    if IsIconic(hwnd) != 0 {
        return;
    }
    if let Some(view) = a.browser() {
        let _ = view.set_bounds(bounds(hwnd, a));
    }
    InvalidateRect(hwnd, std::ptr::null(), 0);
}
pub unsafe fn click(hwnd: HWND, a: &App, x: i32, y: i32, middle: bool) {
    let s = strip(hwnd, a);
    if y < 0 || y >= s.height || x < s.left(0) {
        return;
    }
    let col = ((x - s.left(0)) / s.tab) as usize;
    if col < s.shown {
        let close = middle || (x >= s.left(col + 1) - s.px(30) && a.tabs.borrow().items.len() > 1);
        tabs::select(hwnd, a, s.first + col, close);
    } else if !middle {
        let offset = x - s.left(s.shown);
        if offset < s.px(36) {
            action(hwnd, a, NEW_TAB);
        } else if s.overflow && x >= s.width - s.px(72) {
            action(
                hwnd,
                a,
                if x < s.width - s.px(38) {
                    PREV_TAB
                } else {
                    NEXT_TAB
                },
            );
        }
    }
}

unsafe fn fill(dc: HDC, r: RECT, color: u32) {
    let brush = CreateSolidBrush(color);
    FillRect(dc, &r, brush);
    DeleteObject(brush);
}
pub unsafe fn paint(hwnd: HWND, a: &App) {
    let mut ps = PAINTSTRUCT::default();
    let dc = BeginPaint(hwnd, &mut ps);
    let s = strip(hwnd, a);
    fill(dc, ps.rcPaint, 0x0f0f0f);
    if s.height > 0 && s.width > 0 {
        let mem = CreateCompatibleDC(dc);
        let bitmap = CreateCompatibleBitmap(dc, s.width, s.height);
        let old = SelectObject(mem, bitmap);
        let p = |n| s.px(n);
        let rect = |left, top, right, bottom| RECT {
            left,
            top,
            right,
            bottom,
        };
        fill(mem, rect(0, 0, s.width, s.height), 0x171717);
        SetBkMode(mem, TRANSPARENT as i32);
        let font = CreateFontW(
            -p(13),
            0,
            0,
            0,
            FW_MEDIUM as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            0,
            0,
            CLEARTYPE_QUALITY as u32,
            0,
            w!("Segoe UI"),
        );
        let icons = CreateFontW(
            -p(18),
            0,
            0,
            0,
            FW_NORMAL as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            0,
            0,
            CLEARTYPE_QUALITY as u32,
            0,
            w!("Segoe UI"),
        );
        let old_font = SelectObject(mem, font);
        let old_pen = SelectObject(mem, GetStockObject(NULL_PEN));
        let text = |label: &str, mut r: RECT, color: u32, icon: bool| {
            SelectObject(mem, if icon { icons } else { font });
            SetTextColor(mem, color);
            DrawTextW(
                mem,
                wide(label).as_ptr(),
                -1,
                &mut r,
                DT_SINGLELINE
                    | DT_VCENTER
                    | DT_NOPREFIX
                    | if icon { DT_CENTER } else { DT_END_ELLIPSIS },
            );
        };
        let (titles, current, count) = {
            let tabs = a.tabs.borrow();
            (
                tabs.items
                    .iter()
                    .skip(s.first)
                    .take(s.shown)
                    .map(|t| t.title.clone())
                    .collect::<Vec<_>>(),
                tabs.current,
                tabs.items.len(),
            )
        };
        for (i, title) in titles.iter().enumerate() {
            let (l, r) = (s.left(i), s.left(i + 1));
            let selected = s.first + i == current;
            if selected {
                let brush = CreateSolidBrush(0x333333);
                let prev = SelectObject(mem, brush);
                RoundRect(mem, l, p(4), r - p(2), s.height - p(3), p(14), p(14));
                SelectObject(mem, prev);
                DeleteObject(brush);
                fill(mem, rect(l + p(12), p(12), l + p(15), p(26)), 0x4242ff);
            } else {
                fill(mem, rect(r - p(2), p(11), r - p(1), p(27)), 0x414141);
            }
            text(
                title,
                rect(
                    l + p(if selected { 23 } else { 12 }),
                    0,
                    r - p(if count > 1 { 32 } else { 10 }),
                    s.height,
                ),
                if selected { 0xffffff } else { 0xcccccc },
                false,
            );
            if count > 1 {
                text("×", rect(r - p(32), 0, r - p(4), s.height), 0xdddddd, true);
            }
        }
        let end = s.left(s.shown);
        text("+", rect(end, 0, end + p(36), s.height), 0xffffff, true);
        if s.overflow {
            text(
                "‹",
                rect(s.width - p(72), 0, s.width - p(38), s.height),
                0xeeeeee,
                true,
            );
            text(
                "›",
                rect(s.width - p(38), 0, s.width - p(4), s.height),
                0xeeeeee,
                true,
            );
        }
        BitBlt(dc, 0, 0, s.width, s.height, mem, 0, 0, SRCCOPY);
        SelectObject(mem, old_pen);
        SelectObject(mem, old_font);
        SelectObject(mem, old);
        DeleteObject(font);
        DeleteObject(icons);
        DeleteObject(bitmap);
        DeleteDC(mem);
    }
    EndPaint(hwnd, &ps);
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn strip_keeps_selection_and_controls_visible() {
        for dpi in [96, 120, 144, 192] {
            for count in 1..=MAX_TABS {
                for current in 0..count {
                    let s = Strip::new(560 * dpi / 96, dpi, count, current, false);
                    assert!((s.first..s.first + s.shown).contains(&current));
                    assert!(s.first + s.shown <= count);
                    assert!(s.left(s.shown) + s.px(if s.overflow { 108 } else { 36 }) <= s.width);
                }
            }
        }
        assert_eq!(Strip::new(800, 96, 2, 0, true).height, 0);
    }
}
