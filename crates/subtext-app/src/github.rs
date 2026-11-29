//! Reading this project's releases from GitHub.
//!
//! GPUI Kit 0.11.0 dropped the `github` module that its `http_client`
//! re-export used to carry: Zed's `gpui-pre-http-client` 0.3.14 no longer
//! ships it. The update checker needs only the small part that asks GitHub's
//! Releases API for a repository's newest release, so it lives here now.
//!
//! Adapted from `gpui-pre-http-client` 0.3.10's `github` module (Apache-2.0),
//! keeping the two payload types and `latest_github_release` the updater uses.

use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context as _, Result, bail};
use futures::AsyncReadExt as _;
use gpui_kit::http_client::{AsyncBody, HttpClient, HttpRequestExt as _, RedirectPolicy, Request};
use serde::{Deserialize, Deserializer};

const GITHUB_API_URL: &str = "https://api.github.com";
const GITHUB_RELEASE_REQUEST_TIMEOUT: Duration = Duration::from_secs(10);

/// One entry of the Releases API, with the fields the updater reads.
#[derive(Deserialize, Debug)]
pub struct GithubRelease {
    pub tag_name: String,
    #[serde(rename = "prerelease")]
    pub pre_release: bool,
    pub assets: Vec<GithubReleaseAsset>,
    pub tarball_url: String,
    pub zipball_url: String,
}

/// One downloadable file attached to a release.
#[derive(Deserialize, Debug)]
pub struct GithubReleaseAsset {
    pub name: String,
    pub browser_download_url: String,
    #[serde(default, deserialize_with = "deserialize_sha256_digest")]
    pub digest: Option<String>,
}

fn deserialize_sha256_digest<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
where
    D: Deserializer<'de>,
{
    const PREFIX: &str = "sha256:";

    let mut digest = Option::<String>::deserialize(deserializer)?;
    if let Some(digest) = digest.as_mut()
        && digest.starts_with(PREFIX)
    {
        digest.replace_range(..PREFIX.len(), "");
    }
    Ok(digest)
}

/// The newest release on the requested channel.
///
/// `require_assets` skips releases whose files are still uploading; the update
/// checker passes `false` because such a release's page is a usable fallback.
/// GitHub sends the releases newest-first, so the first match is the newest.
pub async fn latest_github_release(
    repo_name_with_owner: &str,
    require_assets: bool,
    pre_release: bool,
    http: Arc<dyn HttpClient>,
) -> anyhow::Result<GithubRelease> {
    let url = format!("{GITHUB_API_URL}/repos/{repo_name_with_owner}/releases");
    let request = github_api_request(&url)?;

    let mut response = http
        .send(request)
        .await
        .context("error fetching latest release")?;

    let mut body = Vec::new();
    response
        .body_mut()
        .read_to_end(&mut body)
        .await
        .context("error reading latest release")?;

    if response.status().is_client_error() {
        let text = String::from_utf8_lossy(body.as_slice());
        bail!(
            "status error {}, response: {text:?}",
            response.status().as_u16()
        );
    }

    let releases = match serde_json::from_slice::<Vec<GithubRelease>>(body.as_slice()) {
        Ok(releases) => releases,
        Err(err) => {
            log::error!("Error deserializing: {err:?}");
            log::error!(
                "GitHub API response text: {:?}",
                String::from_utf8_lossy(body.as_slice())
            );
            anyhow::bail!("error deserializing latest release: {err:?}");
        }
    };

    releases
        .into_iter()
        .filter(|release| !require_assets || !release.assets.is_empty())
        .find(|release| release.pre_release == pre_release)
        .context("finding a prerelease")
}

fn github_api_request(url: &str) -> Result<Request<AsyncBody>> {
    Request::get(url)
        .follow_redirects(RedirectPolicy::FollowAll)
        .timeout(GITHUB_RELEASE_REQUEST_TIMEOUT)
        .when_some(std::env::var("GITHUB_TOKEN").ok(), |builder, token| {
            builder.header("Authorization", format!("Bearer {token}"))
        })
        .body(AsyncBody::empty())
        .context("building the GitHub releases request")
}
