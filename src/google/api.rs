//! The YouTube Data API exposes owned playlists and rated videos. Neither
//! endpoint describes the full YouTube Music library.
use super::{Collection, Snapshot};
use crate::types::Track;
use anyhow::{anyhow, bail, ensure, Context, Result};
use reqwest::blocking::{Client, Request, Response};
use serde::Deserialize;
use std::collections::HashSet;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Page {
    items: Vec<Item>,
    next_page_token: Option<String>,
}
#[derive(Deserialize)]
struct Item {
    id: String,
    snippet: Snippet,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Snippet {
    title: String,
    channel_title: Option<String>,
    video_owner_channel_title: Option<String>,
    resource_id: Option<Resource>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Resource {
    video_id: Option<String>,
}

fn clean(value: &str) -> String {
    value
        .chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .to_owned()
}

impl Item {
    fn track(self, liked: bool) -> Option<Track> {
        let info = self.snippet;
        let (id, by) = if liked {
            (self.id, info.channel_title)
        } else {
            (info.resource_id?.video_id?, info.video_owner_channel_title)
        };
        // Never let a remote identifier be interpreted as a local file path.
        if id.len() != 11
            || !id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        {
            return None;
        }
        let title = clean(&info.title);
        if matches!(
            title.as_str(),
            "" | "Deleted video" | "Private video" | "[Deleted video]" | "[Private video]"
        ) {
            return None;
        }
        Some(Track {
            title,
            artists: clean(&by.unwrap_or_default())
                .trim_end_matches(" - Topic")
                .to_owned(),
            cover_url: crate::ytdlp::normalize_cover(None, &id),
            id,
            from_youtube: true,
            duration_secs: None,
        })
    }
}

fn pages(mut get: impl FnMut(Option<&str>) -> Result<Page>) -> Result<Vec<Item>> {
    let mut seen = HashSet::new();
    let mut token = None;
    let mut all = Vec::new();
    loop {
        let page = get(token.as_deref())?;
        all.extend(page.items);
        let Some(next) = page.next_page_token.filter(|p| !p.is_empty()) else {
            return Ok(all);
        };
        ensure!(
            seen.insert(next.clone()),
            "YouTube returned a repeated page token"
        );
        token = Some(next);
    }
}

fn collect(mut list: impl FnMut(&str, &str, &str) -> Result<Vec<Item>>) -> Result<Snapshot> {
    let likes = list("videos", "myRating", "like")?;
    let mut collections = vec![Collection {
        id: "likes".into(),
        name: "Liked videos".into(),
        tracks: likes.into_iter().filter_map(|i| i.track(true)).collect(),
    }];
    let mut ids = HashSet::new();
    for pl in list("playlists", "mine", "true")? {
        if !ids.insert(pl.id.clone()) {
            continue;
        }
        let items = list("playlistItems", "playlistId", &pl.id)?;
        collections.push(Collection {
            id: pl.id,
            name: clean(&pl.snippet.title),
            tracks: items.into_iter().filter_map(|i| i.track(false)).collect(),
        });
    }
    Ok(Snapshot { collections })
}

pub(super) fn download(http: &Client, token: &str) -> Result<Snapshot> {
    import(http, token, |request| http.execute(request))
}

fn import(
    http: &Client,
    token: &str,
    mut send: impl FnMut(Request) -> reqwest::Result<Response>,
) -> Result<Snapshot> {
    collect(|resource, filter, value| {
        pages(|page| {
            let fields = match resource {
                "playlistItems" => concat!(
                    "nextPageToken,items(id,snippet(title,",
                    "videoOwnerChannelTitle,resourceId(videoId)))"
                ),
                "videos" => "nextPageToken,items(id,snippet(title,channelTitle))",
                _ => "nextPageToken,items(id,snippet(title))",
            };
            let mut req = http
                .get(format!("https://www.googleapis.com/youtube/v3/{resource}"))
                .bearer_auth(token)
                .query(&[
                    ("part", "snippet"),
                    ("maxResults", "50"),
                    (filter, value),
                    ("fields", fields),
                ]);
            if let Some(cursor) = page {
                req = req.query(&[("pageToken", cursor)])
            }
            let response = send(req.build()?)
                .map_err(|_| anyhow!("YouTube request failed. Check your internet connection."))?;
            let status = response.status();
            if !status.is_success() {
                let body = response.json::<serde_json::Value>().unwrap_or_default();
                let reason = body
                    .pointer("/error/errors/0/reason")
                    .and_then(|v| v.as_str());
                match (status.as_u16(), reason) {
                    (401, _) => bail!("Google authorization failed. Run --google-logout and sign in again."),
                    (_, Some("quotaExceeded" | "dailyLimitExceeded")) => {
                        bail!("YouTube API quota exceeded. Retry tomorrow.")
                    }
                    (_, Some("accessNotConfigured")) => {
                        bail!("Enable YouTube Data API v3 in your Google Cloud project.")
                    }
                    (403, _) => bail!("YouTube denied access to {resource}. Check API access and OAuth permissions."),
                    _ => bail!("YouTube {resource} request failed ({status}). Retry with --google-sync."),
                }
            }
            response
                .json::<Page>()
                .context("Invalid YouTube library response")
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn pagination_follows_cursor_and_rejects_loops() {
        let result = pages(|cursor| {
            let id = cursor.unwrap_or("first");
            Ok(serde_json::from_value(json!({
                "items": [{"id":id,"snippet":{"title":id}}],
                "nextPageToken":cursor.is_none().then_some("second")
            }))?)
        })
        .unwrap();
        assert_eq!(
            result.iter().map(|i| i.id.as_str()).collect::<Vec<_>>(),
            ["first", "second"]
        );
        assert!(pages(|_| Ok(Page {
            items: vec![],
            next_page_token: Some("same".into())
        }))
        .is_err());
    }
    #[test]
    fn imports_likes_and_ordered_playlists_with_only_playable_ids() {
        let http = super::super::http().unwrap();
        let mut responses = [
            ("videos","myRating","like",json!({
                "items":[{"id":"abcdefghijk","snippet":{"title":"Like","channelTitle":"A - Topic"}}],
                "nextPageToken":"cursor"
            })),
            ("videos","pageToken","cursor",json!({"items":[]})),
            ("playlists","mine","true",json!({"items":[
                {"id":"PL1","snippet":{"title":"My list"}},
                {"id":"PL1","snippet":{"title":"duplicate"}}
            ]})),
            ("playlistItems","playlistId","PL1",json!({"items":[
                {"id":"1","snippet":{"resourceId":{"videoId":"12345678901"},"title":"First","videoOwnerChannelTitle":"B"}},
                {"id":"2","snippet":{"resourceId":{"videoId":"abcdefghijk"},"title":"Private video"}},
                {"id":"3","snippet":{"resourceId":{"videoId":"local:abcde"},"title":"Invalid"}},
                {"id":"4","snippet":{"resourceId":{"videoId":"ABCDEFGHIJK"},"title":"Last"}}
            ]})),
        ].into_iter();
        let snapshot = import(&http, "fixture-token", |req| {
            let (resource, key, value, body) = responses.next().unwrap();
            assert_eq!(req.method(), reqwest::Method::GET);
            assert_eq!(req.url().host_str(), Some("www.googleapis.com"));
            assert_eq!(req.url().path(), format!("/youtube/v3/{resource}"));
            assert!(req.url().query_pairs().any(|(k, v)| k == key && v == value));
            assert_eq!(req.headers()["authorization"], "Bearer fixture-token");
            assert!(!req.url().as_str().contains("fixture-token"));
            Ok(oauth2::http::Response::new(body.to_string()).into())
        })
        .unwrap();
        assert!(responses.next().is_none());
        assert!(!serde_json::to_string(&snapshot)
            .unwrap()
            .contains("fixture-token"));
        assert_eq!(snapshot.collections.len(), 2);
        assert_eq!(snapshot.collections[0].tracks[0].artists, "A");
        let songs = &snapshot.collections[1].tracks;
        assert_eq!(songs.len(), 2);
        assert_eq!(songs[0].artists, "B");
        assert_eq!(songs[1].id, "ABCDEFGHIJK");
    }
}
