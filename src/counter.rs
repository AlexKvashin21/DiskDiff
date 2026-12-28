use super::*;
use std::io::{self, Write};

#[derive(Default, serde::Serialize, serde::Deserialize)]
pub struct Counter {
    last: u64,
    legacy: HashMap<String, u64>,
    #[serde(default)]
    names: HashMap<String, String>,
}
impl Counter {
    fn path(home: &Path) -> PathBuf {
        home.join("DiskDiff.ini")
    }
    fn read(home: &Path) -> io::Result<String> {
        match fs::read_to_string(Self::path(home)) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(String::new()),
            other => other,
        }
    }
    fn value<'a>(cfg: &'a str, key: &str) -> Option<&'a str> {
        cfg.lines().find_map(|line| line.strip_prefix(key))
    }
    pub fn settings(home: &Path) -> io::Result<(PathBuf, bool)> {
        let cfg = Self::read(home)?;
        let (folder, lang) = if cfg.starts_with("[DiskDiff]") {
            (Self::value(&cfg, "Folder="), Self::value(&cfg, "Language="))
        } else {
            (cfg.lines().next(), cfg.lines().nth(1))
        };
        Ok((
            folder
                .map(PathBuf::from)
                .unwrap_or_else(|| home.join("Snapshots")),
            lang != Some("en"),
        ))
    }
    pub fn load(home: &Path) -> io::Result<Self> {
        let cfg = Self::read(home)?;
        let last = Self::value(&cfg, "LastSnapshotNumber=")
            .ok_or_else(|| io::Error::other("Missing snapshot counter"))?
            .parse()
            .map_err(io::Error::other)?;
        let legacy = serde_json::from_str(Self::value(&cfg, "LegacyNumbers=").unwrap_or("{}"))?;
        let names = serde_json::from_str(Self::value(&cfg, "LegacyNames=").unwrap_or("{}"))?;
        let mut state = Self {
            last,
            legacy,
            names,
        };
        state.freeze_names(Self::value(&cfg, "Language=") != Some("en"));
        Ok(state)
    }
    fn freeze_names(&mut self, ru: bool) {
        for (time, n) in &self.legacy {
            self.names
                .entry(time.clone())
                .or_insert_with(|| labels::automatic(*n, ru));
        }
    }
    fn write_ini(&self, home: &Path, folder: &Path, ru: bool) -> io::Result<()> {
        let tmp = home.join(format!("DiskDiff-{}.tmp", std::process::id()));
        let mut f = fs::File::create_new(&tmp)?;
        let result = (|| {
            writeln!(
                f,
                "[DiskDiff]\nFolder={}\nLanguage={}\nLastSnapshotNumber={}\nLegacyNumbers={}\nLegacyNames={}",
                folder.display(),
                if ru { "ru" } else { "en" },
                self.last,
                serde_json::to_string(&self.legacy)?,serde_json::to_string(&self.names)?
            )?;
            f.sync_all()?;
            drop(f);
            fs::rename(&tmp, Self::path(home))
        })();
        if result.is_err() {
            let _ = fs::remove_file(tmp);
        }
        result
    }
    fn save(&self, home: &Path) -> io::Result<()> {
        let (folder, ru) = Self::settings(home)?;
        self.write_ini(home, &folder, ru)
    }
    pub fn save_settings(home: &Path, folder: &Path, ru: bool) -> io::Result<()> {
        let _lock = Self::guard(home)?;
        Self::load(home)?.write_ini(home, folder, ru)
    }
    fn guard(home: &Path) -> io::Result<fs::File> {
        use std::os::windows::fs::OpenOptionsExt;
        // Hold an exclusive, delete-on-close handle only during a transaction.
        fs::File::options()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .share_mode(0)
            .custom_flags(0x04000000)
            .open(home.join("DiskDiff.counter.lock"))
    }
    pub fn init(home: &Path, library: &[Snap]) -> io::Result<Self> {
        if Self::read(home)?.starts_with("[DiskDiff]") {
            return Self::load(home);
        }
        let _lock = Self::guard(home)?;
        if Self::read(home)?.starts_with("[DiskDiff]") {
            return Self::load(home);
        }
        let old = home.join("DiskDiff.counter.json");
        let mut state = if old.try_exists()? {
            serde_json::from_slice::<Self>(&fs::read(old)?)?
        } else {
            let mut state = Self::default();
            for s in library.iter().rev() {
                state.last += 1;
                if Self::old_name(s) {
                    state.legacy.insert(s.time.clone(), state.last);
                }
            }
            state
        };
        state.freeze_names(Self::settings(home)?.1);
        state.save(home)?;
        Self::load(home)
    }
    fn old_name(s: &Snap) -> bool {
        let n = s.name.trim();
        n.is_empty()
            || n == date(s)
            || (n.len() == 16 && chrono::NaiveDateTime::parse_from_str(n, "%Y-%m-%d %H.%M").is_ok())
    }
    pub fn display(&self, s: &Snap) -> String {
        if Self::old_name(s) {
            if let Some(name) = self.names.get(&s.time) {
                return name.clone();
            }
        }
        s.name.clone()
    }
    pub fn next(&self) -> io::Result<u64> {
        self.last
            .checked_add(1)
            .ok_or_else(|| io::Error::other("Snapshot counter overflow"))
    }
    pub fn create(
        home: &Path,
        number: u64,
        ru: bool,
        scan: impl FnOnce() -> io::Result<Snap>,
    ) -> io::Result<()> {
        let _lock = Self::guard(home)?;
        let mut state = Self::load(home)?;
        if state.next()? != number {
            return Err(io::Error::other(tr!(
                ru,
                "Номер уже занят. Откройте форму создания заново.",
                "Number already used. Reopen the creation form."
            )));
        }
        let _snapshot = scan()?;
        state.last = number;
        state.save(home).map_err(|e| {
            io::Error::other(format!(
                "{}: {e}",
                tr!(
                    ru,
                    "Снимок сохранён, но счётчик не обновлён",
                    "Snapshot saved but counter update failed"
                )
            ))
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn survives_deletion_restart_and_cancel() {
        let dir = std::env::temp_dir().join(format!("DiskDiff-count-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        assert_eq!(Counter::init(&dir, &[]).unwrap().next().unwrap(), 1);
        for n in 1..=2 {
            let path = dir.join(format!("{n}.ddsnap"));
            Counter::create(&dir, n, true, || {
                fs::write(&path, "test")?;
                Ok(Snap {
                    name: "Custom title".into(),
                    ..Default::default()
                })
            })
            .unwrap();
            fs::remove_file(path).unwrap();
        }
        assert!(Counter::create(&dir, 3, true, || Err(io::Error::other("cancelled"))).is_err());
        assert_eq!(Counter::init(&dir, &[]).unwrap().next().unwrap(), 3);
        assert!(Counter::create(&dir, 2, true, || panic!("stale")).is_err());
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn migrate_once() {
        let dir = std::env::temp_dir().join(format!("DiskDiff-upgrade-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let lib = ["2026-12-28 20.02", "2026-12-28 19.46"].map(|v| Snap {
            name: v.into(),
            time: v.into(),
            ..Default::default()
        });
        let state = Counter::init(&dir, &lib).unwrap();
        assert_eq!(state.display(&lib[0]), "Снимок 2");
        assert_eq!(Counter::init(&dir, &lib[..1]).unwrap().next().unwrap(), 3);
        fs::remove_dir_all(dir).unwrap();
    }
}
#[test]
fn settings_migration() {
    let home = std::env::temp_dir().join(format!("DiskDiff-ini-{}", std::process::id()));
    fs::create_dir(&home).unwrap();
    fs::write(home.join("DiskDiff.ini"), "D:\\Снимки\nru").unwrap();
    fs::write(
        home.join("DiskDiff.counter.json"),
        r#"{"last":7,"legacy":{"A":1}}"#,
    )
    .unwrap();
    let state = Counter::init(&home, &[]).unwrap();
    assert_eq!(state.next().unwrap(), 8);
    assert_eq!(state.legacy["A"], 1);
    assert_eq!(
        Counter::settings(&home).unwrap(),
        (PathBuf::from("D:\\Снимки"), true)
    );
    let folder = home.join("New=place");
    Counter::save_settings(&home, &folder, false).unwrap();
    assert_eq!(Counter::load(&home).unwrap().next().unwrap(), 8);
    Counter::create(&home, 8, false, || Ok(Snap::default())).unwrap();
    assert_eq!(Counter::settings(&home).unwrap(), (folder, false));
    assert_eq!(Counter::init(&home, &[]).unwrap().next().unwrap(), 9);
    assert!(!home.join("DiskDiff.counter.lock").exists());
    fs::remove_dir_all(home).unwrap();
}
#[test]
fn language_switch_preserves_names() {
    let home = std::env::temp_dir().join(format!("DiskDiff-lang-{}", std::process::id()));
    fs::create_dir(&home).unwrap();
    let old = Snap {
        name: "2026-12-28 19.46".into(),
        time: "A".into(),
        ..Default::default()
    };
    for (lang, expected) in [("ru", "Снимок 1"), ("en", "Snapshot 1")] {
        fs::write(
            home.join("DiskDiff.ini"),
            format!("[DiskDiff]\nLanguage={lang}\nLastSnapshotNumber=1\nLegacyNumbers={{\"A\":1}}"),
        )
        .unwrap();
        Counter::save_settings(&home, &home, lang != "ru").unwrap();
        let state = Counter::init(&home, &[]).unwrap();
        assert_eq!(state.display(&old), expected);
        for n in ["Снимок 2", "Snapshot 3", "Мои данные"] {
            let snap = Snap {
                name: n.into(),
                ..Default::default()
            };
            assert_eq!(state.display(&snap), n);
        }
    }
    fs::remove_dir_all(home).unwrap();
}
