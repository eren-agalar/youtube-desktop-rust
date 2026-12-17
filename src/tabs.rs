use super::*;

pub struct Tab {
    pub id: usize,
    pub title: String,
    pub url: String,
    pub view: Option<Rc<WebView>>,
}
pub struct Tabs {
    pub items: Vec<Tab>,
    pub current: usize,
    next: usize,
}
impl Default for Tabs {
    fn default() -> Self {
        let mut tabs = Self {
            items: Vec::new(),
            current: 0,
            next: 1,
        };
        tabs.add(web::HOME.into(), "YouTube");
        tabs
    }
}
fn label(s: &str) -> String {
    let s = s.trim().strip_suffix(" - YouTube").unwrap_or(s.trim());
    let text: String = s.chars().filter(|c| !c.is_control()).take(180).collect();
    if text.is_empty() {
        "YouTube".into()
    } else {
        text
    }
}
impl Tabs {
    pub fn add(&mut self, url: String, title: &str) -> usize {
        let index = self.items.len();
        self.items.push(Tab {
            id: self.next,
            title: label(title),
            url,
            view: None,
        });
        self.next += 1;
        index
    }
    pub fn active(&self) -> &Tab {
        &self.items[self.current]
    }
    pub fn active_mut(&mut self) -> &mut Tab {
        &mut self.items[self.current]
    }
    pub fn title(&mut self, id: usize, title: &str) {
        if let Some(t) = self.items.iter_mut().find(|t| t.id == id) {
            t.title = label(title);
        }
    }
    fn remove(&mut self, index: usize) -> Option<Tab> {
        if self.items.len() == 1 || index >= self.items.len() {
            return None;
        }
        let old = self.items.remove(index);
        if index < self.current || self.current == self.items.len() {
            self.current -= 1;
        }
        Some(old)
    }
    pub fn adjacent(&self, reverse: bool) -> usize {
        let n = self.items.len();
        (self.current + if reverse { n - 1 } else { 1 }) % n
    }
    pub fn view(&self, id: usize) -> Option<Rc<WebView>> {
        self.items
            .iter()
            .find(|t| t.id == id)
            .and_then(|t| t.view.clone())
    }
    pub fn unload_others(&mut self) -> Vec<Rc<WebView>> {
        self.items
            .iter_mut()
            .enumerate()
            .filter(|(i, _)| *i != self.current)
            .filter_map(|(_, t)| t.view.take())
            .collect()
    }
}

pub unsafe fn background(hwnd: HWND, id: usize, url: String, title: &str) {
    APP.with(|a| {
        let mut tabs = a.tabs.borrow_mut();
        if tabs.active().id != id || tabs.items.len() >= MAX_TABS {
            return;
        }
        tabs.add(url, title);
        drop(tabs);
        PostMessageW(hwnd, TABS_CHANGED, 0, 0);
    });
}

unsafe fn show(hwnd: HWND, a: &App) {
    ui::update(hwnd, a);
    if let Some(v) = a.browser() {
        let _ = v.set_memory_usage_level(MemoryUsageLevel::Normal);
        ui::layout(hwnd, a);
        let _ = v.set_visible(true);
        let _ = v.focus();
        PostMessageW(hwnd, SOURCE, a.active_id(), 0);
    } else {
        let url = a.tabs.borrow().active().url.clone();
        start(hwnd, a, url);
    }
}

pub unsafe fn select(hwnd: HWND, a: &App, index: usize, close: bool) {
    if a.loading.get() || a.transition.get().is_some() || a.previous.borrow().is_some() {
        return;
    }
    let (current, count) = {
        let tabs = a.tabs.borrow();
        (tabs.current, tabs.items.len())
    };
    if index >= count || (close && count == 1) || (!close && index == current) {
        return;
    }
    if close && index != current {
        let old = a.tabs.borrow_mut().remove(index);
        drop(old);
        ui::layout(hwnd, a);
        ui::update(hwnd, a);
        return;
    }
    full_screen(hwnd, a, false);
    KillTimer(hwnd, ECO_TIMER);
    a.low_active.set(false);
    a.mode.set(None);
    if close {
        let old = a.tabs.borrow_mut().remove(index);
        drop(old);
    } else {
        let old = a.browser();
        a.tabs.borrow_mut().current = index;
        if let Some(v) = old {
            let _ = v.set_visible(false);
            let _ = v.set_memory_usage_level(MemoryUsageLevel::Low);
        }
    }
    show(hwnd, a);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn background_is_lazy_and_does_not_change_selection() {
        let mut tabs = Tabs::default();
        let id = tabs.active().id;
        tabs.add(
            "https://www.youtube.com/watch?v=abcdefghijk".into(),
            "Lake - YouTube",
        );
        assert_eq!(tabs.active().id, id);
        assert_eq!(tabs.items[1].title, "Lake");
        assert!(tabs.items[1].view.is_none());
        assert_eq!(tabs.adjacent(true), 1);
    }
    #[test]
    fn close_and_switch_keep_stable_ids() {
        let mut tabs = Tabs::default();
        let old = tabs.active().id;
        tabs.add(web::HOME.into(), "Second");
        tabs.add(web::HOME.into(), "Third");
        tabs.current = 1;
        tabs.remove(0);
        tabs.title(old, "Stale");
        assert_eq!(tabs.active().title, "Second");
        tabs.remove(0);
        assert_eq!(tabs.active().title, "Third");
        assert!(tabs.remove(0).is_none());
        assert_eq!(tabs.adjacent(false), 0);
    }
    #[test]
    fn close_last_selects_previous() {
        let mut tabs = Tabs::default();
        tabs.current = tabs.add(web::HOME.into(), "Next");
        assert_eq!(tabs.adjacent(false), 0);
        tabs.remove(1);
        assert_eq!(tabs.current, 0);
    }
}
