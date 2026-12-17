//! The LAN page's Help tab: the lobby's local home page (`LanScreen.cfg`'s `HomeLocation`, in the lobby's resource
//! folder) as plain text ([`super::plaintext`]). Web pages are never fetched.

/// The lobby's resource folder below the data root.
const RESOURCES: &str = "Data/WONLobby Resources/";

/// `HomeLocation` of `LanScreen.cfg`'s text (`help/HelpRoot.html` without one).
fn home_location(config: &str) -> &str {
    location_from(config.lines()).unwrap_or("help/HelpRoot.html")
}

fn location_from<'a>(mut lines: impl Iterator<Item = &'a str>) -> Option<&'a str> {
    lines.find_map(|line| {
        let (key, value) = line.trim().split_once(':')?;
        if !key.trim().eq_ignore_ascii_case("HomeLocation") {
            return None;
        }
        let value = value.trim();
        if let Some(quoted) = value.strip_prefix('"') {
            return quoted.split_once('"').map(|(s, _)| s);
        }
        value.split_whitespace().next()
    })
}

/// Whether `location` names a web page (an `http`, `https` or `ftp` address; the scheme ends at a NUL). A location
/// without a scheme, or a `file` one, is a local page.
fn is_web_address(location: &[u8]) -> bool {
    let Some(end) = location.windows(3).position(|w| w == b"://") else {
        return false;
    };
    let prefix = &location[..end];
    let scheme = &prefix[..prefix.iter().position(|&c| c == 0).unwrap_or(end)];
    [&b"http"[..], b"https", b"ftp"].iter().any(|s| scheme.eq_ignore_ascii_case(s))
}

/// A resource file's bytes (any case on POSIX).
fn read(name: &str) -> Option<Vec<u8>> {
    ee_base::plat_sys::game_file::read(format!("{RESOURCES}{name}").as_bytes()).ok()
}

fn document(location: &str) -> String {
    if is_web_address(location.as_bytes()) {
        return format!("{location}\n\n(a web page: the lobby shows no web pages)");
    }
    read(location)
        .map(|bytes| super::plaintext::page_text(&bytes, false))
        .unwrap_or_else(|| format!("(no page: {RESOURCES}{location})"))
}

/// The Help tab's home page as text.
pub fn home_page() -> String {
    let config = read("LanScreen.cfg").map(|bytes| super::strings::decode(&bytes)).unwrap_or_default();
    document(home_location(&config))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn web_addresses_are_told_from_local_pages() {
        for web in
            [&b"http://example.com/a"[..], b"HTTPS://example.com/a", b"ftp://host/file", b"http\0extra://host/path"]
        {
            assert!(is_web_address(web));
        }
        for local in [&b"file:///tmp/a.html"[..], b"local/path.html", b"", b"gopher://old/"] {
            assert!(!is_web_address(local));
        }
    }

    #[test]
    fn documents_are_never_fetched() {
        let page = document("https://example.invalid/Help");
        assert!(page.starts_with("https://example.invalid/Help"));
        assert!(page.contains("the lobby shows no web pages"));
    }

    #[test]
    fn help_home_follows_the_installed_configuration() {
        assert_eq!(home_location(""), "help/HelpRoot.html");
        assert_eq!(home_location("  HomeLocation: \"help/French Edition.html\" // title"), "help/French Edition.html");
        assert_eq!(home_location("//HomeLocation: ignored\nhomelocation: help/page.htm"), "help/page.htm");
    }
}
