use super::*;
use std::ptr::null_mut;

extern "system" {
    fn GetVolumeInformationW(
        root: *const u16,
        label: *mut u16,
        len: u32,
        serial: *mut u32,
        max_len: *mut u32,
        flags: *mut u32,
        fs: *mut u16,
        fs_len: u32,
    ) -> i32;
}

// Query only a local volume GUID recorded by the scanner. Drive letters can be reused.
fn volume_name(volume: &str) -> String {
    let Some(guid) = volume
        .strip_prefix(r"\\?\Volume{")
        .and_then(|s| s.strip_suffix("}\\"))
    else {
        return String::new();
    };
    if guid.len() != 36 || !guid.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-') {
        return String::new();
    }
    let root: Vec<_> = volume.encode_utf16().chain([0]).collect();
    let mut label = [0u16; 261];
    let ok = unsafe {
        GetVolumeInformationW(
            root.as_ptr(),
            label.as_mut_ptr(),
            261,
            null_mut(),
            null_mut(),
            null_mut(),
            null_mut(),
            0,
        )
    };
    if ok == 0 {
        return String::new();
    }
    String::from_utf16_lossy(&label[..label.iter().position(|&x| x == 0).unwrap_or(label.len())])
}

pub fn source(s: &Snap) -> String {
    let mut ids = s.volumes.split('|');
    s.roots
        .split('|')
        .map(|root| {
            let name = volume_name(ids.next().unwrap_or_default());
            let Some(letter) = root.get(..2) else {
                return root.to_owned();
            };
            let suffix = root.get(3..).unwrap_or_default();
            let mut label = if name.is_empty() {
                letter.to_owned()
            } else {
                format!("{letter} {name}")
            };
            if !suffix.is_empty() {
                label += " / ";
                label += suffix
            }
            label
        })
        .collect::<Vec<_>>()
        .join("   +   ")
}

pub fn title(s: &Snap) -> String {
    let stamp = date(s);
    let name = s.name.trim();
    if stamp.is_empty() {
        return name.to_owned();
    }
    if name.is_empty() || name.replace('.', ":") == stamp {
        return stamp;
    }
    // Legacy defaults captured the minute when the form opened.
    if name.len() == 16 && chrono::NaiveDateTime::parse_from_str(name, "%Y-%m-%d %H.%M").is_ok() {
        return name.replace('.', ":");
    }
    format!("{name}   ·   {stamp}")
}

pub fn choice(s: &Snap, source: &str) -> String {
    format!("{source}   |   {}", title(s))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn default_timestamp_is_shown_once() {
        let mut s = Snap {
            time: "/Date(1798460944510)/".into(),
            ..Default::default()
        };
        let stamp = date(&s);
        s.name = stamp.replace(':', ".");
        assert_eq!(title(&s), stamp);
        s.name = "После установки".into();
        assert_eq!(title(&s), format!("После установки   ·   {stamp}"));
        s.roots = "C:\\|D:\\".into();
        assert_eq!(source(&s), "C:   +   D:");
    }
}

pub fn duration(ms: u64, ru: bool) -> String {
    let (h, m, s) = if ru {
        ("ч", "мин", "с")
    } else {
        ("h", "min", "s")
    };
    let secs = ms / 1000;
    let (first, unit, second, other) = match secs {
        0 => return format!("< 1 {s}"),
        1..=59 => return format!("{secs} {s}"),
        60..=3599 => (secs / 60, m, secs % 60, s),
        _ => (secs / 3600, h, secs / 60 % 60, m),
    };
    if second == 0 {
        format!("{first} {unit}")
    } else {
        format!("{first} {unit} {second} {other}")
    }
}

pub fn automatic(n: u64, ru: bool) -> String {
    format!("{} {n}", if ru { "Снимок" } else { "Snapshot" })
}

#[cfg(test)]
mod presentation_tests {
    use super::*;
    #[test]
    fn short_durations() {
        for (ms, expected) in [
            (500, "< 1 с"),
            (1000, "1 с"),
            (59999, "59 с"),
            (60000, "1 мин"),
            (65040, "1 мин 5 с"),
            (3600000, "1 ч"),
            (4259999, "1 ч 10 мин"),
        ] {
            assert_eq!(duration(ms, true), expected);
        }
        assert_eq!(duration(4259999, false), "1 h 10 min");
    }
}
