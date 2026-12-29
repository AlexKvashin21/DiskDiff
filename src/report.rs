use diskdiff::*;
use serde_json::json;
use std::collections::HashMap;
use std::io::{self, Write};
pub const KINDS: [&str; 10] = [
    "same",
    "changed",
    "new",
    "removed",
    "grew",
    "shrank",
    "modified",
    "previously_unavailable",
    "now_unavailable",
    "unavailable_both",
];
pub fn size(n: u64) -> String {
    let mut v = n as f64;
    for unit in ["B", "KiB", "MiB", "GiB", "TiB", "PiB"] {
        if v < 1024. {
            return format!("{v:.1} {unit}");
        }
        v /= 1024.
    }
    n.to_string()
}
#[derive(Default)]
pub struct Mask {
    ids: HashMap<String, usize>,
}
impl Mask {
    fn path(&mut self, p: &str, m: usize) -> String {
        if m == 0 {
            return p.into();
        }
        if m == 2 {
            let mut full = String::new();
            return p
                .split('\\')
                .map(|x| {
                    full.push_str(x);
                    full.push('\\');
                    let n = self.ids.len() + 1;
                    format!("#{}", self.ids.entry(full.clone()).or_insert(n))
                })
                .collect::<Vec<_>>()
                .join("/");
        }
        for key in ["LOCALAPPDATA", "APPDATA", "USERPROFILE"] {
            if let Ok(v) = std::env::var(key) {
                if !v.is_empty()
                    && p.get(..v.len()).is_some_and(|x| x.eq_ignore_ascii_case(&v))
                    && (p.len() == v.len() || p[v.len()..].starts_with('\\'))
                {
                    return format!("%{key}%{}", &p[v.len()..]);
                }
            }
        }
        let mut parts: Vec<_> = p.split('\\').collect();
        if parts.len() > 2 && parts[1].eq_ignore_ascii_case("Users") {
            parts[2] = "<USER>"
        }
        parts.join("\\")
    }
}
pub fn date(s: &Snap) -> String {
    s.time
        .trim_start_matches("/Date(")
        .trim_end_matches(")/")
        .parse::<i64>()
        .ok()
        .and_then(chrono::DateTime::from_timestamp_millis)
        .map(|d| {
            d.with_timezone(&chrono::Local)
                .format("%Y-%m-%d %H:%M")
                .to_string()
        })
        .unwrap_or_default()
}
pub fn write_report<'a>(
    mut out: impl Write,
    a: Option<&Snap>,
    b: &Snap,
    rows: impl ExactSizeIterator<Item = &'a Row>,
    mode: usize,
    json_out: bool,
    limit: Option<usize>,
    preview_rows: Option<usize>,
) -> io::Result<()> {
    let privacy = ["full_paths", "masked_profile", "numbered_paths"][mode];
    let mismatch = a.is_some_and(|s| different_access(s, b));
    let free_delta = a.map(|s| b.free as i64 - s.free as i64);
    let matching = rows.len();
    let count = limit.unwrap_or(matching).min(matching);
    let info = |s: &Snap| json!({"elevated":s.elevated,"time":date(s),"entries":s.count,"bytes":s.bytes,"skipped":s.skip,"links":s.links,"free":s.free,"capacity":s.capacity});
    let mut mask = Mask::default();
    let warning = "Logical bytes. Folder totals overlap and may reflect partial scans. Skipped paths and links are excluded.";
    if json_out {
        let header = json!({"privacy":privacy,"matchingEntries":matching,"exportedEntries":count,"freeSpaceDeltaBytes":free_delta,"differentAccess":a.and_then(|s|s.elevated.zip(b.elevated)).map(|_|mismatch),"before":a.map(info),"after":info(b),"limit":limit,"warning":warning});
        out.write_all(b"{\n")?;
        for (key, value) in header.as_object().unwrap() {
            writeln!(out, "  \"{key}\": {value},")?;
        }
        out.write_all(b"  \"rows\": [")?;
    } else {
        let mut md = format!("# DiskDiff\n\n{warning}\n\n");
        md += &format!("Privacy: {privacy}\n\n");
        if mismatch {
            md += "**Different access levels. Visibility changes can affect folder sizes.**\n\n";
        }
        if let Some(d) = free_delta {
            md += &format!("Free space change: {d:+} bytes\n\n");
        }
        for s in a.into_iter().chain([b]) {
            md += &format!(
                "- {} | {} | Free {} | Skipped {} | Links {} | Access {}\n",
                date(s),
                size(s.bytes),
                size(s.free),
                s.skip,
                s.links,
                match s.elevated {
                    Some(true) => "administrator",
                    Some(false) => "limited",
                    None => "unknown",
                }
            );
        }
        md += &format!("\nExported {count} of {matching} entries.\n");
        if let Some(n) = limit {
            md += &format!("\nLimit {n}\n");
        }
        md += "\n| Path | Type | Status | Before | After | Delta |\n|---|---|---|---:|---:|---:|\n";
        out.write_all(md.as_bytes())?;
    }
    for (index, c) in rows
        .take(preview_rows.unwrap_or(count).min(count))
        .enumerate()
    {
        let p = mask.path(&c.path, mode);
        let rel = c.related.as_ref().map(|r| mask.path(r, mode));
        let kind = if a.is_none() {
            "present"
        } else {
            KINDS[c.kind()]
        };
        let t = if c.dir() { "directory" } else { "file" };
        let before = (a.is_some() && !matches!(c.kind(), 7 | 9)).then(|| c.old());
        let after = (!matches!(c.kind(), 8 | 9)).then(|| c.now());
        let delta = before.zip(after).map(|_| c.delta());
        if json_out {
            if index > 0 {
                out.write_all(b",")?;
            }
            out.write_all(b"\n    ")?;
            serde_json::to_writer(
                &mut out,
                &json!({"path":p,"related":rel,"type":t,"status":kind,"before":before,"after":after,"delta":delta}),
            )?;
        } else {
            let label = if let Some(r) = rel {
                format!("{p} ↔ {r}")
            } else {
                p
            };
            write!(
                out,
                "| {} | {t} | {kind} | {} | {} | {} |\n",
                label
                    .replace('&', "&amp;")
                    .replace('<', "&lt;")
                    .replace('|', "¦")
                    .replace('[', "&#91;"),
                before.map_or("-".into(), |n| n.to_string()),
                after.map_or("-".into(), |n| n.to_string()),
                delta.map_or("-".into(), |n| format!("{n:+}"))
            )?;
        }
    }
    if json_out {
        out.write_all(b"\n  ]\n}\n")?;
    }
    out.flush()
}

#[cfg(test)]
pub fn make<'a>(
    a: Option<&Snap>,
    b: &Snap,
    rows: impl ExactSizeIterator<Item = &'a Row>,
    mode: usize,
    json_out: bool,
    limit: Option<usize>,
) -> String {
    let mut bytes = Vec::new();
    write_report(&mut bytes, a, b, rows, mode, json_out, limit, None).unwrap();
    String::from_utf8(bytes).unwrap()
}

#[test]
fn export_access() {
    let a = Snap {
        free: 90,
        elevated: Some(false),
        ..Default::default()
    };
    let b = Snap {
        free: 80,
        elevated: Some(true),
        ..Default::default()
    };
    let row = Row {
        unavailable: 7,
        b: Some(Item {
            size: 42,
            ..Default::default()
        }),
        ..Default::default()
    };
    let j: serde_json::Value = serde_json::from_str(&make(
        Some(&a),
        &b,
        [&row, &row].into_iter(),
        2,
        true,
        Some(1),
    ))
    .unwrap();
    assert_eq!(j["differentAccess"], true);
    assert_eq!(j["freeSpaceDeltaBytes"], -10);
    assert_eq!(j["exportedEntries"], 1);
    assert_eq!(j["matchingEntries"], 2);
    assert_eq!(j["limit"], 1);
    assert_eq!(j["rows"][0]["status"], "previously_unavailable");
    assert!(j["rows"][0]["delta"].is_null());
    assert!(make(Some(&a), &b, [&row].into_iter(), 1, false, Some(10))
        .contains("Different access levels"));
}

#[test]
fn unlimited_exports_past_last_preset() {
    let snap = Snap::default();
    let row = Row {
        b: Some(Item::default()),
        path: r#"C:\dir\a"b"#.into(),
        ..Default::default()
    };
    let rows = vec![&row; 50_001];
    let json = make(None, &snap, rows.iter().copied(), 0, true, None);
    let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(parsed["limit"], serde_json::Value::Null);
    assert_eq!(parsed["matchingEntries"], 50001);
    assert_eq!(parsed["exportedEntries"], 50001);
    assert_eq!(parsed["rows"].as_array().unwrap().len(), 50001);
    assert_eq!(parsed["rows"][50000]["path"], row.path);
    let md = make(None, &snap, rows.iter().copied(), 0, false, None);
    assert_eq!(md.matches("| present |").count(), 50001);
    assert!(md.contains("Exported 50001 of 50001 entries."));
    assert!(!md.contains("Limit "));
    let empty = make(None, &snap, std::iter::empty(), 0, true, None);
    let parsed: serde_json::Value = serde_json::from_str(&empty).unwrap();
    assert_eq!(parsed["rows"], json!([]));
}
