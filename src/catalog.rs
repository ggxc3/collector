use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use std::collections::BTreeSet;
use std::path::Path;

pub const SELF_ID: &str = "collector";
pub const SELF_REPO: &str = "ggxc3/collector";
pub const BUILTINS: &str = include_str!("../apps.toml");

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Package {
    pub asset: String,
    pub bin: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AppSpec {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub repo: String,
    pub key: Option<String>,
    pub windows: Option<Package>,
    pub macos: Option<Package>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Catalog {
    app: Vec<AppSpec>,
}

fn slug(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 100
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c))
}

/// Use the same portable subset for ZIP entries and catalog executables.
pub fn safe_relative(path: &str) -> bool {
    !path.is_empty()
        && path.len() < 512
        && path.split('/').all(|segment| {
            if segment.is_empty()
                || segment.ends_with(['.', ' '])
                || segment.contains(['\\', ':', '*', '?', '"', '<', '>', '|'])
                || segment.chars().any(char::is_control)
            {
                return false;
            }
            let stem = segment
                .split('.')
                .next()
                .unwrap()
                .trim_end()
                .to_ascii_uppercase();
            !matches!(
                stem.as_str(),
                "CON" | "NUL" | "AUX" | "PRN" | "CONIN$" | "CONOUT$"
            ) && !((stem.starts_with("COM") || stem.starts_with("LPT"))
                && stem.len() == 4
                && stem.as_bytes()[3].is_ascii_digit())
        })
}

pub fn parse(input: &str) -> Result<Vec<AppSpec>> {
    ensure!(input.len() < 128 * 1024, "Katalóg je príliš veľký.");
    let catalog: Catalog = toml::from_str(input).context("Neplatný katalóg aplikácií.")?;
    ensure!(
        (1..=64).contains(&catalog.app.len()),
        "Katalóg musí obsahovať 1 až 64 aplikácií."
    );
    let mut ids = BTreeSet::new();
    for spec in &catalog.app {
        let id = &spec.id;
        ensure!(
            slug(id)
                && safe_relative(id)
                && id == &id.to_ascii_lowercase()
                && id != SELF_ID
                && ids.insert(id),
            "Neplatné alebo duplicitné ID aplikácie: {id}"
        );
        let (owner, repo) = spec
            .repo
            .split_once('/')
            .context("Chýba vlastník repozitára.")?;
        ensure!(
            slug(owner) && slug(&repo.replace('.', "-")) && !matches!(repo, "." | ".."),
            "Neplatný repozitár pre {id}."
        );
        ensure!(
            !spec.name.trim().is_empty()
                && spec.name.len() <= 80
                && spec.description.len() <= 180
                && !spec
                    .name
                    .chars()
                    .chain(spec.description.chars())
                    .any(char::is_control),
            "Neplatný názov alebo popis pre {id}."
        );
        if let Some(key) = &spec.key {
            let bytes: [u8; 32] = hex::decode(key)?
                .try_into()
                .ok()
                .context("Kľúč musí mať 32 bajtov.")?;
            ed25519_dalek::VerifyingKey::from_bytes(&bytes)?;
        }
        for package in spec.windows.iter().chain(spec.macos.iter()) {
            let filename = package.asset.replace("{version}", "1.2.3");
            ensure!(
                package.asset.contains("{version}")
                    && safe_relative(&package.bin)
                    && filename
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || b"-_.".contains(&c))
                    && (filename.ends_with(".zip") || filename.ends_with(".exe")),
                "Neplatný balík pre {id}."
            );
        }
    }
    Ok(catalog.app)
}

impl AppSpec {
    pub fn collector() -> Self {
        Self {
            id: SELF_ID.into(),
            name: "Collector".into(),
            repo: option_env!("COLLECTOR_RELEASE_REPO")
                .filter(|s| !s.is_empty())
                .unwrap_or(SELF_REPO)
                .into(),
            description: "Pracovná plocha".into(),
            key: Some("bbc13af7523c14bfbb4391109855110a680e07a16f3dba42d7a734d7680edeb5".into()),
            windows: Some(Package {
                asset: "Collector_{version}.exe".into(),
                bin: "collector.exe".into(),
            }),
            macos: Some(Package {
                asset: "Collector_{version}_macos_arm64.zip".into(),
                bin: "Collector.app/Contents/MacOS/collector".into(),
            }),
        }
    }

    pub fn package(&self) -> Result<Package> {
        self.package_for(std::env::consts::OS, std::env::consts::ARCH)
    }

    pub fn package_for(&self, os: &str, arch: &str) -> Result<Package> {
        let id = &self.id;
        let package = match (os, arch) {
            ("macos", "aarch64") => self.macos.clone().unwrap_or_else(|| Package {
                asset: format!("{id}_{{version}}_macos_arm64.zip"),
                bin: format!("{id}.app/Contents/MacOS/{id}"),
            }),
            ("windows", "x86_64") => self.windows.clone().unwrap_or_else(|| Package {
                asset: format!("{id}_{{version}}.exe"),
                bin: format!("{id}.exe"),
            }),
            _ => anyhow::bail!("Balík je dostupný pre Windows x64 alebo Mac s Apple Silicon."),
        };
        ensure!(
            Path::new(&package.bin).is_relative(),
            "Absolútna cesta v balíku."
        );
        Ok(package)
    }
}

/// Live download tests inspect the published Windows files on either dev host.
/// Only the test fixture overrides the host package. No downloaded EXE is run.
#[cfg(test)]
pub fn windows_release_fixture(mut spec: AppSpec) -> AppSpec {
    spec.macos = Some(spec.package_for("windows", "x86_64").unwrap());
    spec
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn catalog_and_conventions() {
        let apps = parse(BUILTINS).unwrap();
        assert_eq!(
            apps[0].package_for("windows", "x86_64").unwrap().asset,
            "100mscript_{version}_windows_x64.zip"
        );
        assert_eq!(
            apps[1].package_for("macos", "aarch64").unwrap().bin,
            "XmlToCsv.app/Contents/MacOS/xmltocsv"
        );
        let text = "[[app]]\nid='demo'\nname='Demo'\nrepo='org/demo'\n";
        let demo = parse(text).unwrap().remove(0);
        assert_eq!(
            demo.package_for("windows", "x86_64").unwrap().bin,
            "demo.exe"
        );
        for bad in ["..", "collector", "a/b", "con", "Tool", "nul"] {
            assert!(parse(&text.replace("'demo'", &format!("'{bad}'"))).is_err());
        }
        assert!(parse(&text.repeat(2)).is_err());
        assert!(
            parse(&format!(
                "{text}macos={{asset='fake_{{version}}.zip',bin='../file'}}"
            ))
            .is_err()
        );
    }
    #[test]
    fn paths_are_portable() {
        for bad in [
            "",
            "a//b",
            "/tmp/file",
            "../app",
            "a/../b",
            "c:/fake",
            "a\\b",
            "a.",
            "com2.txt",
            "a/nul.jar",
            "a/aux",
            "a:b",
        ] {
            assert!(!safe_relative(bad), "{bad}");
        }
        assert!(safe_relative("Apps/Žltá.app/Contents/MacOS/bin"));
    }
}
