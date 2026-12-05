//! Links in what players write: found in a text and sorted into the game's
//! own (its website), shorteners (which hide where they lead) and the rest.
//!
//! The server decides with them what may be sent where: the game's own
//! links anywhere, other sites' only in private messages between adult
//! friends (and the staff's), shorteners nowhere. It tells the games which
//! links of a line to light ([`crate::ChatLine::links`],
//! [`crate::dm::DirectMessage::links`]); a game opens the game's own in
//! the game when it can (a player's page: their profile) and asks before it
//! opens another site in the browser.
//!
//! A link is written with its scheme (`https://`, `http://`), with `www.`,
//! or as a bare domain whose ending is a real one (`site.com`, `x.com.br`,
//! or any ending followed by a path, `site.de/page`). "1.5", "e.g.", a file
//! name or "ok.vamos" stay text, as does an e-mail address.

/// The game's website: the only host that is the game's own.
pub const OWN_HOSTS: [&str; 2] = ["snooklegend.app", "www.snooklegend.app"];

/// Address shorteners: where they lead can't be seen.
const SHORTENERS: &[&str] = &[
    "bit.ly",
    "bitly.com",
    "tinyurl.com",
    "t.co",
    "goo.gl",
    "is.gd",
    "v.gd",
    "cutt.ly",
    "ow.ly",
    "buff.ly",
    "rebrand.ly",
    "shorturl.at",
    "tiny.cc",
    "rb.gy",
    "s.id",
    "t.ly",
    "bl.ink",
    "short.io",
    "lnkd.in",
    "encurtador.com.br",
    "abre.ai",
    "u.to",
    "clck.ru",
    "qrco.de",
    "shorturl.com",
    "tiny.one",
];

/// The endings a bare domain (no scheme, no `www.`) may have without a path
/// after it (with one, any ending will do: `discord.gg/x`, `t.me/x`).
/// Endings that are words in the game's languages ("de", "no", "se", "it",
/// "to"…) or a game's slang ("gg", "gl") are left out: a missing space
/// after a full stop ("tudo.de", "jogo.gg") is not a link.
const BARE_ENDINGS: &[&str] = &[
    "com", "net", "org", "info", "biz", "io", "app", "dev", "tv", "co", "xyz", "site", "online",
    "shop", "store", "top", "link", "live", "club", "fun", "games", "vip", "pro", "cc", "ws", "eu",
    "uk", "ru", "ua", "br", "pt", "ar", "mx", "cl", "uy", "fr", "pl", "tr", "jp", "kr", "cn", "vn",
    "th", "eg", "ae", "ng", "nl", "ch", "click", "chat", "social", "stream", "tk", "ml", "ga",
    "cf", "gq", "ir", "pk", "bd", "ph", "sg", "hk", "tw", "au", "ca", "bet", "casino", "win",
    "xxx", "porn", "sex", "cam", "dating",
];

/// What a link leads to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// The game's website.
    Own,
    /// A shortener: where it leads can't be seen.
    Shortener,
    /// Another site.
    Other,
}

/// A link in a text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    /// Where it is in the text (bytes).
    pub start: usize,
    pub end: usize,
    /// Its host, in lowercase (after a `user@` in front of it, which hides
    /// where a link leads).
    pub host: String,
    pub kind: Kind,
}

impl Link {
    /// The link as written.
    pub fn text<'a>(&self, text: &'a str) -> &'a str {
        &text[self.start..self.end]
    }
}

/// The links in `text`, in order.
pub fn find(text: &str) -> Vec<Link> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < text.len() {
        let rest = &text[i..];
        let after_word = text[..i].chars().next_back().is_some_and(word_char);
        if !after_word && let Some(link) = at(text, i) {
            i = link.end;
            out.push(link);
            continue;
        }
        // To the next character (a bare domain that wasn't one: past it).
        let skip = if rest.starts_with(host_char) && !after_word {
            rest.find(|c: char| !host_char(c)).unwrap_or(rest.len())
        } else {
            0
        };
        i += skip.max(rest.chars().next().map_or(1, char::len_utf8));
    }
    out
}

/// A link that starts at `i`, if one does.
fn at(text: &str, i: usize) -> Option<Link> {
    let rest = &text[i..];
    let scheme = ["https://", "http://"]
        .into_iter()
        .find(|s| rest.get(..s.len()).is_some_and(|p| p.eq_ignore_ascii_case(s)));
    if let Some(scheme) = scheme {
        // After the scheme: the host (and a `user@` hiding it), the rest.
        let from = i + scheme.len();
        let end = url_end(text, from);
        // (A backslash ends it too: browsers read it as a slash there, so
        // what follows a `\@` is the path, not the host.)
        let authority_end = text[from..end].find(['/', '?', '#', '\\']).map_or(end, |k| from + k);
        let authority = &text[from..authority_end];
        let host = authority.rsplit('@').next().unwrap_or("");
        let host = host.split(':').next().unwrap_or("").trim_end_matches('.').to_lowercase();
        if host.is_empty() || !host.chars().all(|c| host_char(c) || c == '_') {
            return None;
        }
        return Some(Link { start: i, end, kind: kind_of(&host), host });
    }
    // A bare domain (or `www.`).
    let host_len = rest.find(|c: char| !host_char(c)).unwrap_or(rest.len());
    let host = rest[..host_len].trim_end_matches(['.', '-']);
    // An e-mail address, or a mention's name, is not a link.
    if text[..i].ends_with('@') {
        return None;
    }
    let path = rest[host.len()..].starts_with('/');
    let www = host.len() > 4 && host.get(..4).is_some_and(|h| h.eq_ignore_ascii_case("www."));
    if !domain(host, path || www) {
        return None;
    }
    let host_end = i + host.len();
    let end = if path { url_end(text, host_end) } else { host_end };
    let host = host.to_lowercase();
    Some(Link { start: i, end, kind: kind_of(&host), host })
}

/// Whether `host` reads as a domain: labels of letters, digits and hyphens
/// (not at their ends), at least two, the last a known ending (`any`: any
/// ending of letters, 2 to 6 of them).
fn domain(host: &str, any: bool) -> bool {
    let labels: Vec<&str> = host.split('.').collect();
    if labels.len() < 2 {
        return false;
    }
    let good = |l: &&str| {
        !l.is_empty()
            && !l.starts_with('-')
            && !l.ends_with('-')
            && l.chars().all(|c| c.is_alphanumeric() || c == '-')
    };
    if !labels.iter().all(good) {
        return false;
    }
    let ending = labels[labels.len() - 1].to_lowercase();
    if !ending.chars().all(|c| c.is_ascii_lowercase()) {
        return false;
    }
    if any { (2..=6).contains(&ending.len()) } else { BARE_ENDINGS.contains(&ending.as_str()) }
}

/// Where a link that goes on at `from` ends: at a space, a quote, angle or
/// square brackets (a colour tag), without the punctuation, closing
/// brackets and style markers after it.
fn url_end(text: &str, from: usize) -> usize {
    let rest = &text[from..];
    let len = rest
        .find(|c: char| c.is_whitespace() || matches!(c, '<' | '>' | '"' | '[' | ']' | '`'))
        .unwrap_or(rest.len());
    let mut url = &rest[..len];
    loop {
        let trimmed = url.trim_end_matches(['.', ',', ';', ':', '!', '?', '\'', '*', '~', '_']);
        // A closing bracket the link didn't open.
        let trimmed = match trimmed.strip_suffix(')') {
            Some(t) if trimmed.matches('(').count() < trimmed.matches(')').count() => t,
            _ => trimmed,
        };
        let trimmed = trimmed.strip_suffix('}').unwrap_or(trimmed);
        if trimmed.len() == url.len() {
            break;
        }
        url = trimmed;
    }
    from + url.len()
}

fn host_char(c: char) -> bool {
    c.is_alphanumeric() || c == '-' || c == '.'
}

/// A character a link can't follow without a break (a link starts a word).
fn word_char(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '.' | '-' | '/' | ':' | '_' | '@' | '\\')
}

fn kind_of(host: &str) -> Kind {
    if OWN_HOSTS.contains(&host) {
        Kind::Own
    } else if SHORTENERS.contains(&host)
        || SHORTENERS.iter().any(|s| host.ends_with(&format!(".{s}")))
    {
        Kind::Shortener
    } else {
        Kind::Other
    }
}

/// Other sites' addresses written so as not to read as links:
/// `site(.)com`, `site[.]com`, `site dot com`… The first one's host.
pub fn disguised(text: &str) -> Option<String> {
    let mut plain = text.to_lowercase();
    for (from, to) in [
        ("(.)", "."),
        ("[.]", "."),
        ("{.}", "."),
        ("(dot)", "."),
        ("[dot]", "."),
        ("{dot}", "."),
        ("(ponto)", "."),
        ("[ponto]", "."),
        ("(punto)", "."),
        ("[punto]", "."),
        (" dot ", "."),
        // (Dots of other scripts: a browser reads them as ".".)
        ("．", "."),
        ("。", "."),
        ("｡", "."),
    ] {
        plain = plain.replace(from, to);
    }
    if plain == text.to_lowercase() {
        return None;
    }
    let before: Vec<String> = find(text).into_iter().map(|l| l.host).collect();
    find(&plain)
        .into_iter()
        .find(|l| l.kind != Kind::Own && !before.contains(&l.host))
        .map(|l| l.host)
}

/// The first link of `text` that may not be sent, as the refusal says it:
/// its host and whether it is a shortener. `others`: other sites' links may
/// go (a private message between adult friends); shorteners never do.
pub fn refused(text: &str, others: bool) -> Option<(String, bool)> {
    for link in find(text) {
        match link.kind {
            Kind::Own => {}
            Kind::Shortener => return Some((link.host, true)),
            Kind::Other if !others => return Some((link.host, false)),
            Kind::Other => {}
        }
    }
    if others {
        return None;
    }
    disguised(text).map(|host| (host, false))
}

/// The links of `text` a reader's game lights (as written): the game's own,
/// and with `others`, every one.
pub fn shown(text: &str, others: bool) -> Vec<String> {
    find(text)
        .into_iter()
        .filter(|l| others || l.kind == Kind::Own)
        .map(|l| l.text(text).to_string())
        .collect()
}

/// The address a link opens in the browser: always `https://` (a plain
/// `http://` one too: the browser goes to the same site, encrypted). None
/// if it can't be opened safely.
pub fn url(link: &str) -> Option<String> {
    let scheme = |s: &str| link.get(..s.len()).is_some_and(|p| p.eq_ignore_ascii_case(s));
    let rest = if scheme("https://") {
        &link[8..]
    } else if scheme("http://") {
        &link[7..]
    } else {
        link
    };
    // (No backslash either: browsers and this module could read where such
    // an address leads differently.)
    let unsafe_char = |c: char| c.is_whitespace() || c.is_control() || c == '"' || c == '\\';
    if rest.is_empty() || rest.chars().any(unsafe_char) {
        return None;
    }
    Some(format!("https://{rest}"))
}

/// What a link of the game's own leads to in the game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Destination {
    /// A player's page (`/player/ana`, `/jogador/ana`, `/es/jugador/ana`):
    /// their profile.
    Profile(String),
    /// A page with nothing like it in the game: in the browser.
    Web(String),
}

/// Where the game's own `link` leads (None: not the game's own, or not one
/// that opens).
pub fn destination(link: &str) -> Option<Destination> {
    let found = find(link);
    let first = found.first().filter(|l| l.kind == Kind::Own && l.start == 0)?;
    let url = url(first.text(link))?;
    let after_host = url["https://".len()..].find('/').map_or("", |k| &url["https://".len() + k..]);
    let path = after_host.split(['?', '#']).next().unwrap_or("");
    let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
    let parts = match parts.first() {
        Some(&("pt" | "es" | "en")) => &parts[1..],
        _ => &parts[..],
    };
    if let [kind, name] = parts
        && matches!(*kind, "player" | "jogador" | "jugador")
        && !name.is_empty()
        && name.len() <= 32
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    {
        return Some(Destination::Profile(name.to_string()));
    }
    Some(Destination::Web(url))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(text: &str) -> Vec<(&str, Kind)> {
        find(text).into_iter().map(|l| (&text[l.start..l.end], l.kind)).collect()
    }

    #[test]
    fn links_with_a_scheme_or_www() {
        assert_eq!(
            found("look: https://snooklegend.app/ranking/ now"),
            vec![("https://snooklegend.app/ranking/", Kind::Own)]
        );
        assert_eq!(
            found("HTTP://Example.com/a?b=c#d"),
            vec![("HTTP://Example.com/a?b=c#d", Kind::Other)]
        );
        assert_eq!(found("www.site.de, ok"), vec![("www.site.de", Kind::Other)]);
        assert_eq!(found("(see https://x.com/a_b)."), vec![("https://x.com/a_b", Kind::Other)]);
        assert_eq!(
            found("wiki https://en.wikipedia.org/wiki/Pool_(cue_sports)!"),
            vec![("https://en.wikipedia.org/wiki/Pool_(cue_sports)", Kind::Other)]
        );
        // Inside a VIP's markers and colour tags.
        assert_eq!(found("**https://x.com**"), vec![("https://x.com", Kind::Other)]);
        assert_eq!(found("[blue]snooklegend.app[/]"), vec![("snooklegend.app", Kind::Own)]);
    }

    #[test]
    fn bare_domains_with_a_real_ending() {
        assert_eq!(found("go to site.com now"), vec![("site.com", Kind::Other)]);
        assert_eq!(found("loja.com.br/vip"), vec![("loja.com.br/vip", Kind::Other)]);
        assert_eq!(
            found("snooklegend.app/jogador/Ana"),
            vec![("snooklegend.app/jogador/Ana", Kind::Own)]
        );
        assert_eq!(found("youtu.be/abc123"), vec![("youtu.be/abc123", Kind::Other)]);
        // Any ending, with a path after it.
        assert_eq!(found("seite.de/x"), vec![("seite.de/x", Kind::Other)]);
        assert_eq!(found("bit.ly/3abc"), vec![("bit.ly/3abc", Kind::Shortener)]);
        assert_eq!(found("t.me/someone"), vec![("t.me/someone", Kind::Other)]);
    }

    #[test]
    fn what_is_not_a_link() {
        for text in [
            "1.5 points",
            "e.g. this",
            "ok.vamos jogar",
            "tudo.de bom",
            "foto.png",
            "main.rs",
            "ana@gmail.com",
            "hi @ana",
            "3.14159",
            "...",
            "a.b",
            "sr.Ana",
            "bom jogo.gg",
            "ok.gl hf",
            "https://",
            "fim.",
        ] {
            assert!(find(text).is_empty(), "{text}");
        }
    }

    #[test]
    fn hosts_that_hide_where_they_lead() {
        // A `user@` in front: the host is after it.
        let l = find("https://snooklegend.app@evil.com/login");
        assert_eq!((l[0].host.as_str(), l[0].kind), ("evil.com", Kind::Other));
        // Look-alikes are others.
        for text in [
            "snook1egend.app",
            "snooklegend-vip.com",
            "snooklegend.app.evil.com",
            "sn\u{043e}oklegend.app",
        ] {
            let l = find(text);
            assert_eq!(l.len(), 1, "{text}");
            assert_eq!(l[0].kind, Kind::Other, "{text}");
        }
        assert_eq!(find("https://SnookLegend.App/x")[0].kind, Kind::Own);
        assert_eq!(find("https://snooklegend.app:443/x")[0].kind, Kind::Own);
        assert_eq!(find("x.bit.ly/a")[0].kind, Kind::Shortener);
    }

    #[test]
    fn a_backslash_ends_the_host_as_in_a_browser() {
        // A browser goes to evil.com here: the game's site is the path.
        for text in [
            "https://evil.com\\@snooklegend.app/vip",
            "https://evil.com\\snooklegend.app",
            "http://evil.com\\.snooklegend.app/",
        ] {
            let l = find(text);
            assert_eq!(l.len(), 1, "{text}");
            assert_eq!((l[0].host.as_str(), l[0].kind), ("evil.com", Kind::Other), "{text}");
            assert_eq!(destination(text), None, "{text}");
            // And it never opens as written.
            assert_eq!(url(text), None, "{text}");
        }
        assert_eq!(shown("https://evil.com\\@snooklegend.app/vip", false), Vec::<String>::new());
    }

    #[test]
    fn disguised_addresses() {
        assert_eq!(disguised("go to site(.)com"), Some("site.com".into()));
        assert_eq!(disguised("go to site [.] com"), None);
        assert_eq!(disguised("site dot com"), Some("site.com".into()));
        assert_eq!(disguised("um ponto com essa tacada"), None);
        assert_eq!(disguised("snooklegend(.)app"), None);
        assert_eq!(disguised("nothing here"), None);
        assert_eq!(disguised("spam．com/x"), Some("spam.com".into()));
        assert_eq!(disguised("go to spam。com"), Some("spam.com".into()));
        assert_eq!(disguised("いい試合でした。ありがとう"), None);
    }

    #[test]
    fn what_may_be_sent() {
        let own = "my page: snooklegend.app/jogador/Ana";
        assert_eq!(refused(own, false), None);
        assert_eq!(
            refused("free VIP at snooklegend-vip.com", false),
            Some(("snooklegend-vip.com".into(), false))
        );
        assert_eq!(refused("free VIP at snooklegend-vip.com", true), None);
        assert_eq!(refused("bit.ly/x", true), Some(("bit.ly".into(), true)));
        assert_eq!(refused("site(.)com", false), Some(("site.com".into(), false)));
        assert_eq!(shown("a.com and snooklegend.app", false), vec!["snooklegend.app".to_string()]);
        assert_eq!(shown("a.com and snooklegend.app", true).len(), 2);
    }

    #[test]
    fn where_links_open() {
        assert_eq!(url("site.com/a").as_deref(), Some("https://site.com/a"));
        assert_eq!(url("http://site.com").as_deref(), Some("https://site.com"));
        assert_eq!(url("HTTPS://site.com").as_deref(), Some("https://site.com"));
        assert_eq!(
            destination("https://snooklegend.app/player/Ana_B/"),
            Some(Destination::Profile("Ana_B".into()))
        );
        assert_eq!(
            destination("snooklegend.app/jogador/Ana"),
            Some(Destination::Profile("Ana".into()))
        );
        assert_eq!(
            destination("snooklegend.app/es/jugador/Ana?x=1"),
            Some(Destination::Profile("Ana".into()))
        );
        assert_eq!(
            destination("snooklegend.app/ranking/"),
            Some(Destination::Web("https://snooklegend.app/ranking/".into()))
        );
        assert_eq!(destination("other.com/player/Ana"), None);
    }
}
