use chrono::Local;
use flate2::{read::GzDecoder, write::GzEncoder, Compression};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    fs::{self, File, OpenOptions},
    io::{self, BufReader, BufWriter, Read, Seek, SeekFrom, Write},
    os::windows::{
        ffi::OsStrExt,
        fs::{MetadataExt, OpenOptionsExt},
        io::AsRawHandle,
    },
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, AtomicUsize, Ordering::*},
};
#[allow(non_snake_case)]
extern "system" {
    fn GetFileInformationByHandle(h: *mut std::ffi::c_void, info: *mut u32) -> i32;
    fn GetCompressedFileSizeW(p: *const u16, h: *mut u32) -> u32;
    fn GetVolumeNameForVolumeMountPointW(p: *const u16, name: *mut u16, n: u32) -> i32;
    fn GetDiskFreeSpaceExW(p: *const u16, av: *mut u64, total: *mut u64, free: *mut u64) -> i32;
    pub fn GetLogicalDrives() -> u32;
}
#[link(name = "shell32")]
extern "system" {
    fn IsUserAnAdmin() -> i32;
}
pub fn admin() -> bool {
    unsafe { IsUserAnAdmin() != 0 }
}
fn wide(p: &Path) -> Vec<u16> {
    p.as_os_str().encode_wide().chain([0]).collect()
}
fn id(p: &Path) -> u64 {
    let Ok(f) = OpenOptions::new()
        .access_mode(0)
        .custom_flags(0x02200000)
        .open(p)
    else {
        return 0;
    };
    let mut w = [0u32; 13];
    if unsafe { GetFileInformationByHandle(f.as_raw_handle(), w.as_mut_ptr()) } == 0 || w[10] != 1 {
        return 0;
    }
    (w[11] as u64) << 32 | w[12] as u64
}
#[derive(Default, Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "PascalCase")]
pub struct Snap {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub elevated: Option<bool>,
    pub name: String,
    pub note: String,
    pub roots: String,
    pub volumes: String,
    pub time: String,
    pub count: u64,
    pub bytes: u64,
    pub free: u64,
    pub capacity: u64,
    pub skip: u64,
    pub links: u64,
    pub unknown: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skip_offset: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<u64>,
    #[serde(skip)]
    pub file: PathBuf,
}
#[derive(Serialize, Deserialize, Debug)]
pub struct Skipped {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<Result<String, String>>,
    pub path: String,
    pub directory: Option<bool>,
    pub reason: SkipReason,
}
#[derive(Serialize, Deserialize, Debug)]
pub enum SkipReason {
    Reparse,
    Directory(String),
    Entry(String),
    Metadata(String),
    Encoding,
}
fn link_target(path: &Path) -> Result<String, String> {
    let dest = fs::read_link(path).map_err(|e| e.to_string())?;
    // Resolve relative targets against the link's parent without following the link.
    let full = path.parent().unwrap_or(Path::new("")).join(dest);
    let s = full.to_string_lossy();
    if let Some(unc) = s.strip_prefix(r"\\?\UNC\") {
        return Ok(format!(r"\\{unc}"));
    }
    if let Some(local) = s
        .strip_prefix(r"\\?\")
        .filter(|p| p.as_bytes().get(1) == Some(&b':'))
    {
        return Ok(local.into());
    }
    Ok(s.into_owned())
}
impl Skipped {
    fn new(path: &Path, directory: Option<bool>, reason: SkipReason) -> Self {
        Self {
            target: matches!(reason, SkipReason::Reparse).then(|| link_target(path)),
            path: path.to_string_lossy().into_owned(),
            directory,
            reason,
        }
    }
}
impl Snap {
    pub fn skipped(&self) -> io::Result<Option<Vec<Skipped>>> {
        let Some(offset) = self.skip_offset else {
            return Ok(None);
        };
        let mut f = File::open(&self.file)?;
        if offset < 65536 || offset >= f.metadata()?.len() {
            return Err(err());
        }
        f.seek(SeekFrom::Start(offset))?;
        let rows: Vec<Skipped> = serde_json::from_reader(BufReader::new(GzDecoder::new(f)))?;
        if self.skip.checked_add(self.links) != Some(rows.len() as u64) {
            return Err(err());
        }
        Ok(Some(rows))
    }
}
fn err() -> io::Error {
    io::Error::other("Invalid snapshot")
}
fn string(w: &mut impl Write, s: &str) -> io::Result<()> {
    let mut n = s.len();
    while n >= 128 {
        w.write_all(&[n as u8 | 128])?;
        n >>= 7
    }
    w.write_all(&[n as u8])?;
    w.write_all(s.as_bytes())
}
fn read<const N: usize>(r: &mut impl Read) -> io::Result<[u8; N]> {
    let mut a = [0; N];
    r.read_exact(&mut a)?;
    Ok(a)
}
fn text(r: &mut impl Read) -> io::Result<String> {
    let mut n = 0usize;
    for shift in [0, 7, 14] {
        let v = read::<1>(r)?[0];
        n |= ((v & 127) as usize) << shift;
        if v < 128 {
            if n > 131072 {
                return Err(err());
            }
            let mut b = vec![0; n];
            r.read_exact(&mut b)?;
            return String::from_utf8(b).map_err(|_| err());
        }
    }
    Err(err())
}
impl Snap {
    pub fn load(p: &Path) -> io::Result<Self> {
        let mut f = File::open(p)?;
        if text(&mut f)? != "DiskDiff1" {
            return Err(err());
        }
        let mut s: Self = serde_json::from_str(&text(&mut f)?)?;
        s.file = p.into();
        Ok(s)
    }
    fn header(&self, f: &mut File) -> io::Result<()> {
        let mut buf = vec![];
        string(&mut buf, "DiskDiff1")?;
        string(
            &mut buf,
            &serde_json::to_string(self)?
                .replace("/Date(", "\\/Date(")
                .replace(")/", ")\\/"),
        )?;
        if buf.len() > 65536 {
            return Err(err());
        }
        buf.resize(65536, 0);
        f.rewind()?;
        f.write_all(&buf)
    }
    pub fn edit(&self) -> io::Result<()> {
        self.header(&mut OpenOptions::new().write(true).open(&self.file)?)
    }
    pub fn scan(
        dest: &Path,
        roots: Vec<String>,
        name: String,
        note: String,
        stop: &AtomicBool,
        count: &AtomicUsize,
    ) -> io::Result<Self> {
        let started = std::time::Instant::now();
        fs::create_dir_all(dest)?;
        let now = Local::now();
        let mut s = Snap {
            elevated: Some(admin()),
            name,
            note,
            roots: roots.join("|"),
            time: format!("/Date({})/", now.timestamp_millis()),
            file: dest.join(format!(
                "{}-{}.ddsnap",
                now.timestamp_nanos_opt().unwrap(),
                std::process::id()
            )),
            ..Default::default()
        };
        let mut ids = vec![];
        let mut seen = vec![];
        for p in &roots {
            let r = p
                .get(..3)
                .filter(|r| r.ends_with(":\\"))
                .ok_or_else(|| io::Error::other("Local drives only"))?;
            if seen.contains(&r) {
                continue;
            }
            seen.push(r);
            let path = wide(Path::new(r));
            let (mut total, mut free, mut avail) = (0, 0, 0);
            let mut u = [0; 100];
            unsafe {
                if GetDiskFreeSpaceExW(path.as_ptr(), &mut avail, &mut total, &mut free) == 0 {
                    return Err(io::Error::last_os_error());
                }
                ids.push(
                    if GetVolumeNameForVolumeMountPointW(path.as_ptr(), u.as_mut_ptr(), 100) != 0 {
                        String::from_utf16_lossy(
                            &u[..u.iter().position(|&x| x == 0).unwrap_or(100)],
                        )
                    } else {
                        r.to_string()
                    },
                );
            }
            s.free += free;
            s.capacity += total;
        }
        s.volumes = ids.join("|");
        let tmp = s.file.with_extension("partial");
        let mut f = File::create_new(&tmp)?;
        let res = (|| -> io::Result<()> {
            f.seek(SeekFrom::Start(65536))?;
            let mut w = BufWriter::new(GzEncoder::new(&mut f, Compression::fast()));
            let mut skipped = Vec::new();
            let mut stack: Vec<PathBuf> = roots.iter().map(PathBuf::from).collect();
            while let Some(dir) = stack.pop() {
                if stop.load(Relaxed) {
                    return Err(io::Error::other("Cancelled"));
                }
                match fs::symlink_metadata(&dir) {
                    Ok(m) if m.file_attributes() & 1024 != 0 => {
                        skipped.push(Skipped::new(&dir, Some(true), SkipReason::Reparse));
                        continue;
                    }
                    Err(e) => {
                        skipped.push(Skipped::new(
                            &dir,
                            Some(true),
                            SkipReason::Metadata(e.to_string()),
                        ));
                        continue;
                    }
                    _ => {}
                }
                let entries = match fs::read_dir(&dir) {
                    Ok(entries) => entries,
                    Err(e) => {
                        skipped.push(Skipped::new(
                            &dir,
                            Some(true),
                            SkipReason::Directory(e.to_string()),
                        ));
                        continue;
                    }
                };
                for e in entries {
                    if stop.load(Relaxed) {
                        return Err(io::Error::other("Cancelled"));
                    }
                    let e = match e {
                        Ok(entry) => entry,
                        Err(err) => {
                            skipped.push(Skipped::new(
                                &dir,
                                None,
                                SkipReason::Entry(err.to_string()),
                            ));
                            continue;
                        }
                    };
                    let path = e.path();
                    if path == tmp {
                        continue;
                    }
                    let m = match e.metadata() {
                        Ok(m) => m,
                        Err(err) => {
                            skipped.push(Skipped::new(
                                &path,
                                e.file_type().ok().map(|t| t.is_dir()),
                                SkipReason::Metadata(err.to_string()),
                            ));
                            continue;
                        }
                    };
                    let attr = m.file_attributes();
                    if attr & 1024 != 0 {
                        skipped.push(Skipped::new(&path, Some(m.is_dir()), SkipReason::Reparse));
                        continue;
                    }
                    let Some(p) = path.to_str() else {
                        skipped.push(Skipped::new(&path, Some(m.is_dir()), SkipReason::Encoding));
                        continue;
                    };
                    let (mut size, mut disk) = (0, 0);
                    if m.is_dir() {
                        stack.push(path.clone())
                    } else {
                        size = m.file_size();
                        let mut hi = 0;
                        let lo = unsafe { GetCompressedFileSizeW(wide(&path).as_ptr(), &mut hi) };
                        disk = if lo == u32::MAX
                            && io::Error::last_os_error().raw_os_error() != Some(0)
                        {
                            s.unknown += 1;
                            u64::MAX
                        } else {
                            (hi as u64) << 32 | lo as u64
                        };
                    }
                    string(&mut w, p)?;
                    for n in [
                        size,
                        disk,
                        m.creation_time() + 504911232000000000,
                        m.last_write_time() + 504911232000000000,
                    ] {
                        w.write_all(&n.to_le_bytes())?
                    }
                    w.write_all(&attr.to_le_bytes())?;
                    w.write_all(&id(&path).to_le_bytes())?;
                    s.count += 1;
                    s.bytes += size;
                    count.store(s.count as usize, Relaxed);
                }
            }
            w.into_inner().map_err(|e| e.into_error())?.finish()?;
            // Keep the main gzip stream readable by older DiskDiff releases.
            s.links = skipped
                .iter()
                .filter(|x| matches!(x.reason, SkipReason::Reparse))
                .count() as u64;
            s.skip = skipped.len() as u64 - s.links;
            s.skip_offset = Some(f.stream_position()?);
            let mut log = GzEncoder::new(&mut f, Compression::fast());
            serde_json::to_writer(&mut log, &skipped)?;
            log.finish()?;
            s.duration_ms = Some(started.elapsed().as_millis() as u64);
            s.header(&mut f)?;
            f.sync_all()
        })();
        drop(f);
        if let Err(e) = res {
            let _ = fs::remove_file(tmp);
            return Err(e);
        }
        fs::rename(tmp, &s.file)?;
        Ok(s)
    }
}
#[derive(Default, Clone, Copy)]
pub struct Item {
    pub size: u64,
    pub disk: u64,
    pub created: u64,
    pub modified: u64,
    pub attr: u32,
    pub id: u64,
}
#[derive(Default)]
pub struct Row {
    pub unavailable: usize,
    pub path: String,
    pub a: Option<Item>,
    pub b: Option<Item>,
    pub related: Option<String>,
}
impl Row {
    pub fn dir(&self) -> bool {
        self.b.or(self.a).unwrap().attr & 16 != 0
    }
    pub fn old(&self) -> u64 {
        self.a.map_or(0, |x| x.size)
    }
    pub fn now(&self) -> u64 {
        self.b.map_or(0, |x| x.size)
    }
    pub fn delta(&self) -> i64 {
        if self.unavailable != 0 {
            return 0;
        }
        self.now() as i64 - self.old() as i64
    }
    pub fn kind(&self) -> usize {
        if self.unavailable != 0 {
            return self.unavailable;
        }
        match (self.a, self.b) {
            (None, _) => 2,
            (_, None) => 3,
            (Some(a), Some(b)) => {
                if b.size > a.size {
                    4
                } else if b.size < a.size {
                    5
                } else if (a.attr, a.modified, a.created) != (b.attr, b.modified, b.created) {
                    6
                } else {
                    0
                }
            }
        }
    }
}
pub fn different_access(a: &Snap, b: &Snap) -> bool {
    matches!((a.elevated,b.elevated),(Some(x),Some(y)) if x!=y)
}
#[derive(Default)]
struct Missing(std::collections::HashSet<String>);
impl Missing {
    fn load(s: &Snap) -> io::Result<Self> {
        Ok(Self(
            s.skipped()?
                .unwrap_or_default()
                .into_iter()
                .filter(|e| matches!(e.reason, SkipReason::Directory(_) | SkipReason::Metadata(_)))
                .map(|e| e.path.trim_end_matches('\\').to_lowercase())
                .collect(),
        ))
    }
    fn covers(&self, path: &str) -> bool {
        if self.0.is_empty() {
            return false;
        }
        let lower = path.to_lowercase();
        let mut p = lower.trim_end_matches('\\');
        loop {
            if self.0.contains(p) {
                return true;
            }
            let Some((parent, _)) = p.rsplit_once('\\') else {
                return false;
            };
            p = parent;
        }
    }
}
pub fn compare(a: Option<&Snap>, b: &Snap, stop: &AtomicBool) -> io::Result<Vec<Row>> {
    let mut rows: Vec<Row> = vec![];
    let mut index = HashMap::<String, usize>::new();
    for (side, s) in [a, Some(b)].into_iter().enumerate() {
        let Some(s) = s else { continue };
        let mut f = File::open(&s.file)?;
        f.seek(SeekFrom::Start(65536))?;
        let mut r = BufReader::new(GzDecoder::new(BufReader::new(f)));
        let mut dirs = vec![];
        for _ in 0..s.count {
            if stop.load(Relaxed) {
                return Err(io::Error::other("Cancelled"));
            }
            let path = text(&mut r)?;
            let i = Item {
                size: u64::from_le_bytes(read(&mut r)?),
                disk: u64::from_le_bytes(read(&mut r)?),
                created: u64::from_le_bytes(read(&mut r)?),
                modified: u64::from_le_bytes(read(&mut r)?),
                attr: u32::from_le_bytes(read(&mut r)?),
                id: u64::from_le_bytes(read(&mut r)?),
            };
            let idx = *index.entry(path.clone()).or_insert_with(|| {
                rows.push(Row {
                    path,
                    ..Default::default()
                });
                rows.len() - 1
            });
            if side == 0 {
                rows[idx].a = Some(i)
            } else {
                rows[idx].b = Some(i)
            }
            if i.attr & 16 != 0 {
                dirs.push(idx)
            } else {
                add(&mut rows, &index, idx, side)
            }
        }
        if r.read(&mut [0])? != 0 {
            return Err(err());
        }
        for idx in dirs.into_iter().rev() {
            add(&mut rows, &index, idx, side)
        }
    }
    drop(index);
    if let Some(first) = a {
        let before = Missing::load(first)?;
        let after = Missing::load(b)?;
        for c in &mut rows {
            if c.a.is_some() && c.b.is_some() && !c.dir() {
                continue;
            }
            let x = before.covers(&c.path);
            let y = after.covers(&c.path);
            c.unavailable = match (x, y) {
                (true, false) => 7,
                (false, true) => 8,
                (true, true) => 9,
                _ => 0,
            };
        }
        let mut old = HashMap::new();
        for (idx, c) in rows.iter().enumerate() {
            if let (Some(i), None) = (c.a, c.b) {
                if c.unavailable == 0 && i.id != 0 {
                    old.insert((c.path.chars().next(), i.id, i.created), idx);
                }
            }
        }
        for idx in 0..rows.len() {
            let c = &rows[idx];
            if c.unavailable != 0 {
                continue;
            }
            if let (None, Some(i)) = (c.a, c.b) {
                if let Some(j) = old.remove(&(c.path.chars().next(), i.id, i.created)) {
                    rows[j].related = Some(c.path.clone());
                    rows[idx].related = Some(rows[j].path.clone());
                }
            }
        }
    }
    Ok(rows)
}
fn add(rows: &mut [Row], map: &HashMap<String, usize>, idx: usize, side: usize) {
    if let Some((parent, _)) = rows[idx].path.rsplit_once('\\') {
        if let Some(&j) = map.get(parent) {
            let n = if side == 0 {
                rows[idx].old()
            } else {
                rows[idx].now()
            };
            if let Some(i) = if side == 0 {
                &mut rows[j].a
            } else {
                &mut rows[j].b
            } {
                i.size = i.size.saturating_add(n)
            }
        }
    }
}

#[test]
fn skipped_boundaries() {
    let m = Missing([r"c:\data".into()].into_iter().collect());
    assert!(m.covers(r"C:\Data\test"));
    assert!(!m.covers(r"C:\Database"));
}
