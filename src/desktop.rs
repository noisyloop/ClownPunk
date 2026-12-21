//! Linux: gives the game its icon in the dock, taskbar and applications menu.
//!
//! A Linux executable can't carry an icon, so desktops look one up through a
//! `.desktop` file whose `StartupWMClass` matches the window. The game writes that
//! file and the icon itself at startup, so the download stays one plain executable.
//! Set `CLOWNPUNK_NO_SHORTCUT=1` to turn this off. Failures are ignored: the
//! game must always run.
use std::path::Path;

/// The window's WM_CLASS, and the name of the `.desktop` and icon files.
pub const APP_ID: &str = "clownpunk";
const ICON: &[u8] = include_bytes!("../docs/clown.png");

pub fn register() {
    // Not from tests, the headless smoke test, or when opted out.
    let off = |k: &str| std::env::var_os(k).is_some();
    if !cfg!(target_os = "linux") || cfg!(test) || off("CLOWN_AUTOSHOT") || off("CLOWNPUNK_NO_SHORTCUT") {
        return;
    }
    if let (Some(data), Ok(exe)) = (crate::save::data_dir(), std::env::current_exe()) {
        let _ = register_in(&data, &exe);
    }
}

fn register_in(data: &Path, exe: &Path) -> std::io::Result<()> {
    // Characters that need escaping in a .desktop file: not worth a broken launcher.
    let plain = |p: &Path| {
        p.to_str().filter(|s| !s.contains(['"', '\\', '`', '$', '%']) && !s.contains(char::is_control)).map(str::to_owned)
    };
    let icon = data.join("icons/hicolor/256x256/apps").join(format!("{APP_ID}.png"));
    let (Some(exe), Some(icon_str)) = (plain(exe), plain(&icon)) else { return Ok(()) };

    if std::fs::read(&icon).ok().as_deref() != Some(ICON) {
        std::fs::create_dir_all(icon.parent().unwrap_or(data))?;
        std::fs::write(&icon, ICON)?;
    }

    let exec = format!("Exec=\"{exe}\"");
    let class = format!("StartupWMClass={APP_ID}");
    let apps = data.join("applications");
    let entry = apps.join(format!("{APP_ID}.desktop"));
    // Leave a working entry alone (the player may have edited it); rewrite it if the game moved.
    let old = std::fs::read_to_string(&entry).unwrap_or_default();
    if old.lines().any(|l| l == exec) && old.lines().any(|l| l == class) {
        return Ok(());
    }
    std::fs::create_dir_all(&apps)?;
    std::fs::write(
        &entry,
        format!(
            "[Desktop Entry]\nType=Application\nName=ClownPunk\nComment=Skate, shoot, squash.\n\
             {exec}\nIcon={icon_str}\nTerminal=false\nCategories=Game;\n{class}\n"
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_the_entry_keeps_edits_and_follows_the_game() {
        let dir = std::env::temp_dir().join(format!("clownpunk-desktop-test-{}", std::process::id()));
        let entry = dir.join("applications/clownpunk.desktop");
        let read = || std::fs::read_to_string(&entry).unwrap();

        register_in(&dir, Path::new("/games/my dir/clownpunk")).unwrap();
        assert!(read().contains("Exec=\"/games/my dir/clownpunk\"\n"));
        assert_eq!(std::fs::read(dir.join("icons/hicolor/256x256/apps/clownpunk.png")).unwrap(), ICON);

        std::fs::write(&entry, read() + "# edited\n").unwrap();
        register_in(&dir, Path::new("/games/my dir/clownpunk")).unwrap();
        assert!(read().contains("# edited"), "a working entry is left alone");

        register_in(&dir, Path::new("/new/clownpunk")).unwrap();
        assert!(read().contains("Exec=\"/new/clownpunk\"\n"), "a moved game updates the entry");

        register_in(&dir, Path::new("/we$ird/clownpunk")).unwrap();
        assert!(!read().contains("we$ird"), "paths that need escaping are skipped");
        let _ = std::fs::remove_dir_all(dir);
    }
}
