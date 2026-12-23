//! Links to a song or an album that work in every streaming service.
//!
//! song.link and album.link show a page with the same music in all services.
//! Their address has a letter for the service and the number that the service
//! gives the song or album, so nothing has to be asked for it. The addresses
//! were tried on 23 December 2026, see `docs/reference/platforms.md`.

use url::Url;

use crate::link::Link;

enum Kind {
    Song,
    Album,
}

/// The link for every service. `None` for a link that is not to a song or an
/// album of a service that we know.
pub fn share(link: &Link) -> Option<Link> {
    if !link.is_web() {
        return None;
    }
    let url = link.url();
    let host = link.host()?;
    let host = host.strip_prefix("www.").unwrap_or(host);
    let path: Vec<&str> = url
        .path_segments()?
        .filter(|part| !part.is_empty())
        .collect();
    let (service, kind, id) = match host {
        "open.spotify.com" => {
            let (kind, id) = last_two(&path, 1)?;
            ('s', kind, letters(id, 22)?)
        }
        "tidal.com" | "listen.tidal.com" => {
            let (kind, id) = last_two(&path, 2)?;
            ('t', kind, digits(id)?)
        }
        "deezer.com" => {
            let (kind, id) = last_two(&path, 1)?;
            ('d', kind, digits(id)?)
        }
        "music.apple.com" | "geo.music.apple.com" | "itunes.apple.com" => {
            let (kind, id) = apple(url, &path)?;
            ('i', kind, id)
        }
        "music.youtube.com" => {
            if path != ["watch"] {
                return None;
            }
            ('y', Kind::Song, letters(&query(url, "v")?, 11)?)
        }
        _ => return None,
    };
    let site = match kind {
        Kind::Song => "song.link",
        Kind::Album => "album.link",
    };
    Link::parse(&format!("https://{site}/{service}/{id}")).ok()
}

/// The kind and the number at the end of a path such as `/en/track/12`.
/// `before` is how many parts may stand in front, such as the language.
fn last_two<'a>(path: &[&'a str], before: usize) -> Option<(Kind, &'a str)> {
    let [front @ .., kind, id] = path else {
        return None;
    };
    let kind = match *kind {
        "track" => Kind::Song,
        "album" => Kind::Album,
        _ => return None,
    };
    (front.len() <= before).then_some((kind, *id))
}

/// `/us/album/name/12`, with `i=34` for one song of it, and `/us/song/name/34`.
/// The name may be missing.
fn apple(url: &Url, path: &[&str]) -> Option<(Kind, String)> {
    let at = path
        .iter()
        .position(|part| matches!(*part, "album" | "song"))
        .filter(|at| *at <= 1 && (2..=3).contains(&(path.len() - at)))?;
    let id = path.last()?;
    let id = digits(id.strip_prefix("id").unwrap_or(id))?;
    if path[at] == "song" {
        return Some((Kind::Song, id));
    }
    match query(url, "i") {
        Some(song) => Some((Kind::Song, digits(&song)?)),
        None => Some((Kind::Album, id)),
    }
}

fn query(url: &Url, name: &str) -> Option<String> {
    let mut pairs = url.query_pairs();
    pairs
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.into_owned())
}

fn digits(id: &str) -> Option<String> {
    let is_number = (1..=20).contains(&id.len()) && id.bytes().all(|byte| byte.is_ascii_digit());
    is_number.then(|| id.to_owned())
}

fn letters(id: &str, count: usize) -> Option<String> {
    let is_id = id.len() == count
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'));
    is_id.then(|| id.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shared(link: &str) -> Option<String> {
        share(&Link::parse(link).unwrap()).map(|link| link.to_string())
    }

    #[test]
    fn songs_and_albums_of_each_service() {
        for (link, expected) in [
            (
                "https://open.spotify.com/track/4uLU6hMCjMI75M1A2tKUQC?si=1f",
                "https://song.link/s/4uLU6hMCjMI75M1A2tKUQC",
            ),
            (
                "https://open.spotify.com/intl-de/album/4LH4d3cOWNNsVw41Gqt2kv",
                "https://album.link/s/4LH4d3cOWNNsVw41Gqt2kv",
            ),
            (
                "https://music.apple.com/us/album/some-name/1559523357?i=1559523359",
                "https://song.link/i/1559523359",
            ),
            (
                "https://music.apple.com/us/album/some-name/1065973699",
                "https://album.link/i/1065973699",
            ),
            (
                "https://music.apple.com/cz/song/some-name/1559523359",
                "https://song.link/i/1559523359",
            ),
            (
                "https://itunes.apple.com/us/album/id1065973699",
                "https://album.link/i/1065973699",
            ),
            (
                "https://tidal.com/browse/track/491206012?u",
                "https://song.link/t/491206012",
            ),
            (
                "https://listen.tidal.com/album/55391786/track/491206012",
                "https://song.link/t/491206012",
            ),
            (
                "https://listen.tidal.com/album/55391786",
                "https://album.link/t/55391786",
            ),
            (
                "https://www.deezer.com/fr/track/781592622",
                "https://song.link/d/781592622",
            ),
            (
                "https://www.deezer.com/album/12114240",
                "https://album.link/d/12114240",
            ),
            (
                "https://music.youtube.com/watch?v=dQw4w9WgXcQ&si=x",
                "https://song.link/y/dQw4w9WgXcQ",
            ),
        ] {
            assert_eq!(shared(link).as_deref(), Some(expected), "{link}");
        }
    }

    #[test]
    fn anything_else_stays() {
        for link in [
            "https://open.spotify.com/playlist/37i9dQZF1DXcBWIGoYBM5M",
            "https://open.spotify.com/track/short",
            "https://open.spotify.com/",
            "https://music.apple.com/us/artist/some-name/123",
            "https://music.apple.com/us/album/some-name",
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
            "https://music.youtube.com/playlist?list=x",
            "https://tidal.com/browse/artist/1",
            "https://deezer.com.example/track/1",
            "https://song.link/s/4uLU6hMCjMI75M1A2tKUQC",
            "spotify:track:4uLU6hMCjMI75M1A2tKUQC",
        ] {
            assert_eq!(shared(link), None, "{link}");
        }
    }
}
