use crate::catalog::{self, AppSpec, Package, SELF_ID, safe_relative};
use crate::github::{Github, Offer};
use anyhow::{Context, Result, bail, ensure};
use semver::Version;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{self, Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use tempfile::{NamedTempFile, TempDir};
use zip::ZipArchive;

#[derive(Clone)]
pub struct Store {
    pub root: PathBuf,
    pub tools: PathBuf,
}

#[derive(Clone, Debug)]
pub struct Installed {
    pub version: Version,
    pub exe: PathBuf,
    pub previous: Option<Version>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Build {
    version: Version,
    folder: String,
    hash: String,
}

#[derive(Default, Serialize, Deserialize)]
struct State {
    current: Option<Build>,
    previous: Option<Build>,
}

pub fn current_version() -> Version {
    Version::parse(env!("CARGO_PKG_VERSION")).unwrap()
}

fn atomic_write(path: &Path, data: &[u8]) -> Result<()> {
    let parent = path.parent().context("Chýba priečinok.")?;
    fs::create_dir_all(parent)?;
    let mut tmp = NamedTempFile::new_in(parent)?;
    tmp.write_all(data)?;
    tmp.as_file().sync_all()?;
    tmp.persist(path)?;
    Ok(())
}

fn read_state(dir: &Path) -> Result<State> {
    match fs::read(dir.join("active.json")) {
        Ok(data) => Ok(serde_json::from_slice(&data).context("Poškodené údaje o verzii.")?),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(State::default()),
        Err(e) => Err(e.into()),
    }
}

fn lock(dir: &Path) -> Result<File> {
    fs::create_dir_all(dir)?;
    let file = File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(dir.join("install.lock"))?;
    file.try_lock().context("Iná inštalácia ešte prebieha.")?;
    Ok(file)
}

fn executable_hash(exe: &Path) -> Result<String> {
    let mut digest = Sha256::new();
    let mut file = File::open(exe)?;
    let mut buffer = [0u8; 65536];
    loop {
        let n = file.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        digest.update(&buffer[..n]);
    }
    Ok(hex::encode(digest.finalize()))
}

impl Build {
    fn executable(&self, dir: &Path, package: &Package) -> Result<PathBuf> {
        ensure!(
            self.folder.starts_with("build-")
                && safe_relative(&self.folder)
                && !self.folder.contains('/'),
            "Neplatný priečinok inštalácie."
        );
        Ok(dir.join(&self.folder).join(&package.bin))
    }
}

impl Store {
    pub fn new() -> Result<Self> {
        let root = std::env::var_os("COLLECTOR_HOME")
            .map(PathBuf::from)
            .or_else(|| dirs::data_local_dir().map(|p| p.join("sk.ggxc3.collector")))
            .context("Chýba priečinok používateľa.")?;
        let exe = std::env::current_exe()?;
        let parent = exe.parent().context("Chýba cesta k aplikácii.")?;
        let tools = std::env::var_os("COLLECTOR_TOOLS")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                if cfg!(target_os = "macos") && parent.ends_with("Contents/MacOS") {
                    parent.parent().unwrap().join("Resources/Tools")
                } else {
                    parent.join("Tools")
                }
            });
        Ok(Self { root, tools })
    }

    fn dir(&self, spec: &AppSpec) -> PathBuf {
        self.root.join("installed").join(&spec.id)
    }

    pub fn specs(&self) -> Result<Vec<AppSpec>> {
        let mut specs = catalog::parse(catalog::BUILTINS)?;
        let mut append = |path: &Path| -> Result<()> {
            let input = fs::read_to_string(path)?;
            for spec in catalog::parse(&input)? {
                if !specs.iter().any(|a| a.id == spec.id) {
                    ensure!(specs.len() < 64, "Priveľa aplikácií.");
                    specs.push(spec);
                }
            }
            Ok(())
        };
        let local = self.root.join("apps.toml");
        if local.is_file() {
            append(&local)?;
        }
        let cached = self.root.join("catalog-cache.toml");
        if cached.is_file() {
            append(&cached)?;
        }
        Ok(specs)
    }

    pub fn cache(&self, text: &str) -> Result<()> {
        catalog::parse(text)?;
        atomic_write(&self.root.join("catalog-cache.toml"), text.as_bytes())
    }

    pub fn import(&self, text: &str) -> Result<Vec<AppSpec>> {
        let _lock = lock(&self.root)?;
        let added = catalog::parse(text)?;
        let current = self.specs()?;
        ensure!(current.len() + added.len() <= 64, "Priveľa aplikácií.");
        for spec in &added {
            ensure!(
                !current.iter().any(|other| other.id == spec.id),
                "Aplikácia {} je už na ploche.",
                spec.name
            );
        }
        let path = self.root.join("apps.toml");
        let mut merged = if path.exists() {
            fs::read_to_string(&path)?
        } else {
            String::new()
        };
        merged.push('\n');
        merged.push_str(text);
        catalog::parse(&merged)?;
        atomic_write(&path, merged.as_bytes())?;
        Ok(added)
    }

    fn bundled(&self, spec: &AppSpec) -> Option<Installed> {
        if spec.id == SELF_ID {
            return Some(Installed {
                version: std::env::var("COLLECTOR_BASE_VERSION")
                    .ok()
                    .and_then(|v| Version::parse(&v).ok())
                    .unwrap_or_else(current_version),
                exe: std::env::current_exe().ok()?,
                previous: None,
            });
        }
        let dir = self.tools.join(&spec.id);
        let version =
            Version::parse(fs::read_to_string(dir.join("version.txt")).ok()?.trim()).ok()?;
        let exe = dir.join(spec.package().ok()?.bin);
        exe.is_file().then_some(Installed {
            version,
            exe,
            previous: None,
        })
    }

    pub fn installed(&self, spec: &AppSpec) -> Result<Option<Installed>> {
        let dir = self.dir(spec);
        let state = read_state(&dir)?;
        let Some(build) = state.current else {
            return Ok(self.bundled(spec));
        };
        let exe = build.executable(&dir, &spec.package()?)?;
        if !exe.is_file() {
            if let Some(bundled) = self.bundled(spec) {
                return Ok(Some(bundled));
            }
            return Ok(None);
        }
        let previous = state.previous.map(|b| b.version).or_else(|| {
            self.bundled(spec)
                .map(|a| a.version)
                .filter(|v| v < &build.version)
        });
        Ok(Some(Installed {
            version: build.version,
            exe,
            previous,
        }))
    }

    pub fn install(&self, spec: &AppSpec, offer: &Offer) -> Result<Installed> {
        let bytes = Github::new()?.download(spec, offer)?;
        self.activate(spec, &offer.version, &bytes)
    }

    /// The pointer changes last. A running application keeps its own files.
    fn activate(&self, spec: &AppSpec, version: &Version, bytes: &[u8]) -> Result<Installed> {
        let dir = self.dir(spec);
        let _lock = lock(&dir)?;
        let state = read_state(&dir)?;
        let previous = self.installed(spec)?;
        ensure!(
            previous.as_ref().is_none_or(|i| i.version < *version),
            "Táto alebo novšia verzia je už nainštalovaná."
        );
        let package = spec.package()?;
        let stage = tempfile::Builder::new().prefix("build-").tempdir_in(&dir)?;
        unpack(bytes, &stage, &package)?;
        let exe = stage.path().join(&package.bin);
        let hash = executable_hash(&exe)?;
        let build = Build {
            version: version.clone(),
            folder: stage
                .path()
                .file_name()
                .unwrap()
                .to_string_lossy()
                .into_owned(),
            hash,
        };
        let updated = State {
            current: Some(build),
            previous: state.current,
        };
        atomic_write(&dir.join("active.json"), &serde_json::to_vec(&updated)?)?;
        let _ = stage.keep();
        Ok(Installed {
            version: version.clone(),
            exe,
            previous: previous.map(|p| p.version),
        })
    }

    pub fn rollback(&self, spec: &AppSpec) -> Result<Option<Installed>> {
        let dir = self.dir(spec);
        let _lock = lock(&dir)?;
        let state = read_state(&dir)?;
        if let Some(old) = &state.previous {
            let exe = old.executable(&dir, &spec.package()?)?;
            ensure!(
                executable_hash(&exe)? == old.hash,
                "Predchádzajúca verzia je poškodená."
            );
        } else {
            ensure!(self.bundled(spec).is_some(), "Chýba predchádzajúca verzia.");
        }
        let updated = State {
            current: state.previous,
            previous: None,
        };
        atomic_write(&dir.join("active.json"), &serde_json::to_vec(&updated)?)?;
        self.installed(spec)
    }

    /// The original portable program doubles as a launcher on Windows and macOS.
    pub fn start_update(&self) -> Result<bool> {
        let spec = AppSpec::collector();
        let dir = self.dir(&spec);
        let Some(build) = read_state(&dir)?.current else {
            return Ok(false);
        };
        if build.version <= current_version() {
            return Ok(false);
        }
        let exe = build.executable(&dir, &spec.package()?)?;
        ensure!(
            executable_hash(&exe)? == build.hash,
            "Aktualizácia Collectora je poškodená."
        );
        let mut cmd = Command::new(&exe);
        cmd.env("COLLECTOR_TOOLS", &self.tools)
            .env("COLLECTOR_BASE_VERSION", current_version().to_string());
        cmd.spawn().context("Nová verzia sa nedá spustiť.")?;
        Ok(true)
    }
}

pub fn launch(exe: &Path) -> Result<Child> {
    ensure!(
        exe.is_absolute() && exe.is_file(),
        "Aplikáciu sa nepodarilo nájsť."
    );
    let mut cmd = Command::new(exe);
    cmd.current_dir(exe.parent().unwrap())
        .env_remove("COLLECTOR_GITHUB_TOKEN")
        .env_remove("GH_TOKEN")
        .env_remove("GITHUB_TOKEN")
        .env_remove("COLLECTOR_SIGNING_KEY");
    cmd.spawn().context("Aplikáciu sa nepodarilo spustiť.")
}

fn unpack(bytes: &[u8], stage: &TempDir, package: &Package) -> Result<()> {
    let exe = stage.path().join(&package.bin);
    if package.asset.ends_with(".zip") {
        extract_zip(bytes, stage.path())?;
    } else {
        ensure!(bytes.starts_with(b"MZ"), "Neplatný balík pre Windows.");
        fs::create_dir_all(exe.parent().unwrap())?;
        fs::write(&exe, bytes)?;
    }
    ensure!(
        exe.is_file() && exe.metadata()?.len() > 0,
        "V balíku chýba spustiteľný súbor."
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&exe, fs::Permissions::from_mode(0o755))?;
    }
    Ok(())
}

fn extract_zip(bytes: &[u8], root: &Path) -> Result<()> {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).context("Neplatný ZIP.")?;
    ensure!(archive.len() <= 4096, "Priveľa súborov v archíve.");
    let mut remaining = 512 * 1024 * 1024u64;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        let raw = entry.name()?;
        let name = raw.strip_suffix('/').unwrap_or(&raw);
        if !safe_relative(name) || entry.is_symlink() || entry.enclosed_name().is_none() {
            bail!("Nebezpečná cesta alebo odkaz v archíve.");
        }
        let out = root.join(name);
        if entry.is_dir() {
            fs::create_dir_all(out)?;
            continue;
        }
        let length = entry.size();
        remaining = remaining
            .checked_sub(length)
            .context("Rozbalený balík je príliš veľký.")?;
        fs::create_dir_all(out.parent().unwrap())?;
        let mut file = File::create_new(out)?;
        let written = io::copy(&mut entry.by_ref().take(length + 1), &mut file)?;
        ensure!(written == length, "Neúplný súbor v archíve.");
        #[cfg(unix)]
        if entry.unix_mode().is_some_and(|mode| mode & 0o111 != 0) {
            use std::os::unix::fs::PermissionsExt;
            file.set_permissions(fs::Permissions::from_mode(0o755))?;
        }
    }
    Ok(())
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Shortcut {
    pub name: String,
    pub exe: PathBuf,
}

impl Store {
    pub fn shortcuts(&self) -> Result<Vec<Shortcut>> {
        let path = self.root.join("shortcuts.json");
        if !path.exists() {
            return Ok(Vec::new());
        }
        Ok(serde_json::from_slice(&fs::read(path)?)?)
    }

    pub fn add_shortcut(&self, path: &Path) -> Result<Shortcut> {
        let _lock = lock(&self.root)?;
        let mut list = self.shortcuts()?;
        let name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .context("Neplatný názov.")?
            .to_owned();
        let exe = resolve_exe(path)?;
        ensure!(
            exe != std::env::current_exe()?,
            "Collector je už na ploche."
        );
        ensure!(
            !list.iter().any(|a| a.exe == exe),
            "Aplikácia je už na ploche."
        );
        let app = Shortcut { name, exe };
        list.push(app.clone());
        atomic_write(
            &self.root.join("shortcuts.json"),
            &serde_json::to_vec(&list)?,
        )?;
        Ok(app)
    }

    pub fn remove_shortcut(&self, exe: &Path) -> Result<()> {
        let _lock = lock(&self.root)?;
        let mut list = self.shortcuts()?;
        list.retain(|a| a.exe != exe);
        atomic_write(
            &self.root.join("shortcuts.json"),
            &serde_json::to_vec(&list)?,
        )
    }
}

fn resolve_exe(path: &Path) -> Result<PathBuf> {
    #[cfg(not(target_os = "macos"))]
    let exe = path.to_owned();
    #[cfg(target_os = "macos")]
    let exe = if path.is_dir() && path.extension().is_some_and(|ext| ext == "app") {
        let result = Command::new("/usr/bin/plutil")
            .args(["-extract", "CFBundleExecutable", "raw", "-o", "-"])
            .arg(path.join("Contents/Info.plist"))
            .output()?;
        let raw = String::from_utf8(result.stdout)?;
        let name = raw.trim();
        ensure!(
            result.status.success() && safe_relative(name) && !name.contains('/'),
            "Neplatná aplikácia pre macOS."
        );
        path.join("Contents/MacOS").join(name)
    } else {
        path.to_owned()
    };
    ensure!(
        exe.is_absolute() && exe.is_file(),
        "Vyber spustiteľnú aplikáciu."
    );
    #[cfg(windows)]
    ensure!(
        exe.extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("exe")),
        "Vyber súbor EXE."
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        ensure!(
            exe.metadata()?.permissions().mode() & 0o111 != 0,
            "Súbor nie je spustiteľný."
        );
    }
    Ok(exe)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::BUILTINS;
    use zip::write::SimpleFileOptions;

    pub fn store(tmp: &TempDir) -> Store {
        Store {
            root: tmp.path().join("data"),
            tools: tmp.path().join("Tools"),
        }
    }

    fn zip(name: &str, data: &[u8]) -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        zip.start_file(name, SimpleFileOptions::default()).unwrap();
        zip.write_all(data).unwrap();
        zip.finish().unwrap().into_inner()
    }

    #[test]
    fn rejected_archive_does_not_write_outside_staging() {
        let dir = TempDir::new().unwrap();
        let stage = dir.path().join("staging");
        fs::create_dir(&stage).unwrap();
        for path in ["../bad", "sub/../../bad", "/bad", "a\\bad", "bad:secret"] {
            assert!(extract_zip(&zip(path, b"x"), &stage).is_err(), "{path}");
        }
        let mut symlink = zip::ZipWriter::new(Cursor::new(Vec::new()));
        symlink
            .add_symlink("link", "../bad", SimpleFileOptions::default())
            .unwrap();
        assert!(extract_zip(&symlink.finish().unwrap().into_inner(), &stage).is_err());
        assert!(!dir.path().join("bad").exists());
    }

    #[test]
    fn update_is_isolated_and_reversible() {
        let temp = TempDir::new().unwrap();
        let store = store(&temp);
        let mut specs = store.specs().unwrap();
        let app = specs.remove(0);
        let Ok(package) = app.package() else { return };
        let data = zip(&package.bin, b"first");
        let a = Version::new(0, 9, 0);
        let b = Version::new(0, 10, 0);
        let first = store.activate(&app, &a, &data).unwrap();
        assert!(store.activate(&app, &b, b"incomplete").is_err());
        assert!(store.activate(&app, &b, &zip("other", b"bad")).is_err());
        assert_eq!(store.installed(&app).unwrap().unwrap().exe, first.exe);
        assert!(store.installed(&specs[0]).unwrap().is_none());
        let second = store
            .activate(&app, &b, &zip(&package.bin, b"second"))
            .unwrap();
        assert_eq!(second.previous, Some(a.clone()));
        assert!(store.activate(&app, &a, &data).is_err());
        assert_eq!(fs::read(first.exe).unwrap(), b"first");
        assert_eq!(store.rollback(&app).unwrap().unwrap().version, a);
        assert_eq!(fs::read(second.exe).unwrap(), b"second");
    }

    #[test]
    fn import_is_persistent_and_cannot_replace_builtins() {
        let temp = TempDir::new().unwrap();
        let store = store(&temp);
        let text = "[[app]]\nid='extra'\nname='Extra'\nrepo='org/extra'";
        store.import(text).unwrap();
        assert!(store.import(text).is_err());
        assert!(store.import(BUILTINS).is_err());
        assert_eq!(store.specs().unwrap().last().unwrap().id, "extra");
        assert!(store.cache("abc").is_err());
        store.cache(&text.replace("extra", "remote")).unwrap();
        assert_eq!(store.specs().unwrap().last().unwrap().id, "remote");
    }

    #[test]
    #[ignore = "Network smoke test for GitHub metadata, package verification and isolated installation"]
    fn github_download() {
        let temp = TempDir::new().unwrap();
        let store = store(&temp);
        let github = Github::new().unwrap();
        for spec in store.specs().unwrap() {
            if let Some(offer) = github.check(&spec).unwrap() {
                let installed = store.install(&spec, &offer).unwrap();
                assert!(installed.exe.is_file());
                if spec.id == "100mscript" {
                    let dir = installed.exe.parent().unwrap();
                    let resources = if cfg!(target_os = "macos") {
                        dir.parent().unwrap().join("Resources")
                    } else {
                        dir.to_owned()
                    };
                    assert!(resources.join("filters").is_dir());
                    assert!(resources.join("filtre_5G").is_dir());
                }
                println!("{} {}", spec.name, installed.version);
            } else {
                assert!(spec.id == "xmltocsv" && cfg!(target_os = "macos"));
            }
        }
    }
}
