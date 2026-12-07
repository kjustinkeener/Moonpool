//! Start at login. Windows: the HKCU Run key. Linux: an XDG autostart `.desktop` file.
//! Release builds only, so a dev build never registers its debug exe. The command is rewritten
//! from `current_exe()` every time it is enabled, so a moved or updated exe fixes itself.
//! Each copy (installed, each portable folder) has its own entry, named by `instance::suffix`.

/// Launched from login with this flag, the hub starts in the tray with no window.
pub const HIDDEN_FLAG: &str = "--hidden";

fn entry_name() -> String {
    format!("Moonpool{}", crate::instance::suffix())
}

/// Make the login entry match `enabled`.
pub fn sync(enabled: bool) -> Result<(), String> {
    if cfg!(debug_assertions) {
        return Ok(());
    }
    imp::sync(&entry_name(), enabled)
}

#[cfg(windows)]
mod imp {
    use super::HIDDEN_FLAG;
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};

    const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

    pub fn sync(name: &str, enabled: bool) -> Result<(), String> {
        let (key, _) = RegKey::predef(HKEY_CURRENT_USER)
            .create_subkey(RUN_KEY)
            .map_err(|e| e.to_string())?;
        if enabled {
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            key.set_value(name, &format!("\"{}\" {HIDDEN_FLAG}", exe.display()))
                .map_err(|e| e.to_string())
        } else {
            match key.delete_value(name) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
                _ => Ok(()),
            }
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::HIDDEN_FLAG;
    use std::path::PathBuf;

    fn file(name: &str) -> Result<PathBuf, String> {
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
            .ok_or("no config folder")?;
        Ok(base.join("autostart").join(format!("{name}.desktop")))
    }

    pub fn sync(name: &str, enabled: bool) -> Result<(), String> {
        let path = file(name)?;
        if enabled {
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            std::fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
            let body = format!(
                "[Desktop Entry]\nType=Application\nName={name}\nExec=\"{}\" {HIDDEN_FLAG}\n",
                exe.display()
            );
            std::fs::write(&path, body).map_err(|e| e.to_string())
        } else {
            match std::fs::remove_file(&path) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
                _ => Ok(()),
            }
        }
    }
}
