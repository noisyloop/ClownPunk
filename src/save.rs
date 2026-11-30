//! A tiny plain-text save file: best score and lifetime stats.
//!
//! Lives in `$CLOWNPUNK_SAVE` if set, else `$XDG_DATA_HOME/clownpunk/save.txt`,
//! `~/.local/share/clownpunk/save.txt` or `%APPDATA%\clownpunk\save.txt`.
//! One `key=value` per line. Missing or broken files just mean "no save".
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Save {
    pub high_score: u32,
    pub best_combo: u32,
    pub total_saucers: u32,
    pub runs: u32,
}

fn path() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("CLOWNPUNK_SAVE") {
        return Some(PathBuf::from(p));
    }
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("APPDATA").map(PathBuf::from))
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local").join("share")))?;
    Some(base.join("clownpunk").join("save.txt"))
}

pub fn parse(text: &str) -> Save {
    let mut s = Save::default();
    for line in text.lines() {
        let Some((k, v)) = line.split_once('=') else { continue };
        let Ok(v) = v.trim().parse::<u32>() else { continue };
        match k.trim() {
            "high_score" => s.high_score = v,
            "best_combo" => s.best_combo = v,
            "total_saucers" => s.total_saucers = v,
            "runs" => s.runs = v,
            _ => {}
        }
    }
    s
}

pub fn render(s: &Save) -> String {
    format!("high_score={}\nbest_combo={}\ntotal_saucers={}\nruns={}\n", s.high_score, s.best_combo, s.total_saucers, s.runs)
}

pub fn load() -> Save {
    #[cfg(test)]
    if std::env::var_os("CLOWNPUNK_SAVE").is_none() {
        return Save::default(); // tests never touch the real save
    }
    path().and_then(|p| std::fs::read_to_string(p).ok()).map(|t| parse(&t)).unwrap_or_default()
}

pub fn store(s: &Save) {
    #[cfg(test)]
    if std::env::var_os("CLOWNPUNK_SAVE").is_none() {
        return;
    }
    let Some(p) = path() else { return };
    if let Some(dir) = p.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(p, render(s));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_and_ignores_garbage() {
        let s = Save { high_score: 1234, best_combo: 5, total_saucers: 77, runs: 3 };
        assert_eq!(parse(&render(&s)), s);
        assert_eq!(parse("nonsense\nhigh_score=abc\nruns=2\n"), Save { runs: 2, ..Default::default() });
    }
}
