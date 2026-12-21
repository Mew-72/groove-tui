//! Opt-in self-updater backed by GitHub Releases (`groove --update`).
//!
//! Queries the latest release on `Mew-72/groove-tui`, downloads the matching platform binary
//! into the directory containing the running executable, and swaps it in safely (renaming the
//! running `.exe` to `.old` on Windows, which is cleaned up on the next launch).

use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{bail, Context, Result};
use reqwest::blocking::Client;
use reqwest::StatusCode;
use serde::Deserialize;

pub const REPO: &str = "Mew-72/groove-tui";
pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

const API_TIMEOUT: Duration = Duration::from_secs(20);
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(120);
const MIN_BINARY_BYTES: u64 = 100 * 1024;

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct ReleaseAsset {
    pub name: String,
    pub browser_download_url: String,
    #[serde(default)]
    pub size: u64,
}

#[derive(Clone, Debug, Deserialize)]
struct ReleaseInfo {
    tag_name: String,
    #[serde(default)]
    html_url: String,
    #[serde(default)]
    assets: Vec<ReleaseAsset>,
}

/// Parses a semver-like tag (e.g. `"v0.2.1"`, `"0.2.1-beta.1"`) into `(major, minor, patch)`.
pub fn parse_version(tag: &str) -> Option<(u64, u64, u64)> {
    let trimmed = tag.trim().trim_start_matches(['v', 'V']);
    let core = trimmed.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

/// Returns `true` when `latest` is strictly newer than `current`.
pub fn is_newer(current: &str, latest: &str) -> bool {
    match (parse_version(current), parse_version(latest)) {
        (Some(cur), Some(lat)) => lat > cur,
        _ => false,
    }
}

/// Expected GitHub Release asset filename for the current OS and architecture.
pub fn expected_asset_name() -> Option<&'static str> {
    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    return Some("groove-windows-x86_64.exe");
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    return Some("groove-linux-x86_64");
    #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
    return Some("groove-linux-aarch64");
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    return Some("groove-macos-aarch64");
    #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
    return Some("groove-macos-x86_64");
    #[cfg(not(any(
        all(target_os = "windows", target_arch = "x86_64"),
        all(target_os = "linux", target_arch = "x86_64"),
        all(target_os = "linux", target_arch = "aarch64"),
        all(target_os = "macos", target_arch = "aarch64"),
        all(target_os = "macos", target_arch = "x86_64"),
    )))]
    return None;
}

/// Picks the matching release asset for `target_name` (falling back to plain `groove.exe` on Windows).
pub fn find_matching_asset<'a>(
    assets: &'a [ReleaseAsset],
    target_name: &str,
) -> Option<&'a ReleaseAsset> {
    assets
        .iter()
        .find(|a| a.name == target_name)
        .or_else(|| {
            if target_name.ends_with(".exe") {
                assets.iter().find(|a| a.name == "groove.exe")
            } else {
                assets.iter().find(|a| a.name == "groove")
            }
        })
}

fn old_binary_path(exe: &Path) -> PathBuf {
    let mut name = exe.as_os_str().to_os_string();
    name.push(".old");
    PathBuf::from(name)
}

fn temp_binary_path(exe: &Path) -> PathBuf {
    let mut name = exe.as_os_str().to_os_string();
    name.push(".update.tmp");
    PathBuf::from(name)
}

/// Removes a leftover `<exe>.old` file created by a previous Windows self-update.
pub fn cleanup_old_binary() {
    if let Ok(exe) = std::env::current_exe() {
        let old = old_binary_path(&exe);
        if old.exists() {
            let _ = fs::remove_file(&old);
        }
    }
}

fn download_to_temp(client: &Client, url: &str, expected_size: u64, dest: &Path) -> Result<u64> {
    let mut resp = client
        .get(url)
        .timeout(DOWNLOAD_TIMEOUT)
        .send()
        .with_context(|| format!("Failed to download update from {url}"))?;
    if !resp.status().is_success() {
        bail!("Download failed with HTTP {}", resp.status());
    }

    let mut file = File::create(dest)
        .with_context(|| format!("Could not create temp file {}", dest.display()))?;
    let written = std::io::copy(&mut resp, &mut file)
        .with_context(|| "Interrupted while writing downloaded update")?;
    file.flush()?;
    drop(file);

    if written < MIN_BINARY_BYTES {
        let _ = fs::remove_file(dest);
        bail!("Downloaded file is unexpectedly small ({written} bytes); aborting update.");
    }
    if expected_size > 0 && written != expected_size {
        let _ = fs::remove_file(dest);
        bail!("Downloaded size mismatch ({written} bytes, expected {expected_size}); aborting update.");
    }

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(dest)?.permissions();
        perms.set_mode(0o755);
        fs::set_permissions(dest, perms)?;
    }

    Ok(written)
}

fn replace_executable(exe: &Path, tmp: &Path) -> Result<()> {
    #[cfg(windows)]
    {
        let old = old_binary_path(exe);
        if old.exists() {
            let _ = fs::remove_file(&old);
        }
        // Windows allows renaming a running executable, though not overwriting it in place.
        fs::rename(exe, &old).with_context(|| {
            format!(
                "Could not move running executable aside ({} -> {})",
                exe.display(),
                old.display()
            )
        })?;
        if let Err(err) = fs::rename(tmp, exe) {
            let _ = fs::rename(&old, exe);
            return Err(err).with_context(|| {
                format!(
                    "Could not install new executable at {} (rolled back previous binary)",
                    exe.display()
                )
            });
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        fs::rename(tmp, exe).with_context(|| {
            format!(
                "Could not install new executable at {} (check folder permissions)",
                exe.display()
            )
        })
    }
}

/// Checks GitHub Releases for a newer version of Groove and replaces the running binary if found.
pub fn run_update() -> Result<()> {
    let target_name = expected_asset_name().ok_or_else(|| {
        anyhow::anyhow!(
            "Self-update is not supported for this OS/architecture ({} / {}).",
            std::env::consts::OS,
            std::env::consts::ARCH
        )
    })?;

    println!("Checking for Groove updates (current: v{CURRENT_VERSION})...");
    let client = Client::builder()
        .user_agent(format!("Groove/{CURRENT_VERSION}"))
        .timeout(API_TIMEOUT)
        .build()
        .context("Could not initialize HTTP client")?;

    let api_url = format!("https://api.github.com/repos/{REPO}/releases/latest");
    let resp = client
        .get(&api_url)
        .header("Accept", "application/vnd.github+json")
        .send()
        .with_context(|| format!("Failed to reach GitHub Releases ({api_url})"))?;

    if resp.status() == StatusCode::NOT_FOUND {
        bail!(
            "No published GitHub Release found yet for {REPO}.\n\
             Push a version tag (e.g. `git tag v{CURRENT_VERSION} && git push --tags`) to publish one via GitHub Actions."
        );
    }
    if !resp.status().is_success() {
        bail!("GitHub API returned HTTP {}", resp.status());
    }

    let release: ReleaseInfo = resp
        .json()
        .context("Could not parse GitHub Release response")?;

    if !is_newer(CURRENT_VERSION, &release.tag_name) {
        println!(
            "Groove v{CURRENT_VERSION} is already up to date (latest release: {}).",
            release.tag_name
        );
        return Ok(());
    }

    let asset = find_matching_asset(&release.assets, target_name).ok_or_else(|| {
        let names = if release.assets.is_empty() {
            "none".to_string()
        } else {
            release
                .assets
                .iter()
                .map(|a| a.name.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        };
        anyhow::anyhow!(
            "Release {} has no asset matching `{target_name}` (available: {names}).\nDownload manually: {}",
            release.tag_name,
            release.html_url
        )
    })?;

    let exe = std::env::current_exe().context("Could not locate the running executable")?;
    let tmp = temp_binary_path(&exe);

    println!(
        "Downloading {} ({:.1} MB)...",
        asset.name,
        asset.size as f64 / (1024.0 * 1024.0)
    );
    if let Err(err) = download_to_temp(&client, &asset.browser_download_url, asset.size, &tmp) {
        let _ = fs::remove_file(&tmp);
        return Err(err);
    }

    if let Err(err) = replace_executable(&exe, &tmp) {
        let _ = fs::remove_file(&tmp);
        return Err(err);
    }

    println!(
        "Updated Groove from v{CURRENT_VERSION} to {}!",
        release.tag_name
    );
    println!("Run `groove` again to launch the new version.");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_standard_and_prefixed_versions() {
        assert_eq!(parse_version("0.1.0"), Some((0, 1, 0)));
        assert_eq!(parse_version("v1.2.3"), Some((1, 2, 3)));
        assert_eq!(parse_version("V2.10.4-rc.1"), Some((2, 10, 4)));
        assert_eq!(parse_version("1.0.0+build.5"), Some((1, 0, 0)));
        assert_eq!(parse_version("1.2"), None);
        assert_eq!(parse_version("1.2.3.4"), None);
        assert_eq!(parse_version("not-a-version"), None);
    }

    #[test]
    fn compares_versions_correctly() {
        assert!(is_newer("0.1.0", "v0.1.1"));
        assert!(is_newer("0.1.9", "v0.2.0"));
        assert!(is_newer("0.9.9", "v1.0.0"));
        assert!(!is_newer("0.2.0", "v0.2.0"));
        assert!(!is_newer("0.2.0", "v0.1.9"));
        assert!(!is_newer("0.1.0", "nightly"));
    }

    #[test]
    fn matches_exact_and_fallback_assets() {
        let exact = ReleaseAsset {
            name: "groove-windows-x86_64.exe".into(),
            browser_download_url: "https://example/exact".into(),
            size: 123,
        };
        let fallback = ReleaseAsset {
            name: "groove.exe".into(),
            browser_download_url: "https://example/fallback".into(),
            size: 123,
        };
        assert_eq!(
            find_matching_asset(&[fallback.clone(), exact.clone()], "groove-windows-x86_64.exe"),
            Some(&exact)
        );
        assert_eq!(
            find_matching_asset(&[fallback.clone()], "groove-windows-x86_64.exe"),
            Some(&fallback)
        );
        assert_eq!(
            find_matching_asset(&[fallback], "groove-linux-x86_64"),
            None
        );
    }
}
