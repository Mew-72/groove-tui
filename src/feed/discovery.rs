use super::*;
use rustypipe::model::AlbumItem;

#[derive(Clone, Debug)]
pub enum Hit {
    Song(Track),
    Album(FeedAlbum),
    Playlist(FeedAlbum),
    Artist(String, String),
}
impl Hit {
    pub fn song(&self) -> Option<&Track> {
        if let Self::Song(t) = self {
            Some(t)
        } else {
            None
        }
    }
}
fn album_hit(a: AlbumItem) -> Hit {
    Hit::Album(FeedAlbum {
        id: a.id,
        title: a.name,
        artist: join_artists(artist_names(&a.artists)),
        year: a.year,
        cover_url: largest_url(thumb_tuples(&a.cover)).map(str::to_owned),
    })
}
fn split_query(query: &str) -> (&str, &str) {
    match query.split_once(':') {
        Some((kind, term)) if matches!(kind, "album" | "artist" | "playlist" | "community") => {
            (kind, term.trim())
        }
        _ => ("song", query),
    }
}
pub fn search(query: &str) -> Result<Vec<Hit>, String> {
    let (kind, term) = split_query(query);
    if term.is_empty() {
        return Err("Enter a search term after the colon".into());
    }
    let client = rustypipe().query();
    let error = |e: IpcError| e.message;
    Ok(match kind {
        "album" => block_on(kind, client.music_search_albums(term))
            .map_err(error)?
            .items
            .items
            .into_iter()
            .map(album_hit)
            .collect(),
        "artist" => block_on(kind, client.music_search_artists(term))
            .map_err(error)?
            .items
            .items
            .into_iter()
            .map(|a| Hit::Artist(a.id, a.name))
            .collect(),
        "playlist" | "community" => block_on(
            kind,
            client.music_search_playlists(term, kind == "community"),
        )
        .map_err(error)?
        .items
        .items
        .into_iter()
        .map(|p| {
            Hit::Playlist(FeedAlbum {
                id: p.id,
                title: p.name,
                artist: p.channel.map(|c| c.name).unwrap_or_default(),
                year: None,
                cover_url: None,
            })
        })
        .collect(),
        _ => crate::ytdlp::search_tracks(term)
            .map_err(|e| format!("{e:#}"))?
            .into_iter()
            .map(Hit::Song)
            .collect(),
    })
}
pub fn artist(id: &str) -> Result<Vec<Hit>, String> {
    let a =
        block_on("artist", rustypipe().query().music_artist(id, true)).map_err(|e| e.message)?;
    Ok(a.tracks
        .into_iter()
        .map(|t| Hit::Song(track_from_item(t, None, &a.name)))
        .chain(a.albums.into_iter().map(album_hit))
        .collect())
}
#[test]
fn prefixes_preserve_urls_and_colons() {
    assert_eq!(
        split_query("album: Side A: Live"),
        ("album", "Side A: Live")
    );
    assert_eq!(split_query("https://example.org").0, "song");
}
