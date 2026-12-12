//! Track text rules ported from `src/lib/tracks.ts`: the raw string (the like key) and what
//! is shown or searched for from it.

/// Splits on the first " - " and trims both sides (like `icy::now_playing`); no artist when
/// there is none or it is blank.
pub fn split_raw(raw: &str) -> (Option<String>, String) {
    match raw.find(" - ") {
        None => (None, raw.trim().to_string()),
        Some(i) => {
            let artist = raw[..i].trim();
            let artist = (!artist.is_empty()).then(|| artist.to_string());
            (artist, raw[i + 3..].trim().to_string())
        }
    }
}

/// The one display form of a track: "artist – title", or just the title for a blank artist.
pub fn track_text(artist: Option<&str>, title: &str) -> String {
    match artist {
        Some(a) if !a.is_empty() => format!("{a} \u{2013} {title}"),
        _ => title.to_string(),
    }
}

/// Display form of a stored raw string.
pub fn raw_text(raw: &str) -> String {
    let (artist, title) = split_raw(raw);
    track_text(artist.as_deref(), &title)
}

/// JavaScript's `encodeURIComponent`: everything but `A-Za-z0-9 - _ . ! ~ * ' ( )`.
fn encode_component(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// "Search on" links; the query is "artist title" when the raw string splits, else the raw
/// string.
pub fn search_links(raw: &str) -> [(&'static str, String); 3] {
    let (artist, title) = split_raw(raw);
    let q = encode_component(&match artist {
        None => title,
        Some(a) => format!("{a} {title}"),
    });
    [
        ("Bandcamp", format!("https://bandcamp.com/search?q={q}")),
        (
            "Discogs",
            format!("https://www.discogs.com/search/?q={q}&type=all"),
        ),
        (
            "MusicBrainz",
            format!("https://musicbrainz.org/search?query={q}&type=recording"),
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_artist_and_title_on_the_first_separator_only() {
        assert_eq!(
            split_raw("Boards of Canada - Roygbiv"),
            (Some("Boards of Canada".into()), "Roygbiv".into())
        );
        assert_eq!(split_raw("A - B - C"), (Some("A".into()), "B - C".into()));
    }

    #[test]
    fn has_no_artist_without_a_separator() {
        assert_eq!(split_raw("Just a title"), (None, "Just a title".into()));
        assert_eq!(split_raw("a-b"), (None, "a-b".into()));
    }

    #[test]
    fn trims_both_sides_and_a_blank_artist_counts_as_none() {
        assert_eq!(split_raw("  A  -  B "), (Some("A".into()), "B".into()));
        assert_eq!(split_raw("  - Title"), (None, "Title".into()));
    }

    #[test]
    fn displays_artist_dash_title_or_just_the_title() {
        assert_eq!(track_text(Some("X"), "Y"), "X \u{2013} Y");
        assert_eq!(track_text(Some(""), "Y"), "Y");
        assert_eq!(track_text(None, "Y"), "Y");
        assert_eq!(raw_text("A - B - C"), "A \u{2013} B - C");
        assert_eq!(raw_text("Solo"), "Solo");
    }

    #[test]
    fn builds_url_encoded_search_links() {
        let links = search_links("AC/DC - Back & Black");
        let names: Vec<_> = links.iter().map(|l| l.0).collect();
        assert_eq!(names, ["Bandcamp", "Discogs", "MusicBrainz"]);
        assert_eq!(
            links[0].1,
            "https://bandcamp.com/search?q=AC%2FDC%20Back%20%26%20Black"
        );
        assert_eq!(
            links[1].1,
            "https://www.discogs.com/search/?q=AC%2FDC%20Back%20%26%20Black&type=all"
        );
        assert_eq!(
            links[2].1,
            "https://musicbrainz.org/search?query=AC%2FDC%20Back%20%26%20Black&type=recording"
        );
    }

    #[test]
    fn searches_the_whole_raw_string_when_it_has_no_split() {
        assert_eq!(
            search_links("Solo")[0].1,
            "https://bandcamp.com/search?q=Solo"
        );
        assert_eq!(
            search_links("A - B - C")[0].1,
            "https://bandcamp.com/search?q=A%20B%20-%20C"
        );
    }
}
