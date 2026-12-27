//! A tiny plain-text save file: banked money, upgrades, best score and lifetime stats.
//!
//! Lives in `$CLOWNPUNK_SAVE` if set, else `$XDG_DATA_HOME/clownpunk/save.txt`
//! or `~/.local/share/clownpunk/save.txt` (`%APPDATA%\clownpunk\save.txt` on Windows).
//! One `key=value` per line. Missing or broken files just mean "no save".
use crate::heist::{Difficulty, STYLES};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Save {
    pub high_score: u32,
    pub best_combo: u32,
    pub total_saucers: u32,
    pub runs: u32,
    /// Loot banked at the finish arch and not spent yet.
    pub money: u32,
    /// Level of each `heist::Upgrade`, in `Upgrade::ALL` order.
    pub upgrades: [u32; 7],
    /// How many of each `heist::Gadget` you carry.
    pub gadgets: [u32; 4],
    /// Which `heist::STYLES` you own (one bit each) and which you wear:
    /// outfit, horn, paint (index + 1, 0 = the plain one).
    pub styles: u32,
    pub worn: [u32; 3],
    pub difficulty: Difficulty,
    /// 1 = the light graphics for slow computers.
    pub low_graphics: u32,
    /// 1 once the starter pack was handed out, and the day of the last gift.
    pub starter: u32,
    pub gift_day: u32,
}

const UPGRADE_KEYS: [&str; 7] = ["up_bag", "up_board", "up_heart", "up_turbo", "up_battery", "up_gun", "up_magnet"];
const GADGET_KEYS: [&str; 4] = ["bananas", "smokes", "decoys", "pies"];
const WORN_KEYS: [&str; 3] = ["outfit", "horn", "paint"];

impl Save {
    pub fn owns(&self, style: usize) -> bool {
        self.styles & (1 << style) != 0
    }
}

fn path() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("CLOWNPUNK_SAVE") {
        return Some(PathBuf::from(p));
    }
    Some(data_dir()?.join("clownpunk").join("save.txt"))
}

/// The per-user data folder (`$XDG_DATA_HOME` or `~/.local/share`; `%APPDATA%` on Windows).
pub fn data_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    let base = std::env::var_os("APPDATA").map(PathBuf::from)?;
    #[cfg(not(windows))]
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local").join("share")))?;
    Some(base)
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
            "money" => s.money = v,
            "styles" => s.styles = v & ((1 << STYLES.len()) - 1),
            "low_graphics" => s.low_graphics = v.min(1),
            "starter" => s.starter = v.min(1),
            "gift_day" => s.gift_day = v,
            "difficulty" => s.difficulty = Difficulty::ALL.into_iter().find(|d| *d as u32 == v).unwrap_or_default(),
            k => {
                // Clamped, so a hand-edited file can't ask for a level that doesn't exist.
                if let Some(i) = UPGRADE_KEYS.iter().position(|u| *u == k) {
                    s.upgrades[i] = v.min(crate::config::UPGRADES[i].1);
                } else if let Some(i) = GADGET_KEYS.iter().position(|u| *u == k) {
                    s.gadgets[i] = v.min(crate::config::GADGET_MAX);
                } else if let Some(i) = WORN_KEYS.iter().position(|u| *u == k) {
                    s.worn[i] = v;
                }
            }
        }
    }
    // Only wear what you own, where it belongs.
    for (slot, w) in s.worn.iter_mut().enumerate() {
        let i = (*w as usize).wrapping_sub(1);
        if STYLES.get(i).is_none_or(|st| st.2 as usize != slot || s.styles & (1 << i) == 0) {
            *w = 0;
        }
    }
    s
}

pub fn render(s: &Save) -> String {
    let mut out = format!("high_score={}\nbest_combo={}\ntotal_saucers={}\nruns={}\nmoney={}\n", s.high_score, s.best_combo, s.total_saucers, s.runs, s.money);
    for (k, v) in UPGRADE_KEYS.iter().zip(s.upgrades) {
        out += &format!("{k}={v}\n");
    }
    for (k, v) in GADGET_KEYS.iter().zip(s.gadgets).chain(WORN_KEYS.iter().zip(s.worn)) {
        out += &format!("{k}={v}\n");
    }
    out += &format!("styles={}\nstarter={}\ngift_day={}\ndifficulty={}\nlow_graphics={}\n", s.styles, s.starter, s.gift_day, s.difficulty as u32, s.low_graphics);
    out
}

pub fn load() -> Save {
    #[cfg(test)]
    if std::env::var_os("CLOWNPUNK_SAVE").is_none() {
        return Save::default(); // tests never touch the real save
    }
    path().map(|p| load_from(&p)).unwrap_or_default()
}

fn load_from(p: &std::path::Path) -> Save {
    use std::io::Read;
    // The save is a few dozen bytes: never read more than a little of whatever is there.
    let mut text = String::new();
    let ok = std::fs::File::open(p).is_ok_and(|f| f.take(4096).read_to_string(&mut text).is_ok());
    if ok {
        parse(&text)
    } else {
        Save::default()
    }
}

pub fn store(s: &Save) {
    #[cfg(test)]
    if std::env::var_os("CLOWNPUNK_SAVE").is_none() {
        return;
    }
    if let Some(p) = path() {
        store_to(&p, s);
    }
}

fn store_to(p: &std::path::Path, s: &Save) {
    if let Some(dir) = p.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    // Write a temporary file and rename it over the old one, so a crash mid-write
    // never leaves a half-written (and therefore wiped) save behind.
    let mut tmp = p.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    if std::fs::write(&tmp, render(s)).is_ok() && std::fs::rename(&tmp, p).is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_and_ignores_garbage() {
        let s = Save { high_score: 1234, best_combo: 5, total_saucers: 77, runs: 3, money: 4200, upgrades: [1, 2, 1, 3, 0, 2, 1], gadgets: [1, 0, 9, 4], styles: 0b1_0000_1001, worn: [1, 4, 9], difficulty: Difficulty::Hard, low_graphics: 1, starter: 1, gift_day: 20_000 };
        assert_eq!(parse(&render(&s)), s);
        assert_eq!(parse("nonsense\nhigh_score=abc\nruns=2\n"), Save { runs: 2, ..Default::default() });
        assert_eq!(parse("outfit=3\nhorn=1\nstyles=1").worn, [0; 3], "not owned, or not a horn");
        assert_eq!(parse("up_heart=999").upgrades[2], crate::config::UPGRADES[2].1, "levels are clamped");
    }

    #[test]
    fn store_replaces_the_file_atomically() {
        let dir = std::env::temp_dir().join(format!("clownpunk-save-test-{}", std::process::id()));
        let file = dir.join("save.txt");
        let s = Save { high_score: 9, best_combo: 2, total_saucers: 4, runs: 1, ..Default::default() };
        store_to(&file, &s);
        store_to(&file, &Save { runs: 2, ..s });
        assert_eq!(load_from(&file), Save { runs: 2, ..s });
        assert!(!dir.join("save.txt.tmp").exists(), "no temp file left behind");
        assert_eq!(load_from(&dir.join("missing.txt")), Save::default());
        let _ = std::fs::remove_dir_all(dir);
    }
}
