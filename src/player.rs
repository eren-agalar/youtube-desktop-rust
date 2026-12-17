//! Conversions between a watch URL and the official single-video player.
use url::Url;
pub fn embedded(s: &str) -> bool {
    s.starts_with("https://www.youtube.com/embed/")
}

fn seconds(input: &str) -> Option<u32> {
    if let Ok(n) = input.parse() {
        return Some(n);
    }
    let mut sum = 0u32;
    let mut n = 0u32;
    for x in input.chars() {
        if let Some(d) = x.to_digit(10) {
            n = n.checked_mul(10)?.checked_add(d)?;
        } else {
            let factor = match x {
                'h' => 3600,
                'm' => 60,
                's' => 1,
                _ => return None,
            };
            sum = sum.checked_add(n.checked_mul(factor)?)?;
            n = 0;
        }
    }
    sum.checked_add(n)
}
pub fn switch(s: &str) -> Option<String> {
    let u = Url::parse(s).ok()?;
    let id = match u.host_str()? {
        "youtu.be" => u.path().strip_prefix('/')?.to_owned(),
        "www.youtube.com" | "m.youtube.com" | "youtube.com" => match u.path() {
            "/watch" => u.query_pairs().find(|(k, _)| k == "v")?.1.into_owned(),
            p => p
                .strip_prefix("/embed/")
                .or_else(|| p.strip_prefix("/live/"))?
                .to_owned(),
        },
        _ => return None,
    };
    if id.len() != 11
        || !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        return None;
    }
    let time = u
        .query_pairs()
        .find(|(k, _)| k == "t" || k == "start")
        .and_then(|(_, v)| seconds(&v))
        .unwrap_or(0);
    if embedded(s) {
        Some(format!("https://www.youtube.com/watch?v={id}&t={time}s"))
    } else {
        Some(format!(
            "https://www.youtube.com/embed/{id}?autoplay=1&start={time}"
        ))
    }
}
pub fn direct(url: String) -> String {
    if embedded(&url) || url.contains("list=") {
        return url;
    }
    switch(&url).unwrap_or(url)
}
pub fn at_time(s: String, time: u32) -> String {
    if time == 0 || switch(&s).is_none() {
        return s;
    }
    let mut u = Url::parse(&s).unwrap();
    let keep: Vec<_> = u
        .query_pairs()
        .filter(|(k, _)| k != "t" && k != "start")
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    u.query_pairs_mut()
        .clear()
        .extend_pairs(keep)
        .append_pair(if embedded(&s) { "start" } else { "t" }, &time.to_string());
    u.into()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn resume() {
        let src = "https://www.youtube.com/watch?v=abcdefghijk&t=2&list=PLtest".to_string();
        assert_eq!(
            at_time(src, 90),
            "https://www.youtube.com/watch?v=abcdefghijk&list=PLtest&t=90"
        );
        assert_eq!(
            at_time(
                "https://www.youtube.com/embed/abcdefghijk?autoplay=1&start=3".into(),
                45
            ),
            "https://www.youtube.com/embed/abcdefghijk?autoplay=1&start=45"
        );
    }
    #[test]
    fn times() {
        let url = direct("https://youtu.be/abcdefghijk?t=1m23s".into());
        assert!(embedded(&url));
        assert!(url.ends_with("start=83"));
        assert_eq!(
            switch(&url).unwrap(),
            "https://www.youtube.com/watch?v=abcdefghijk&t=83s"
        );
        assert!(switch("https://example.org/watch?v=abcdefghijk").is_none());
        assert!(switch("https://www.youtube.com/results?search_query=test").is_none());
        assert!(seconds("99999999999999999999h").is_none());
    }
}
