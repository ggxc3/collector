//! Release checks only read metadata. Downloading requires an explicit UI action.
use crate::catalog::{AppSpec, SELF_ID, SELF_REPO};
use anyhow::{Context, Result, bail, ensure};
use ed25519_dalek::{Signature, VerifyingKey};
use reqwest::blocking::Client;
use semver::Version;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::PathBuf;
use std::process::{Command, Stdio};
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

// The final releases before signing was enabled. Never trust a new unsigned build.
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

    pub fn catalog(&self) -> Result<String> {
        let data = self.get(
            SELF_REPO,
            "contents/apps.toml?ref=main",
            "application/vnd.github.raw+json",
            128 * 1024,
        )?;
        Ok(String::from_utf8(data)?)
    }

    pub fn check(&self, spec: &AppSpec) -> Result<Option<Offer>> {
        let private = spec.id == SELF_ID;
        let endpoint = if private {
            "releases?per_page=20"
        } else {
            "releases/latest"
        };
        let data = self.get(
            &spec.repo,
            endpoint,
            "application/vnd.github+json",
            METADATA_LIMIT,
        )?;
        if private {
            let releases: Vec<Release> = serde_json::from_slice(&data)?;
            let Some(release) = releases.into_iter().find(|r| !r.draft && !r.prerelease) else {
                return Ok(None);
            };
            release_for(spec, release)
        } else {
            release_for(spec, serde_json::from_slice(&data)?)
        }
    }

    pub fn download(&self, spec: &AppSpec, offer: &Offer) -> Result<Vec<u8>> {
        let fetch = |id, size| {
            self.get(
                &spec.repo,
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

    fn get(&self, repo: &str, endpoint: &str, accept: &str, limit: u64) -> Result<Vec<u8>> {
        let path = format!("repos/{repo}/{endpoint}");
        let mut req = self
            .http
            .get(format!("https://api.github.com/{path}"))
            .header("Accept", accept);
        if repo == SELF_REPO {
            if let Ok(token) = std::env::var("COLLECTOR_GITHUB_TOKEN") {
                req = req.bearer_auth(token);
            } else {
                return private_api(&path, accept, limit);
            }
        }
        if limit <= METADATA_LIMIT {
            req = req.timeout(Duration::from_secs(20));
        }
        let response = req
            .send()
            .map_err(|_| anyhow::anyhow!("GitHub nie je dostupný. Skontroluj pripojenie."))?;
        let code = response.status();
        if code.as_u16() == 403 || code.as_u16() == 429 {
            bail!("GitHub obmedzil prístup. Skús to neskôr.");
        }
        ensure!(
            code.is_success(),
            "GitHub nevrátil balík (HTTP {}).",
            code.as_u16()
        );
        read_limited(response, limit)
    }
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

// Delegate authenticated requests to the installed CLI, without extracting its credentials.
fn private_api(path: &str, accept: &str, limit: u64) -> Result<Vec<u8>> {
    let exe = [
        "/opt/homebrew/bin/gh",
        "/usr/local/bin/gh",
        r"C:\Program Files\GitHub CLI\gh.exe",
    ]
    .into_iter()
    .map(PathBuf::from)
    .find(|p| p.is_absolute() && p.is_file())
    .context("Súkromný Collector vyžaduje prihlásenie cez GitHub CLI alebo prístupový token.")?;
    let mut cmd = Command::new(exe);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let mut child = cmd
        .args([
            "api",
            "--hostname",
            "github.com",
            "-H",
            &format!("Accept: {accept}"),
            path,
        ])
        .env("GH_PROMPT_DISABLED", "1")
        .env("GH_NO_UPDATE_NOTIFIER", "1")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()?;
    let stream = child.stdout.take().unwrap();
    let reader = std::thread::spawn(move || read_limited(stream, limit));
    let deadline = std::time::Instant::now()
        + Duration::from_secs(if limit <= METADATA_LIMIT { 25 } else { 160 });
    while child.try_wait()?.is_none() {
        if std::time::Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            bail!("GitHub neodpovedal včas.");
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let data = reader
        .join()
        .map_err(|_| anyhow::anyhow!("Čítanie zlyhalo."))??;
    ensure!(
        child.wait()?.success(),
        "Súkromný Collector nie je dostupný. Skontroluj pripojenie a prihlásenie v GitHub CLI."
    );
    Ok(data)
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
