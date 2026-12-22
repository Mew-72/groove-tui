//! Installed app OAuth. Only the downloaded desktop client ID and secret are
//! consumed from the file. Never trust token or redirect URLs from that file.
use anyhow::{anyhow, bail, ensure, Context, Result};
use oauth2::{
    basic::{BasicClient, BasicErrorResponseType},
    AuthType, AuthUrl, AuthorizationCode, ClientId, ClientSecret, CsrfToken, EndpointNotSet,
    EndpointSet, PkceCodeChallenge, RedirectUrl, RefreshToken, RequestTokenError, Scope,
    TokenResponse, TokenUrl,
};
use reqwest::{blocking::Client, Url};
use serde::{Deserialize, Serialize};
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::TcpListener,
    path::Path,
    time::{Duration, Instant},
};

const SCOPE: &str = "https://www.googleapis.com/auth/youtube.readonly";
const STORE: &str = "Unlock your OS credential store (Linux requires a Secret Service provider)";
const LOGIN: &str = "Sign in with groove --google-login <desktop-client.json>";

#[derive(Deserialize)]
struct Download {
    installed: Desktop,
}
#[derive(Serialize, Deserialize)]
struct Desktop {
    client_id: String,
    client_secret: String,
}
#[derive(Serialize, Deserialize)]
struct Saved {
    desktop: Desktop,
    refresh: String,
}

type OAuth = BasicClient<EndpointSet, EndpointNotSet, EndpointNotSet, EndpointNotSet, EndpointSet>;

fn client(config: &Desktop) -> Result<OAuth> {
    ensure!(
        config.client_id.ends_with(".apps.googleusercontent.com")
            && !config.client_secret.is_empty(),
        "Invalid Google Desktop OAuth client"
    );
    Ok(BasicClient::new(ClientId::new(config.client_id.clone()))
        .set_client_secret(ClientSecret::new(config.client_secret.clone()))
        .set_auth_type(AuthType::RequestBody)
        .set_auth_uri(AuthUrl::new(
            "https://accounts.google.com/o/oauth2/v2/auth".into(),
        )?)
        .set_token_uri(TokenUrl::new("https://oauth2.googleapis.com/token".into())?))
}

fn entry() -> Result<keyring::Entry> {
    keyring::Entry::new(crate::paths::APP_ID, "google-youtube").map_err(|_| anyhow!(STORE))
}
fn read(entry: &keyring::Entry) -> Result<Option<Saved>> {
    match entry.get_secret() {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(|_| anyhow!("Unreadable Google credentials. Run groove --google-logout")),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(_) => bail!(STORE),
    }
}
fn save(entry: &keyring::Entry, saved: &Saved) -> Result<()> {
    entry
        .set_secret(&serde_json::to_vec(saved)?)
        .map_err(|_| anyhow!(STORE))
}

// Ignore unrelated requests (e.g. browser probes). Only a matching state can
// complete or cancel the request. Never print the request line or the code.
fn callback(line: &str, expected: &str) -> Option<Result<AuthorizationCode>> {
    let mut fields = line.split_whitespace();
    if fields.next()? != "GET" {
        return None;
    }
    let query = fields.next()?.strip_prefix("/?")?;
    let url = Url::parse(&format!("http://127.0.0.1/?{query}")).ok()?;
    let mut state = None;
    let mut code = None;
    let mut denied = false;
    for (key, value) in url.query_pairs() {
        match key.as_ref() {
            "state" if state.is_none() => state = Some(value),
            "code" if code.is_none() => code = Some(value),
            "state" | "code" => return None,
            "error" => denied = true,
            _ => {}
        }
    }
    if state.as_deref() != Some(expected) {
        return None;
    }
    if denied {
        return Some(Err(anyhow!(
            "Google authorization was declined or cancelled"
        )));
    }
    Some(
        code.filter(|c| !c.is_empty())
            .map(|c| AuthorizationCode::new(c.into_owned()))
            .context("Missing Google authorization code"),
    )
}

fn receive(listener: TcpListener, state: &str) -> Result<AuthorizationCode> {
    listener.set_nonblocking(true)?;
    let deadline = Instant::now() + Duration::from_secs(180);
    while Instant::now() < deadline {
        let (mut stream, _) = match listener.accept() {
            Ok(v) => v,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(80));
                continue;
            }
            Err(e) => return Err(e.into()),
        };
        stream.set_nonblocking(false)?;
        stream.set_read_timeout(Some(Duration::from_secs(2)))?;
        stream.set_write_timeout(Some(Duration::from_secs(2)))?;
        let mut reader = BufReader::new((&stream).take(16384));
        let mut line = String::new();
        if reader.read_line(&mut line).is_err() || !line.ends_with('\n') {
            continue;
        }
        let result = callback(&line, state);
        let (status, msg) = match &result {
            None => ("400 Bad Request", "Invalid request."),
            Some(Err(_)) => ("400 Bad Request", "Sign-in cancelled. Return to Groove."),
            Some(Ok(_)) => (
                "200 OK",
                "Return to Groove to check the import. You can close this tab.",
            ),
        };
        let _ = write!(
            stream,
            "HTTP/1.1 {status}\r\nContent-Type: text/plain; charset=utf-8\r\n\
             Content-Length: {}\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\n\
             Connection: close\r\n\r\n{msg}",
            msg.len()
        );
        if let Some(outcome) = result {
            return outcome;
        }
    }
    bail!("Google sign-in timed out. {LOGIN}")
}

pub(super) fn login(http: &Client, path: &Path) -> Result<String> {
    let bytes = std::fs::read(path).context("Cannot read Google Desktop client JSON")?;
    let Download { installed: desktop } = serde_json::from_slice(&bytes)
        .map_err(|_| anyhow!("Download a Desktop app OAuth client JSON from Google Cloud"))?;
    let store = entry()?;
    connect(http, &store, desktop, |url| {
        let terminal = crossterm::terminal::is_raw_mode_enabled().unwrap_or(false);
        if !terminal {
            eprintln!("Approve read-only YouTube access in your browser. Groove will cache your playlists and likes locally.");
        }
        if webbrowser::open(url.as_str()).is_err() {
            ensure!(!terminal, "Cannot open your browser. {LOGIN}");
            eprintln!("Open this URL on this computer within 3 minutes:\n{url}");
        }
        Ok(())
    })
}

fn connect(
    http: &impl oauth2::SyncHttpClient,
    store: &keyring::Entry,
    desktop: Desktop,
    open: impl FnOnce(&Url) -> Result<()>,
) -> Result<String> {
    let oauth = client(&desktop)?;
    ensure!(
        read(store)?.is_none(),
        "Already connected. Use --google-sync or --google-logout before switching accounts"
    );
    let listener = TcpListener::bind(("127.0.0.1", 0))?;
    let oauth = oauth.set_redirect_uri(RedirectUrl::new(format!(
        "http://{}/",
        listener.local_addr()?
    ))?);
    let (challenge, verifier) = PkceCodeChallenge::new_random_sha256();
    let (url, state) = oauth
        .authorize_url(CsrfToken::new_random)
        .add_scope(Scope::new(SCOPE.into()))
        .add_extra_param("access_type", "offline")
        .add_extra_param("prompt", "select_account consent")
        .set_pkce_challenge(challenge)
        .url();
    open(&url)?;
    let code = receive(listener, state.secret())?;
    let token = oauth
        .exchange_code(code)
        .set_pkce_verifier(verifier)
        .request(http)
        .map_err(|_| {
            anyhow!("Google token exchange failed. Check your desktop client and retry.")
        })?;
    let refresh = token
        .refresh_token()
        .context("No refresh token returned. Revoke the app in Google Account and retry.")?
        .secret()
        .clone();
    save(store, &Saved { desktop, refresh })?;
    Ok(token.access_token().secret().to_owned())
}

pub(super) fn refresh(http: &Client) -> Result<String> {
    renew(http, &entry()?)
}

fn renew(http: &impl oauth2::SyncHttpClient, store: &keyring::Entry) -> Result<String> {
    let mut saved = read(store)?.context(LOGIN)?;
    let token = client(&saved.desktop)?
        .exchange_refresh_token(&RefreshToken::new(saved.refresh.clone()))
        .request(http)
        .map_err(|err| match err {
            RequestTokenError::ServerResponse(e)
                if e.error() == &BasicErrorResponseType::InvalidGrant =>
            {
                anyhow!(Expired)
            }
            _ => anyhow!("Unable to refresh Google access. Check connectivity and retry."),
        })?;
    if let Some(new) = token.refresh_token() {
        saved.refresh = new.secret().clone();
        save(store, &saved)?;
    }
    Ok(token.access_token().secret().to_owned())
}

#[derive(Debug)]
pub(super) struct Expired;
impl std::fmt::Display for Expired {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Google access expired. {LOGIN}")
    }
}
impl std::error::Error for Expired {}

pub(super) fn forget(revoke: bool) -> Result<()> {
    let store = entry()?;
    let saved = read(&store);
    match store.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => {}
        Err(_) => bail!(STORE),
    }
    if revoke {
        let failure = "Local credentials cleared. Remove Google access at https://myaccount.google.com/connections";
        if let Some(saved) = saved.map_err(|_| anyhow!(failure))? {
            let resp = super::http()?
                .post("https://oauth2.googleapis.com/revoke")
                .form(&[("token", saved.refresh)])
                .send()
                .map_err(|_| anyhow!(failure))?;
            ensure!(resp.status().is_success(), failure);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn browser_loopback_exchange_and_refresh() {
        use std::{collections::HashMap, net::TcpStream};
        let entry =
            keyring::Entry::new_with_credential(Box::new(keyring::mock::MockCredential::default()));
        let desktop = Desktop {
            client_id: "demo.apps.googleusercontent.com".into(),
            client_secret: "test-secret".into(),
        };
        let fake_http = |req: oauth2::HttpRequest| -> std::io::Result<oauth2::HttpResponse> {
            assert_eq!(req.uri().to_string(), "https://oauth2.googleapis.com/token");
            let body = std::str::from_utf8(req.body()).unwrap();
            let response = if body.contains("grant_type=authorization_code") {
                assert!(body.contains("code_verifier=") && body.contains("code=sample"));
                r#"{"access_token":"temporary","token_type":"Bearer","refresh_token":"persistent"}"#
            } else {
                assert!(
                    body.contains("grant_type=refresh_token")
                        && body.contains("refresh_token=persistent")
                );
                r#"{"access_token":"renewed","token_type":"Bearer"}"#
            };
            Ok(oauth2::http::Response::new(response.as_bytes().to_vec()))
        };
        let token = connect(&fake_http, &entry, desktop, |url| {
            let params: HashMap<_, _> = url.query_pairs().collect();
            assert_eq!(url.host_str(), Some("accounts.google.com"));
            assert_eq!(params["scope"], SCOPE);
            assert_eq!(params["access_type"], "offline");
            assert_eq!(params["code_challenge_method"], "S256");
            assert!(!url.as_str().contains("test-secret"));
            let redirect = Url::parse(&params["redirect_uri"])?;
            assert_eq!(redirect.host_str(), Some("127.0.0.1"));
            let mut socket = TcpStream::connect(("127.0.0.1", redirect.port().unwrap()))?;
            write!(
                socket,
                "GET /?code=sample&state={} HTTP/1.1\r\nHost: localhost\r\n\r\n",
                params["state"]
            )?;
            Ok(())
        })
        .unwrap();
        assert_eq!(token, "temporary");
        assert_eq!(renew(&fake_http, &entry).unwrap(), "renewed");
        assert_eq!(read(&entry).unwrap().unwrap().refresh, "persistent");
        entry.delete_credential().unwrap();
        assert!(read(&entry).unwrap().is_none());
    }

    #[test]
    fn state_and_path_are_required() {
        for line in [
            "GET /?code=x",
            "GET /?state=no&code=x",
            "GET /?state=ok&state=no&code=x",
            "GET /other?state=ok&code=x",
            "POST /?state=ok&code=x",
        ] {
            assert!(callback(line, "ok").is_none());
        }
        assert!(callback("GET /?state=ok&error=access_denied", "ok")
            .unwrap()
            .is_err());
        assert_eq!(
            callback("GET /?state=ok&code=hello%2Bworld HTTP/1.1", "ok")
                .unwrap()
                .unwrap()
                .secret(),
            "hello+world"
        );
    }
    #[test]
    fn rejects_web_clients() {
        assert!(serde_json::from_str::<Download>(
            r#"{"web":{"client_id":"test","client_secret":"test"}}"#
        )
        .is_err());
    }
}
