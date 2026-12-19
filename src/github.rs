//! Release checks only read metadata. Downloading requires an explicit UI action.
use crate::catalog::{AppSpec, SELF_ID, SELF_REPO};
use anyhow::{Context, Result, bail, ensure};
use ed25519_dalek::{Signature, VerifyingKey};
use reqwest::{
    StatusCode,
    blocking::{Client, RequestBuilder},
};
use semver::Version;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::io::Read;
use std::time::Duration;

const METADATA_LIMIT: u64 = 2 * 1024 * 1024;
const ASSET_LIMIT: u64 = 160 * 1024 * 1024;

#[derive(Clone, Debug, Deserialize)]
struct Asset {
    id: u64,
    name: String,
    size: u64,
    digest: Option<String>,
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    assets: Vec<Asset>,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
}

#[derive(Clone, Debug)]
pub struct Offer {
    pub version: Version,
    asset: Asset,
    signature: Option<u64>,
}

impl Offer {
    pub fn size_mb(&self) -> f64 {
        self.asset.size as f64 / 1_000_000.
    }
}

fn release_for(spec: &AppSpec, release: Release) -> Result<Option<Offer>> {
    if release.draft || release.prerelease {
        return Ok(None);
    }
    let version = Version::parse(release.tag_name.trim_start_matches('v'))
        .context("Neplatná verzia na GitHube.")?;
    if !version.pre.is_empty() || !version.build.is_empty() {
        return Ok(None);
    }
    let name = spec
        .package()?
        .asset
        .replace("{version}", &version.to_string());
    let Some(asset) = release.assets.iter().find(|a| a.name == name) else {
        return Ok(None);
    };
    ensure!(
        (1..=ASSET_LIMIT).contains(&asset.size),
        "Neplatná veľkosť balíka."
    );
    let signature = release
        .assets
        .iter()
        .find(|a| a.name == format!("{name}.sig") && a.size == 64)
        .map(|a| a.id);
    let digest = asset
        .digest
        .as_deref()
        .and_then(|d| d.strip_prefix("sha256:"))
        .context("Balíku chýba SHA-256.")?;
    ensure!(
        digest.len() == 64 && digest.bytes().all(|c| c.is_ascii_hexdigit()),
        "Neplatný SHA-256."
    );
    if spec.key.is_some() && signature.is_none() {
        ensure!(
            legacy_digest(&spec.id, &name) == Some(digest),
            "Vydanie nemá platný podpisový súbor."
        );
    }
    Ok(Some(Offer {
        version,
        asset: asset.clone(),
        signature,
    }))
}

// Choose the nearest *older* stable version, not GitHub's listing order.
// A malformed or untrusted package must not bypass the normal release checks.
fn previous_release(
    spec: &AppSpec,
    releases: Vec<Release>,
    before: &Version,
) -> Result<Option<Offer>> {
    let mut candidates: Vec<_> = releases
        .into_iter()
        .filter(|r| !r.draft && !r.prerelease)
        .filter_map(|r| {
            let version = Version::parse(r.tag_name.trim_start_matches('v')).ok()?;
            (version.pre.is_empty() && version.build.is_empty() && version < *before)
                .then_some((version, r))
        })
        .collect();
    candidates.sort_by(|a, b| b.0.cmp(&a.0));
    for (_, release) in candidates {
        if let Some(offer) = release_for(spec, release)? {
            return Ok(Some(offer));
        }
    }
    Ok(None)
}

// Exact historical files from before signing. Never trust a new unsigned build.
fn legacy_digest(id: &str, name: &str) -> Option<&'static str> {
    Some(match (id, name) {
        ("100mscript", "100mscript_0.4.0_macos_arm64.zip") => {
            "e621262319240a71ea6095764b83c1ac5b53dcff7a3fd91bb8a74753bea8d06d"
        }
        ("100mscript", "100mscript_0.4.0_windows_x64.zip") => {
            "4e643ee8f7df2fe5bfda7f30a6bab97e016f9aba267464aeefe27f166ab9d2d4"
        }
        ("xmltocsv", "XmlToCsv_0.2.0.exe") => {
            "593da8f244137bd1f3a2307cb6e9fcb4d4655b3875cb187364e2197104c0005d"
        }
        ("xmltocsv", "XmlToCsv_0.1.1.exe") => {
            "cb39bcea8d5b7e5be572c31eb3a941fc0718ac2c42085c55cdcea395450fffd6"
        }
        _ => return None,
    })
}

pub fn verify(spec: &AppSpec, offer: &Offer, data: &[u8], signature: Option<&[u8]>) -> Result<()> {
    let digest = hex::encode(Sha256::digest(data));
    ensure!(
        data.len() as u64 == offer.asset.size
            && offer.asset.digest == Some(format!("sha256:{digest}")),
        "Kontrolný súčet balíka nesedí. Pôvodná verzia zostáva zachovaná."
    );
    if let Some(key) = &spec.key {
        if let Some(sig) = signature {
            let bytes: [u8; 32] = hex::decode(key)?
                .try_into()
                .ok()
                .context("Neplatný kľúč.")?;
            let message = format!("{digest}  {}\n", offer.asset.name);
            VerifyingKey::from_bytes(&bytes)?
                .verify_strict(message.as_bytes(), &Signature::from_slice(sig)?)
                .context("Neplatný digitálny podpis balíka.")?;
        } else {
            ensure!(
                legacy_digest(&spec.id, &offer.asset.name) == Some(&digest),
                "Chýba podpis balíka."
            );
        }
    }
    Ok(())
}

pub struct Github {
    http: Client,
}

impl Github {
    pub fn new() -> Result<Self> {
        Ok(Self {
            http: Client::builder()
                .https_only(true)
                .user_agent(concat!("Collector/", env!("CARGO_PKG_VERSION")))
                .connect_timeout(Duration::from_secs(8))
                .timeout(Duration::from_secs(150))
                .build()?,
        })
    }

    pub fn check(&self, spec: &AppSpec) -> Result<Option<Offer>> {
        let data = self.get(
            spec,
            "releases/latest",
            "application/vnd.github+json",
            METADATA_LIMIT,
        )?;
        release_for(spec, serde_json::from_slice(&data)?)
    }

    pub fn previous(&self, spec: &AppSpec, before: &Version) -> Result<Option<Offer>> {
        ensure!(
            spec.id != SELF_ID,
            "Collector sa dá aktualizovať iba na novšiu verziu."
        );
        let data = self.get(
            spec,
            "releases?per_page=20",
            "application/vnd.github+json",
            METADATA_LIMIT,
        )?;
        previous_release(spec, serde_json::from_slice(&data)?, before)
    }

    pub fn download(&self, spec: &AppSpec, offer: &Offer) -> Result<Vec<u8>> {
        let fetch = |id, size| {
            self.get(
                spec,
                &format!("releases/assets/{id}"),
                "application/octet-stream",
                size,
            )
        };
        let sig = offer.signature.map(|id| fetch(id, 64)).transpose()?;
        let data = fetch(offer.asset.id, offer.asset.size)?;
        verify(spec, offer, &data, sig.as_deref())?;
        Ok(data)
    }

    fn request(&self, repo: &str, endpoint: &str, accept: &str, limit: u64) -> RequestBuilder {
        let request = self
            .http
            .get(format!("https://api.github.com/repos/{repo}/{endpoint}"))
            .header("Accept", accept);
        if limit <= METADATA_LIMIT {
            request.timeout(Duration::from_secs(20))
        } else {
            request
        }
    }

    fn get(&self, spec: &AppSpec, endpoint: &str, accept: &str, limit: u64) -> Result<Vec<u8>> {
        // Public metadata, signatures and executables all work without GitHub CLI.
        // Never send a stale token on the first request, even on a developer's Mac.
        let request = || self.request(&spec.repo, endpoint, accept, limit);
        let send = |req: RequestBuilder| {
            req.send()
                .map_err(|_| anyhow::anyhow!("GitHub nie je dostupný. Skontroluj pripojenie."))
        };
        let mut response = send(request())?;
        if allow_private_retry(spec, response.status())
            && let Ok(token) = std::env::var("COLLECTOR_GITHUB_TOKEN")
            && !token.trim().is_empty()
        {
            response = send(request().bearer_auth(token.trim()))?;
        }
        let code = response.status();
        match code {
            StatusCode::FORBIDDEN | StatusCode::TOO_MANY_REQUESTS => {
                bail!("GitHub obmedzil prístup. Skús to neskôr.")
            }
            StatusCode::NOT_FOUND => bail!("Vydanie alebo súbor na GitHube nie je dostupný."),
            _ => ensure!(
                code.is_success(),
                "GitHub nevrátil balík (HTTP {}).",
                code.as_u16()
            ),
        }
        read_limited(response, limit)
    }
}

// GitHub conceals private repositories behind 404. Only the original Collector
// may retry with an explicitly configured read token, never a mirror or a tool.
fn allow_private_retry(spec: &AppSpec, status: StatusCode) -> bool {
    status == StatusCode::NOT_FOUND && spec.id == SELF_ID && spec.repo == SELF_REPO
}

fn read_limited(input: impl Read, limit: u64) -> Result<Vec<u8>> {
    let mut output = Vec::new();
    input
        .take(limit + 1)
        .read_to_end(&mut output)
        .context("Čítanie súboru zlyhalo.")?;
    ensure!(
        output.len() as u64 <= limit,
        "Súbor prekročil povolenú veľkosť."
    );
    Ok(output)
}

#[cfg(any(test, all(feature = "preview", target_os = "macos")))]
impl Offer {
    pub fn fixture(version: Version) -> Self {
        Self {
            version,
            asset: Asset {
                id: 1,
                name: "test.zip".into(),
                size: 13_000_000,
                digest: None,
            },
            signature: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    #[test]
    fn public_requests_do_not_need_credentials() {
        let github = Github::new().unwrap();
        let mut spec = AppSpec::collector();
        spec.repo = SELF_REPO.into();
        for path in ["releases/latest", "releases/assets/42"] {
            let req = github
                .request(&spec.repo, path, "application/octet-stream", 64)
                .build()
                .unwrap();
            assert!(!req.headers().contains_key(reqwest::header::AUTHORIZATION));
            assert_eq!(req.url().path(), format!("/repos/{SELF_REPO}/{path}"));
        }
        for status in [
            StatusCode::OK,
            StatusCode::FORBIDDEN,
            StatusCode::TOO_MANY_REQUESTS,
        ] {
            assert!(!allow_private_retry(&spec, status));
        }
        assert!(allow_private_retry(&spec, StatusCode::NOT_FOUND));
        spec.repo = "org/mirror".into();
        assert!(!allow_private_retry(&spec, StatusCode::NOT_FOUND));
        spec.repo = SELF_REPO.into();
        spec.id = "tool".into();
        assert!(!allow_private_retry(&spec, StatusCode::NOT_FOUND));
    }

    #[test]
    #[ignore = "Downloads the current public, signed Windows update"]
    fn public_collector_download() {
        let github = Github::new().unwrap();
        let spec = crate::catalog::windows_release_fixture(AppSpec::collector());
        let offer = github
            .check(&spec)
            .unwrap()
            .expect("signed Windows release");
        assert!(offer.signature.is_some());
        let data = github.download(&spec, &offer).unwrap();
        assert!(data.starts_with(b"MZ"));
        println!("Collector {} verified", offer.version);
    }

    #[test]
    fn signatures_bind_bytes_version_and_platform() {
        let mut spec = AppSpec::collector();
        let signing = SigningKey::from_bytes(&[7; 32]);
        spec.key = Some(hex::encode(signing.verifying_key().as_bytes()));
        let data = b"example";
        let digest = hex::encode(Sha256::digest(data));
        let name = "Collector_0.2.0.exe";
        let mut offer = Offer {
            version: Version::new(0, 2, 0),
            asset: Asset {
                id: 1,
                name: name.into(),
                size: 7,
                digest: Some(format!("sha256:{digest}")),
            },
            signature: Some(2),
        };
        let signature = signing
            .sign(format!("{digest}  {name}\n").as_bytes())
            .to_bytes();
        assert!(verify(&spec, &offer, data, Some(&signature)).is_ok());
        assert!(verify(&spec, &offer, data, None).is_err());
        assert!(verify(&spec, &offer, b"examplE", Some(&signature)).is_err());
        offer.asset.name = "Collector_0.3.0.exe".into();
        assert!(verify(&spec, &offer, data, Some(&signature)).is_err());
        assert!(verify(&spec, &offer, data, Some(&[1; 64])).is_err());
        assert!(read_limited(&data[..], 3).is_err());
    }

    fn windows_release(tag: &str) -> Release {
        let name = format!("XmlToCsv_{}.exe", tag.trim_start_matches('v'));
        Release {
            tag_name: tag.into(),
            assets: vec![
                Asset {
                    id: 1,
                    name: name.clone(),
                    size: 120,
                    digest: Some(format!("sha256:{}", "a".repeat(64))),
                },
                Asset {
                    id: 2,
                    name: format!("{name}.sig"),
                    size: 64,
                    digest: None,
                },
            ],
            draft: false,
            prerelease: false,
        }
    }

    #[test]
    fn previous_is_the_closest_stable_version_for_the_same_platform() {
        let xml = crate::catalog::parse(crate::catalog::BUILTINS)
            .unwrap()
            .remove(1);
        let spec = crate::catalog::windows_release_fixture(xml);
        let before = Version::new(1, 0, 0);
        let mut draft = windows_release("v0.14.0");
        draft.draft = true;
        let mut beta = windows_release("v0.13.0");
        beta.prerelease = true;
        let mut wrong = windows_release("v0.12.0");
        wrong.assets[0].name = "XmlToCsv_0.12.0_macos_arm64.zip".into();
        let other = vec![
            draft,
            beta,
            wrong,
            windows_release("v0.11.0-alpha"),
            windows_release("v0.11.0+build"),
            windows_release("not-a-version"),
            windows_release("v1.0.0"),
            windows_release("v1.1.0"),
        ];
        assert!(previous_release(&spec, other, &before).unwrap().is_none());
        let releases = vec![
            windows_release("v0.9.0"),
            windows_release("v0.10.0"),
            windows_release("v0.1.0"),
        ];
        let result = previous_release(&spec, releases, &before).unwrap().unwrap();
        assert_eq!(result.version, Version::new(0, 10, 0));
        assert_eq!(result.asset.name, "XmlToCsv_0.10.0.exe");
    }

    #[test]
    fn history_rejects_unsigned_and_replaced_legacy_files() {
        let xml = crate::catalog::parse(crate::catalog::BUILTINS)
            .unwrap()
            .remove(1);
        let spec = crate::catalog::windows_release_fixture(xml);
        let before = Version::new(0, 2, 0);
        let mut unsigned = windows_release("v0.1.2");
        unsigned.assets.pop();
        assert!(previous_release(&spec, vec![unsigned], &before).is_err());
        let mut changed = windows_release("v0.1.1");
        changed.assets.pop();
        assert!(previous_release(&spec, vec![changed], &before).is_err());
        let mut pinned = windows_release("v0.1.1");
        pinned.assets.pop();
        pinned.assets[0].digest = Some(format!(
            "sha256:{}",
            legacy_digest("xmltocsv", "XmlToCsv_0.1.1.exe").unwrap()
        ));
        let result = previous_release(&spec, vec![pinned], &before)
            .unwrap()
            .unwrap();
        assert_eq!(result.version, Version::new(0, 1, 1));
        assert!(verify(&spec, &result, &[0; 120], None).is_err());
    }

    #[test]
    fn metadata_never_selects_another_platform_or_an_unsigned_upgrade() {
        let app = AppSpec::collector();
        let Ok(package) = app.package() else { return };
        let asset = package.asset.replace("{version}", "2.0.0");
        let make = |name: String| Release {
            tag_name: "v2.0.0".into(),
            assets: vec![Asset {
                id: 1,
                name,
                size: 120,
                digest: Some(format!("sha256:{}", "a".repeat(64))),
            }],
            draft: false,
            prerelease: false,
        };
        assert!(
            release_for(&app, make("foreign.zip".into()))
                .unwrap()
                .is_none()
        );
        assert!(release_for(&app, make(asset.clone())).is_err());
        let mut r = make(asset.clone());
        r.assets.push(Asset {
            id: 2,
            name: format!("{asset}.sig"),
            size: 64,
            digest: None,
        });
        assert_eq!(
            release_for(&app, r).unwrap().unwrap().version,
            Version::new(2, 0, 0)
        );
    }
}
