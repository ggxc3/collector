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
    /// The other local choice can be newer while comparing a previous version.
    pub other: Option<Version>,
    pub updated_at: Option<i64>,
    pub bundled: bool,
}

impl Installed {
    pub fn latest(&self) -> &Version {
        self.other
            .as_ref()
            .map_or(&self.version, |v| v.max(&self.version))
    }

    pub fn using_previous(&self) -> bool {
        self.latest() > &self.version
    }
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
    // Keep current compatible with the original launcher. A missing record
    // denotes the bundled copy, whose absolute path may change between starts.
    current: Option<Build>,
    previous: Option<Build>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    selected_older: Option<Version>,
}

impl State {
    fn save(&self, dir: &Path) -> Result<()> {
        atomic_write(&dir.join("active.json"), &serde_json::to_vec(self)?)
    }

    // Collector 0.1.3 could store the newer download on the other side of a
    // manual selection, even with current == None for the bundled launcher.
    fn for_collector(mut self) -> Self {
        if self.selected_older.take().is_some()
            && self.previous.as_ref().is_some_and(|other| {
                self.current
                    .as_ref()
                    .is_none_or(|current| other.version > current.version)
            })
        {
            std::mem::swap(&mut self.current, &mut self.previous);
        }
        self
    }
}

struct Local {
    app: Installed,
    record: Option<Build>,
}

impl Local {
    fn downloaded(build: Build, exe: PathBuf) -> Self {
        Self {
            app: Installed {
                version: build.version.clone(),
                exe,
                other: None,
                updated_at: build.updated_at,
                bundled: false,
            },
            record: Some(build),
        }
    }

    fn verify(&self) -> Result<()> {
        ensure!(self.app.exe.is_file(), "Súbor vybranej verzie chýba.");
        if let Some(record) = &self.record {
            ensure!(
                executable_hash(&self.app.exe)? == record.hash,
                "Verzia {} je poškodená. Výber zostal nezmenený.",
                self.app.version
            );
        }
        Ok(())
    }
}

struct Versions {
    active: Local,
    other: Option<Local>,
}

impl Versions {
    fn installed(&self) -> Installed {
        let mut app = self.active.app.clone();
        app.other = self.other.as_ref().map(|o| o.app.version.clone());
        app
    }

    fn into_latest(self) -> Local {
        self.other
            .filter(|o| o.app.version > self.active.app.version)
            .unwrap_or(self.active)
    }

    fn save(self, dir: &Path) -> Result<Installed> {
        let app = self.installed();
        let state = State {
            current: self.active.record,
            previous: self.other.and_then(|o| o.record),
            selected_older: app.using_previous().then(|| app.version.clone()),
        };
        state.save(dir)?;
        Ok(app)
    }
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

struct InstallLock(File);

impl Drop for InstallLock {
    fn drop(&mut self) {
        // Another thread may be spawning a process. Do not rely on the last
        // inherited file descriptor closing before our next version switch.
        let _ = self.0.unlock();
    }
}

fn lock(dir: &Path) -> Result<InstallLock> {
    fs::create_dir_all(dir)?;
    let file = File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(dir.join("install.lock"))?;
    file.try_lock().context("Iná inštalácia ešte prebieha.")?;
    Ok(InstallLock(file))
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
            other: None,
        })
    }

    // The running Collector sets the minimum, even with an older launcher on disk.
    // A staged download is never exposed as a second user choice.
    fn collector(&self, spec: &AppSpec, state: State) -> Result<Local> {
        let version = current_version();
        let exe = std::env::current_exe()?;
        if let Some(build) = state.for_collector().current
            && build.version >= version
        {
            let path = build.executable(&self.dir(spec), &spec.package()?)?;
            if path == exe || (build.version > version && path.is_file()) {
                return Ok(Local::downloaded(build, path));
            }
        }
        Ok(Local {
            app: Installed {
                version,
                exe,
                other: None,
                updated_at: None,
                bundled: true,
            },
            record: None,
        })
    }

    fn versions(&self, spec: &AppSpec) -> Result<Option<Versions>> {
        let dir = self.dir(spec);
        let state = read_state(&dir)?;
        if spec.id == SELF_ID {
            return Ok(Some(Versions {
                active: self.collector(spec, state)?,
                other: None,
            }));
        }
        // Tools keep their two highest distinct versions, with the bundled
        // copy winning a tie and older selections retained across restarts.
        let mut choices = Vec::with_capacity(3);
        if let Some(app) = self.bundled(spec) {
            choices.push(Local { app, record: None });
        }
        for build in [state.current, state.previous].into_iter().flatten() {
            let exe = build.executable(&dir, &spec.package()?)?;
            if exe.is_file() {
                choices.push(Local::downloaded(build, exe));
            }
        }
        choices.sort_by(|a, b| b.app.version.cmp(&a.app.version));
        choices.dedup_by(|a, b| a.app.version == b.app.version);
        let mut choices = choices.into_iter();
        let Some(mut active) = choices.next() else {
            return Ok(None);
        };
        let mut other = choices.next();
        if let Some(older) = &mut other
            && state.selected_older.as_ref() == Some(&older.app.version)
        {
            std::mem::swap(&mut active, older);
        }
        Ok(Some(Versions { active, other }))
    }

    pub fn installed(&self, spec: &AppSpec) -> Result<Option<Installed>> {
        Ok(self.versions(spec)?.map(|v| v.installed()))
    }

    pub fn install(&self, spec: &AppSpec, offer: &Offer) -> Result<Installed> {
        if spec.id == SELF_ID {
            // Avoid a redundant download. activate() rechecks under the install lock.
            let installed = self.collector(spec, read_state(&self.dir(spec))?)?;
            ensure!(
                offer.version > installed.app.version,
                "Collector sa dá aktualizovať iba na novšiu verziu."
            );
        }
        let bytes = Github::new()?.download(spec, offer)?;
        self.activate(spec, &offer.version, &bytes)
    }

    pub fn fetch_previous(
        &self,
        spec: &AppSpec,
        offer: &Offer,
        expected: &Version,
    ) -> Result<Installed> {
        ensure!(
            spec.id != SELF_ID && offer.version < *expected,
            "Neplatná staršia verzia."
        );
        let bytes = Github::new()?.download(spec, offer)?;
        self.cache_previous(spec, &offer.version, &bytes, expected)
    }

    /// The pointer changes last. A running application keeps its own files.
    fn activate(&self, spec: &AppSpec, version: &Version, bytes: &[u8]) -> Result<Installed> {
        let dir = self.dir(spec);
        let _lock = lock(&dir)?;
        let previous = self.versions(spec)?.map(Versions::into_latest);
        ensure!(
            previous.as_ref().is_none_or(|i| i.app.version < *version),
            "Táto alebo novšia verzia je už nainštalovaná."
        );
        let (active, stage) = self.stage(spec, version, bytes)?;
        let app = if spec.id == SELF_ID {
            // Older launchers expect current to name the update. Keep a
            // recovery record only until the new window first opens.
            State {
                current: active.record,
                previous: previous
                    .and_then(|app| app.record)
                    .filter(|build| build.version == current_version()),
                ..State::default()
            }
            .save(&dir)?;
            active.app
        } else {
            Versions {
                active,
                other: previous,
            }
            .save(&dir)?
        };
        let _ = stage.keep();
        Ok(app)
    }

    /// Fetching a historical release must never change the normal launch target.
    fn cache_previous(
        &self,
        spec: &AppSpec,
        version: &Version,
        bytes: &[u8],
        expected: &Version,
    ) -> Result<Installed> {
        let dir = self.dir(spec);
        let _lock = lock(&dir)?;
        let mut pair = self
            .versions(spec)?
            .context("Chýba nainštalovaná aplikácia.")?;
        ensure!(
            spec.id != SELF_ID
                && version < expected
                && pair.active.app.version == *expected
                && pair.other.is_none(),
            "Verzie sa medzitým zmenili. Otvor ich znova."
        );
        let (older, stage) = self.stage(spec, version, bytes)?;
        pair.other = Some(older);
        let app = pair.save(&dir)?;
        let _ = stage.keep();
        Ok(app)
    }

    fn stage(&self, spec: &AppSpec, version: &Version, bytes: &[u8]) -> Result<(Local, TempDir)> {
        let package = spec.package()?;
        let stage = tempfile::Builder::new()
            .prefix("build-")
            .tempdir_in(self.dir(spec))?;
        unpack(bytes, &stage, &package)?;
        let exe = stage.path().join(&package.bin);
        let build = Build {
            updated_at: Some(jiff::Timestamp::now().as_second()),
            version: version.clone(),
            folder: stage
                .path()
                .file_name()
                .unwrap()
                .to_string_lossy()
                .into_owned(),
            hash: executable_hash(&exe)?,
        };
        Ok((Local::downloaded(build, exe), stage))
    }

    fn checked_pair(&self, spec: &AppSpec, expected: &Installed) -> Result<(Local, Local)> {
        let pair = self
            .versions(spec)?
            .context("Aplikácia už nie je nainštalovaná.")?;
        let other = pair.other.context("Druhá verzia už nie je v počítači.")?;
        ensure!(
            pair.active.app.version == expected.version
                && expected.other.as_ref() == Some(&other.app.version),
            "Verzie sa medzitým zmenili. Otvor ich znova."
        );
        other.verify()?;
        Ok((pair.active, other))
    }

    pub fn switch(&self, spec: &AppSpec, expected: &Installed) -> Result<Installed> {
        ensure!(
            spec.id != SELF_ID,
            "Collector sa dá aktualizovať iba na novšiu verziu."
        );
        let dir = self.dir(spec);
        let _lock = lock(&dir)?;
        let (old, active) = self.checked_pair(spec, expected)?;
        Versions {
            active,
            other: Some(old),
        }
        .save(&dir)
    }

    pub fn open_once(&self, spec: &AppSpec, expected: &Installed) -> Result<Child> {
        ensure!(
            spec.id != SELF_ID,
            "Collector sa dá aktualizovať iba na novšiu verziu."
        );
        let _lock = lock(&self.dir(spec))?;
        let (_, other) = self.checked_pair(spec, expected)?;
        launch(&other.app.exe)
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
        let state = read_state(&dir)?.for_collector();
        let Some(build) = state.current else {
            return Ok(false);
        };
        if build.version <= current_version() {
            return Ok(false);
        }
        if let Err(e) = self.start_build(&dir, &spec, &build) {
            let working = State {
                current: state
                    .previous
                    .filter(|old| old.version > current_version() && old.version < build.version),
                ..State::default()
            };
            working.save(&dir)?;
            if let Some(confirmed) = working.current {
                self.start_build(&dir, &spec, &confirmed)?;
                return Ok(true);
            }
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

    fn confirm_collector(dir: &Path) -> Result<()> {
        let state = read_state(dir)?;
        if state.previous.is_none() && state.selected_older.is_none() {
            return Ok(());
        }
        let state = state.for_collector();
        if state
            .current
            .as_ref()
            .is_some_and(|build| build.version == current_version())
        {
            State {
                current: state.current,
                ..State::default()
            }
            .save(dir)?;
        }
        Ok(())
    }

    pub fn confirm_window(&self) -> Result<()> {
        if let Ok(launch) = std::env::var("COLLECTOR_LAUNCH") {
            ensure!(
                launch.starts_with("launch-") && safe_relative(&launch) && !launch.contains('/'),
                "Neplatné potvrdenie."
            );
            let dir = self.dir(&AppSpec::collector());
            // The parent holds install.lock until the ready file is present.
            Self::confirm_collector(&dir)?;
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
        assert_eq!(latest.other, Some(Version::new(2, 0, 0)));
        assert_eq!(store.switch(&spec, &latest).unwrap().exe, path);
        assert!(first.exe.exists());
    }

    fn example() -> AppSpec {
        catalog::parse(BUILTINS).unwrap().remove(0)
    }

    fn bundle(store: &Store, spec: &AppSpec, version: &Version) -> PathBuf {
        let dir = store.tools.join(&spec.id);
        let path = dir.join(spec.package().unwrap().bin);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, b"bundled").unwrap();
        fs::write(dir.join("version.txt"), version.to_string()).unwrap();
        path
    }

    #[test]
    fn old_profiles_support_repeated_switches_and_upgrading_while_rolled_back() {
        let tmp = TempDir::new().unwrap();
        let db = store(&tmp);
        let app = example();
        let Ok(package) = app.package() else { return };
        let v4 = Version::new(0, 4, 0);
        let v5 = Version::new(0, 5, 0);
        let v6 = Version::new(0, 6, 0);
        let zip_for = |n| zip(&package.bin, &[n]);
        let old = db.activate(&app, &v4, &zip_for(4)).unwrap();
        let new = db.activate(&app, &v5, &zip_for(5)).unwrap();
        let dir = db.dir(&app);
        let path = dir.join("active.json");
        // A pre-rollback profile has just current and previous, no selection flag.
        let mut state: serde_json::Value =
            serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(state.as_object().unwrap().len(), 2);
        state["previous"]["updated_at"] = 1_700_000_000.into();
        state["current"]["updated_at"] = 1_710_000_000.into();
        fs::write(&path, serde_json::to_vec(&state).unwrap()).unwrap();
        for _ in 0..3 {
            let selected = store(&tmp).installed(&app).unwrap().unwrap();
            assert_eq!(selected.exe, new.exe);
            assert_eq!(selected.updated_at, Some(1_710_000_000));
            assert!(!selected.using_previous());
            let prior = db.switch(&app, &selected).unwrap();
            assert_eq!(prior.exe, old.exe);
            assert_eq!(prior.updated_at, Some(1_700_000_000));
            assert!(prior.using_previous());
            assert_eq!(prior.latest(), &v5);
            let reloaded = store(&tmp).installed(&app).unwrap().unwrap();
            assert_eq!(reloaded.version, v4);
            assert_eq!(reloaded.other, Some(v5.clone()));
            assert!(db.switch(&app, &selected).is_err(), "stale switch");
            assert!(db.activate(&app, &v5, &zip_for(5)).is_err());
            assert_eq!(db.switch(&app, &reloaded).unwrap().exe, new.exe);
        }
        let folders = fs::read_dir(&dir)
            .unwrap()
            .filter(|e| e.as_ref().unwrap().path().is_dir())
            .count();
        assert_eq!(folders, 2);
        db.switch(&app, &new).unwrap();
        let updated = db.activate(&app, &v6, &zip_for(6)).unwrap();
        assert_eq!(updated.version, v6);
        assert_eq!(updated.other, Some(v5));
        assert_eq!(db.switch(&app, &updated).unwrap().exe, new.exe);
        assert!(old.exe.is_file());
    }

    #[test]
    fn fetching_previous_for_a_fresh_bundle_keeps_the_original_default() {
        let tmp = TempDir::new().unwrap();
        let db = store(&tmp);
        let app = example();
        let Ok(package) = app.package() else { return };
        let v4 = Version::new(0, 4, 0);
        let v5 = Version::new(0, 5, 0);
        let bundled = bundle(&db, &app, &v5);
        let older = zip(&package.bin, b"older");
        assert!(db.installed(&app).unwrap().unwrap().other.is_none());
        assert!(db.cache_previous(&app, &v5, &older, &v5).is_err());
        assert!(db.cache_previous(&app, &v4, b"invalid", &v5).is_err());
        assert!(
            db.cache_previous(&app, &v4, &older, &Version::new(0, 6, 0))
                .is_err()
        );
        assert!(!db.dir(&app).join("active.json").exists());
        let installed = db.cache_previous(&app, &v4, &older, &v5).unwrap();
        assert_eq!(installed.exe, bundled);
        assert_eq!(installed.other, Some(v4.clone()));
        assert!(db.cache_previous(&app, &v4, &older, &v5).is_err());
        assert_eq!(store(&tmp).installed(&app).unwrap().unwrap().exe, bundled);
        let prior = db.switch(&app, &installed).unwrap();
        assert_eq!(fs::read(&prior.exe).unwrap(), b"older");
        assert_eq!(store(&tmp).installed(&app).unwrap().unwrap().version, v4);
        let restored = db.switch(&app, &prior).unwrap();
        assert_eq!(restored.exe, bundled);
        assert!(restored.bundled);
        assert_eq!(
            store(&tmp).installed(&app).unwrap().unwrap().other,
            Some(v4)
        );
    }

    #[test]
    fn corrupted_missing_and_busy_targets_never_commit_a_switch() {
        let tmp = TempDir::new().unwrap();
        let db = store(&tmp);
        let app = example();
        let Ok(package) = app.package() else { return };
        let old = db
            .activate(&app, &Version::new(1, 0, 0), &zip(&package.bin, b"old"))
            .unwrap();
        let current = db
            .activate(&app, &Version::new(2, 0, 0), &zip(&package.bin, b"new"))
            .unwrap();
        let dir = db.dir(&app);
        let read_selection = || fs::read(dir.join("active.json")).unwrap();
        let before = read_selection();
        let guard = lock(&dir).unwrap();
        assert!(db.switch(&app, &current).is_err());
        drop(guard);
        fs::write(&old.exe, b"corrupted").unwrap();
        assert!(db.switch(&app, &current).is_err());
        assert!(db.open_once(&app, &current).is_err());
        fs::remove_file(&old.exe).unwrap();
        assert!(db.switch(&app, &current).is_err());
        assert_eq!(read_selection(), before);
        assert_eq!(db.installed(&app).unwrap().unwrap().exe, current.exe);
        fs::write(&old.exe, b"old").unwrap();
        let switched = db.switch(&app, &current).unwrap();
        let before = read_selection();
        fs::write(&current.exe, b"corrupted").unwrap();
        assert!(db.switch(&app, &switched).is_err());
        assert_eq!(read_selection(), before);
        assert_eq!(db.installed(&app).unwrap().unwrap().exe, old.exe);
    }

    #[test]
    fn opening_the_other_build_once_runs_it_without_changing_the_selection() {
        let tmp = TempDir::new().unwrap();
        let db = store(&tmp);
        let app = example();
        let Ok(package) = app.package() else { return };
        let helper = tmp.path().join("record.rs");
        let binary = tmp.path().join("record.exe");
        fs::write(
            &helper,
            r#"fn main() { std::fs::write("opened-once", b"ok").unwrap(); }"#,
        )
        .unwrap();
        assert!(
            Command::new("rustc")
                .arg(&helper)
                .arg("-o")
                .arg(&binary)
                .status()
                .unwrap()
                .success()
        );
        let payload = zip(&package.bin, &fs::read(&binary).unwrap());
        let prior = db.activate(&app, &Version::new(1, 0, 0), &payload).unwrap();
        let current = db.activate(&app, &Version::new(2, 0, 0), &payload).unwrap();
        let state = db.dir(&app).join("active.json");
        let before = fs::read(&state).unwrap();
        assert!(
            db.open_once(&app, &current)
                .unwrap()
                .wait()
                .unwrap()
                .success()
        );
        assert!(prior.exe.with_file_name("opened-once").exists());
        assert!(!current.exe.with_file_name("opened-once").exists());
        assert_eq!(fs::read(&state).unwrap(), before);
        let switched = db.switch(&app, &current).unwrap();
        let before = fs::read(&state).unwrap();
        assert!(
            db.open_once(&app, &switched)
                .unwrap()
                .wait()
                .unwrap()
                .success()
        );
        assert!(current.exe.with_file_name("opened-once").exists());
        assert_eq!(fs::read(&state).unwrap(), before);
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

    fn collector_bytes(package: &Package) -> Vec<u8> {
        if package.asset.ends_with(".zip") {
            zip(&package.bin, b"collector")
        } else {
            b"MZcollector".to_vec()
        }
    }

    #[test]
    fn collector_only_updates_above_both_running_and_staged_versions() {
        let tmp = TempDir::new().unwrap();
        let db = store(&tmp);
        let spec = AppSpec::collector();
        let Ok(package) = spec.package() else { return };
        let data = collector_bytes(&package);
        let running = current_version();
        let next = Version::new(running.major + 1, 0, 0);
        let later = Version::new(running.major + 2, 0, 0);
        let older = Version::new(0, 0, 1);
        for rejected in [&older, &running] {
            assert!(
                db.install(&spec, &Offer::fixture(rejected.clone()))
                    .is_err()
            );
            assert!(db.activate(&spec, rejected, &data).is_err());
        }
        let staged = db.activate(&spec, &next, &data).unwrap();
        assert_eq!(staged.version, next);
        assert!(staged.other.is_none());
        assert!(db.install(&spec, &Offer::fixture(next.clone())).is_err());
        let path = db.dir(&spec).join("active.json");
        let before = fs::read(&path).unwrap();
        assert!(db.switch(&spec, &staged).is_err());
        assert!(db.open_once(&spec, &staged).is_err());
        assert!(db.cache_previous(&spec, &older, &data, &next).is_err());
        assert!(
            db.fetch_previous(&spec, &Offer::fixture(older), &next)
                .is_err()
        );
        assert!(db.activate(&spec, &next, &data).is_err());
        assert!(db.activate(&spec, &running, &data).is_err());
        assert_eq!(fs::read(&path).unwrap(), before);
        let updated = db.activate(&spec, &later, &data).unwrap();
        assert!(updated.other.is_none());
        assert!(read_state(&db.dir(&spec)).unwrap().previous.is_none());
        assert!(db.activate(&spec, &next, &data).is_err());
        let reloaded = store(&tmp).installed(&spec).unwrap().unwrap();
        assert_eq!(reloaded.version, later);
        assert!(reloaded.other.is_none());
        assert!(db.switch(&spec, &reloaded).is_err());
    }

    #[test]
    fn legacy_collector_choices_cannot_pin_the_launcher_to_an_older_version() {
        let tmp = TempDir::new().unwrap();
        let db = store(&tmp);
        let spec = AppSpec::collector();
        let Ok(package) = spec.package() else { return };
        let data = collector_bytes(&package);
        let dir = db.dir(&spec);
        let running = current_version();
        let first = Version::new(running.major + 1, 0, 0);
        let newest = Version::new(running.major + 2, 0, 0);
        db.activate(&spec, &first, &data).unwrap();
        let first_record = read_state(&dir).unwrap().current.unwrap();
        db.activate(&spec, &newest, &data).unwrap();
        let newest_record = read_state(&dir).unwrap().current.unwrap();
        for current in [None, Some(first_record.clone())] {
            let selected = current
                .as_ref()
                .map_or_else(|| running.clone(), |b| b.version.clone());
            let legacy = State {
                current,
                previous: Some(newest_record.clone()),
                selected_older: Some(selected),
            };
            legacy.save(&dir).unwrap();
            let found = db.installed(&spec).unwrap().unwrap();
            assert_eq!(found.version, newest);
            assert!(found.other.is_none());
            assert!(db.switch(&spec, &found).is_err());
            assert!(db.activate(&spec, &first, &data).is_err());
            assert_eq!(
                read_state(&dir)
                    .unwrap()
                    .for_collector()
                    .current
                    .unwrap()
                    .version,
                newest
            );
        }

        // A newer launcher must ignore every older record, including legacy selections.
        let mut old = first_record;
        old.version = Version::new(0, 0, 1);
        State {
            current: Some(old.clone()),
            previous: None,
            selected_older: Some(old.version),
        }
        .save(&dir)
        .unwrap();
        assert!(!db.start_update().unwrap());
        let found = db.installed(&spec).unwrap().unwrap();
        assert_eq!(found.version, running);
        assert!(found.other.is_none());
    }

    #[test]
    fn confirmed_collector_forgets_recovery_record_and_old_selection() {
        let tmp = TempDir::new().unwrap();
        let db = store(&tmp);
        let spec = AppSpec::collector();
        let dir = db.dir(&spec);
        let older = Build {
            version: Version::new(0, 0, 1),
            folder: "build-old".into(),
            hash: "test".into(),
            updated_at: None,
        };
        let active = Build {
            version: current_version(),
            folder: "build-active".into(),
            ..older.clone()
        };
        for legacy in [false, true] {
            let mut state = State {
                current: Some(active.clone()),
                previous: Some(older.clone()),
                ..State::default()
            };
            if legacy {
                std::mem::swap(&mut state.current, &mut state.previous);
                state.selected_older = Some(older.version.clone());
            }
            state.save(&dir).unwrap();
            Store::confirm_collector(&dir).unwrap();
            let saved = read_state(&dir).unwrap();
            assert_eq!(saved.current.unwrap().version, current_version());
            assert!(saved.previous.is_none());
            assert!(saved.selected_older.is_none());
        }
    }

    #[test]
    fn failed_collector_install_does_not_replace_the_working_launcher() {
        let tmp = TempDir::new().unwrap();
        let store = store(&tmp);
        let spec = AppSpec::collector();
        let Ok(package) = spec.package() else { return };
        let version = Version::new(current_version().major + 1, 0, 0);
        let app = store
            .activate(&spec, &version, &collector_bytes(&package))
            .unwrap();
        fs::write(&app.exe, b"corrupt").unwrap();
        assert!(store.start_update().is_err());
        let working = store.installed(&spec).unwrap().unwrap();
        assert_eq!(working.version, current_version());
        assert!(working.other.is_none());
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
        assert_eq!(second.other, Some(a.clone()));
        assert!(store.activate(&app, &a, &data).is_err());
        assert_eq!(fs::read(first.exe).unwrap(), b"first");
        assert_eq!(store.switch(&app, &second).unwrap().version, a);
        assert_eq!(fs::read(second.exe).unwrap(), b"second");
    }

    #[test]
    #[ignore = "Download and verify the Windows tools in a temporary directory"]
    fn github_download() {
        let temp = TempDir::new().unwrap();
        let store = store(&temp);
        let github = Github::new().unwrap();
        for spec in catalog::parse(BUILTINS).unwrap() {
            let spec = catalog::windows_release_fixture(spec);
            let offer = github.check(&spec).unwrap().expect("Windows release");
            let installed = store.install(&spec, &offer).unwrap();
            assert!(installed.exe.is_file());
            if spec.id == "100mscript" {
                let resources = installed.exe.parent().unwrap();
                assert!(resources.join("filters").is_dir());
                assert!(resources.join("filtre_5G").is_dir());
            }
            let previous = github
                .previous(&spec, &installed.version)
                .unwrap()
                .expect("previous Windows release");
            let pair = store
                .fetch_previous(&spec, &previous, &installed.version)
                .unwrap();
            assert_eq!(pair.exe, installed.exe);
            assert_eq!(pair.other.as_ref(), Some(&previous.version));
            let older = store.switch(&spec, &pair).unwrap();
            assert_eq!(older.version, previous.version);
            assert_ne!(older.exe, installed.exe);
            assert_eq!(store.installed(&spec).unwrap().unwrap().exe, older.exe);
            let latest = store.switch(&spec, &older).unwrap();
            assert_eq!(latest.exe, installed.exe);
            println!(
                "{} {} -> {} -> {}",
                spec.name, installed.version, older.version, latest.version
            );
        }
    }
}
