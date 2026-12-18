use crate::catalog::{AppSpec, Package, SELF_ID, safe_relative};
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
    pub updated_at: Option<i64>,
    pub bundled: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Build {
    version: Version,
    folder: String,
    hash: String,
    #[serde(default)]
    updated_at: Option<i64>,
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

    fn bundled(&self, spec: &AppSpec) -> Option<Installed> {
        if spec.id == SELF_ID {
            return Some(Installed {
                bundled: true,
                version: std::env::var("COLLECTOR_BASE_VERSION")
                    .ok()
                    .and_then(|v| Version::parse(&v).ok())
                    .unwrap_or_else(current_version),
                exe: std::env::current_exe().ok()?,
                previous: None,
                updated_at: None,
            });
        }
        let dir = self.tools.join(&spec.id);
        let version =
            Version::parse(fs::read_to_string(dir.join("version.txt")).ok()?.trim()).ok()?;
        let exe = dir.join(spec.package().ok()?.bin);
        let updated_at = fs::metadata(dir.join("version.txt"))
            .ok()?
            .modified()
            .ok()
            .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs() as i64);
        exe.is_file().then_some(Installed {
            bundled: true,
            updated_at,
            version,
            exe,
            previous: None,
        })
    }

    // A newer portable bundle may be opened with an existing user profile.
    // Never let an older pointer shadow that bundle or advertise a bogus restart.
    fn versions(&self, spec: &AppSpec) -> Result<(State, Option<Installed>)> {
        let bundled = self.bundled(spec);
        let mut state = read_state(&self.dir(spec))?;
        if let Some(base) = &bundled {
            state.current = state.current.filter(|v| v.version > base.version);
            state.previous = state.previous.filter(|v| v.version > base.version);
        }
        Ok((state, bundled))
    }

    pub fn installed(&self, spec: &AppSpec) -> Result<Option<Installed>> {
        let (state, bundled) = self.versions(spec)?;
        let Some(build) = state.current else {
            return Ok(bundled);
        };
        let exe = build.executable(&self.dir(spec), &spec.package()?)?;
        if !exe.is_file() {
            return Ok(bundled);
        }
        let previous = state
            .previous
            .map(|b| b.version)
            .or_else(|| bundled.map(|a| a.version));
        Ok(Some(Installed {
            bundled: false,
            version: build.version,
            updated_at: build.updated_at,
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
        let updated_at = Some(jiff::Timestamp::now().as_second());
        let build = Build {
            updated_at,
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
            previous: state
                .current
                .filter(|_| previous.as_ref().is_some_and(|p| !p.bundled)),
        };
        atomic_write(&dir.join("active.json"), &serde_json::to_vec(&updated)?)?;
        let _ = stage.keep();
        Ok(Installed {
            bundled: false,
            version: version.clone(),
            exe,
            previous: previous.map(|p| p.version),
            updated_at,
        })
    }

    pub fn rollback(&self, spec: &AppSpec) -> Result<Option<Installed>> {
        let dir = self.dir(spec);
        let _lock = lock(&dir)?;
        let (state, bundled) = self.versions(spec)?;
        if let Some(old) = &state.previous {
            let exe = old.executable(&dir, &spec.package()?)?;
            ensure!(
                executable_hash(&exe)? == old.hash,
                "Predchádzajúca verzia je poškodená."
            );
        } else {
            ensure!(bundled.is_some(), "Chýba predchádzajúca verzia.");
        }
        let updated = State {
            current: state.previous,
            previous: None,
        };
        atomic_write(&dir.join("active.json"), &serde_json::to_vec(&updated)?)?;
        self.installed(spec)
    }

    /// Keep the portable launcher usable even if an updated executable fails at startup.
    pub fn start_update(&self) -> Result<bool> {
        if std::env::var_os("COLLECTOR_LAUNCH").is_some() {
            return Ok(false);
        }
        let spec = AppSpec::collector();
        let dir = self.dir(&spec);
        if !dir.is_dir() {
            return Ok(false);
        }
        let _lock = lock(&dir)?;
        let state = read_state(&dir)?;
        let Some(build) = state.current else {
            return Ok(false);
        };
        if build.version <= current_version() {
            return Ok(false);
        }
        if let Err(e) = self.start_build(&dir, &spec, &build) {
            let fallback = State {
                current: state.previous,
                previous: None,
            };
            atomic_write(&dir.join("active.json"), &serde_json::to_vec(&fallback)?)?;
            return Err(e);
        }
        Ok(true)
    }

    fn start_build(&self, dir: &Path, spec: &AppSpec, build: &Build) -> Result<()> {
        let exe = build.executable(dir, &spec.package()?)?;
        ensure!(
            executable_hash(&exe)? == build.hash,
            "Aktualizácia Collectora je poškodená."
        );
        let launch = tempfile::Builder::new().prefix("launch-").tempdir_in(dir)?;
        let ready = launch.path().join("ready");
        let mut child = Command::new(&exe)
            .env("COLLECTOR_HOME", &self.root)
            .env("COLLECTOR_TOOLS", &self.tools)
            .env("COLLECTOR_BASE_EXE", std::env::current_exe()?)
            .env("COLLECTOR_BASE_VERSION", current_version().to_string())
            .env("COLLECTOR_LAUNCH", launch.path().file_name().unwrap())
            .env("COLLECTOR_EXPECTED", build.version.to_string())
            .spawn()
            .context("Nová verzia sa nedá spustiť.")?;
        let limit = std::time::Instant::now() + std::time::Duration::from_secs(30);
        loop {
            if ready.is_file() {
                return Ok(());
            }
            if child.try_wait()?.is_some() {
                bail!("Nová verzia sa zatvorila pred otvorením okna.");
            }
            if std::time::Instant::now() >= limit {
                let _ = child.kill();
                let _ = child.wait();
                bail!("Nová verzia neotvorila okno včas.");
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }

    pub fn confirm_window(&self) -> Result<()> {
        if let Ok(launch) = std::env::var("COLLECTOR_LAUNCH") {
            ensure!(
                launch.starts_with("launch-") && safe_relative(&launch) && !launch.contains('/'),
                "Neplatné potvrdenie."
            );
            let dir = self.dir(&AppSpec::collector());
            File::create_new(dir.join(launch).join("ready"))?;
        }
        Ok(())
    }
}

pub fn restart() -> Result<()> {
    let base = std::env::var_os("COLLECTOR_BASE_EXE")
        .map(PathBuf::from)
        .unwrap_or(std::env::current_exe()?);
    Command::new(base)
        .env_remove("COLLECTOR_BASE_EXE")
        .env_remove("COLLECTOR_BASE_VERSION")
        .env_remove("COLLECTOR_LAUNCH")
        .env_remove("COLLECTOR_EXPECTED")
        .spawn()
        .context("Collector sa nepodarilo reštartovať.")?;
    Ok(())
}

pub fn launch(exe: &Path) -> Result<Child> {
    ensure!(
        exe.is_absolute() && exe.is_file(),
        "Aplikáciu sa nepodarilo nájsť."
    );
    let mut cmd = Command::new(exe);
    cmd.current_dir(exe.parent().unwrap())
        .env_remove("COLLECTOR_LAUNCH")
        .env_remove("COLLECTOR_EXPECTED")
        .env_remove("COLLECTOR_BASE_EXE")
        .env_remove("COLLECTOR_BASE_VERSION")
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::{self, BUILTINS};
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
    fn bundled_timestamp_matches_packaged_version_file() {
        let temp = TempDir::new().unwrap();
        let store = store(&temp);
        let spec = catalog::parse(BUILTINS).unwrap().remove(0);
        let Ok(package) = spec.package() else { return };
        let dir = store.tools.join(&spec.id);
        let path = dir.join(package.bin);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, b"tool").unwrap();
        let stamp = File::create(dir.join("version.txt")).unwrap();
        (&stamp).write_all(b"1.0.0").unwrap();
        stamp
            .set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(1700000000))
            .unwrap();
        drop(stamp);
        let app = store.installed(&spec).unwrap().unwrap();
        assert_eq!(app.updated_at, Some(1700000000));
    }

    #[test]
    fn newer_bundle_supersedes_download_and_becomes_rollback_target() {
        let temp = TempDir::new().unwrap();
        let store = store(&temp);
        let spec = catalog::parse(BUILTINS).unwrap().remove(0);
        let Ok(package) = spec.package() else { return };
        let file = |n| zip(&package.bin, &[n]);
        let first = store
            .activate(&spec, &Version::new(1, 0, 0), &file(1))
            .unwrap();
        let dir = store.tools.join(&spec.id);
        let path = dir.join(package.bin.clone());
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, b"bundled").unwrap();
        fs::write(dir.join("version.txt"), "2.0.0").unwrap();
        assert_eq!(store.installed(&spec).unwrap().unwrap().exe, path);
        let latest = store
            .activate(&spec, &Version::new(3, 0, 0), &file(3))
            .unwrap();
        assert_eq!(latest.previous, Some(Version::new(2, 0, 0)));
        assert_eq!(store.rollback(&spec).unwrap().unwrap().exe, path);
        assert!(first.exe.exists());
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
    fn corrupted_self_update_restores_the_original() {
        let tmp = TempDir::new().unwrap();
        let store = store(&tmp);
        let spec = AppSpec::collector();
        let Ok(package) = spec.package() else { return };
        let version = Version::new(current_version().major + 1, 0, 0);
        let data = if package.asset.ends_with(".zip") {
            zip(&package.bin, b"original")
        } else {
            b"MZoriginal".to_vec()
        };
        let app = store.activate(&spec, &version, &data).unwrap();
        fs::write(&app.exe, b"corrupt").unwrap();
        assert!(store.start_update().is_err());
        assert_eq!(
            store.installed(&spec).unwrap().unwrap().version,
            current_version()
        );
        assert!(!store.start_update().unwrap());
    }

    #[test]
    fn update_is_isolated_and_reversible() {
        let temp = TempDir::new().unwrap();
        let store = store(&temp);
        let mut specs = catalog::parse(BUILTINS).unwrap();
        let app = specs.remove(0);
        let Ok(package) = app.package() else { return };
        let data = zip(&package.bin, b"first");
        let a = Version::new(0, 9, 0);
        let b = Version::new(0, 10, 0);
        let first = store.activate(&app, &a, &data).unwrap();
        assert!(first.updated_at.is_some());
        assert_eq!(
            store.installed(&app).unwrap().unwrap().updated_at,
            first.updated_at
        );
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
    #[ignore = "Network smoke test for GitHub metadata, package verification and isolated installation"]
    fn github_download() {
        let temp = TempDir::new().unwrap();
        let store = store(&temp);
        let github = Github::new().unwrap();
        for spec in catalog::parse(BUILTINS).unwrap() {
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
