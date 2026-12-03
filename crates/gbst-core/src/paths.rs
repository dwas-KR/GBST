// SPDX-License-Identifier: GPL-3.0-only
use std::fs;
use std::path::{Path, PathBuf};

const COMPANY_DIR: &str = "dwas_kr";
const APP_DIR: &str = "GBST";
const LANGUAGE_FILE: &str = "language.txt";
const ADB_KEY_FILE: &str = "adbkey";
const ADB_PUBLIC_KEY_FILE: &str = "adbkey.pub";

pub fn runtime_root() -> PathBuf {
    if let Ok(current_dir) = std::env::current_dir()
        && current_dir.join("Cargo.toml").is_file() && current_dir.join("crates").is_dir() {
            return current_dir;
        }

    std::env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(|parent| parent.to_path_buf()))
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(std::env::temp_dir)
}

fn local_data_root() -> PathBuf {
    dirs::data_local_dir().unwrap_or_else(runtime_root)
}

fn public_data_root() -> Option<PathBuf> {
    std::env::var_os("PUBLIC")
        .or_else(|| std::env::var_os("ALLUSERSPROFILE"))
        .map(PathBuf::from)
}

pub fn company_root() -> PathBuf {
    public_data_root()
        .unwrap_or_else(local_data_root)
        .join(COMPANY_DIR)
}

pub fn config_root() -> PathBuf {
    company_root().join(APP_DIR)
}

pub fn apk_cache_dir() -> PathBuf {
    config_root().join("apk")
}

fn legacy_apk_cache_dir() -> PathBuf {
    runtime_root().join("apk")
}

pub fn language_config_path() -> PathBuf {
    company_root().join(LANGUAGE_FILE)
}

fn legacy_language_config_path() -> PathBuf {
    config_root().join(LANGUAGE_FILE)
}

pub fn stable_adb_key_path() -> PathBuf {
    stable_adb_key_dir().join(ADB_KEY_FILE)
}

pub fn stable_adb_key_dir() -> PathBuf {
    company_root().join("adb")
}

fn legacy_stable_adb_key_dir() -> PathBuf {
    config_root().join("adb")
}

pub fn lpmbox_adb_key_path() -> PathBuf {
    local_data_root().join("LPMBox").join("adb").join(ADB_KEY_FILE)
}

pub fn apk_download_dir(android_major: u32) -> PathBuf {
    apk_cache_dir().join(format!("Android {android_major}"))
}

pub fn logs_dir() -> PathBuf {
    runtime_root().join("logs")
}

pub fn diagnostic_logs_dir() -> PathBuf {
    config_root().join("logs").join("diagnostics")
}

pub fn log_file_path() -> PathBuf {
    let stamp = chrono::Local::now().format("%Y-%m-%d_%H-%M");
    logs_dir().join(format!("GBST_{stamp}.txt"))
}

pub fn ensure_parent(path: &Path) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    Ok(())
}

fn legacy_company_roots() -> Vec<PathBuf> {
    let local = local_data_root().join(COMPANY_DIR);
    if local == company_root() {
        Vec::new()
    } else {
        vec![local]
    }
}

fn move_file_if_present(source: &Path, target: &Path) -> std::io::Result<()> {
    if !source.is_file() {
        return Ok(());
    }

    ensure_parent(target)?;

    if target.is_file() {
        fs::remove_file(source)?;
        return Ok(());
    }

    match fs::rename(source, target) {
        Ok(()) => Ok(()),
        Err(_) => {
            fs::copy(source, target)?;
            fs::remove_file(source)
        }
    }
}

fn move_directory_contents_if_present(source: &Path, target: &Path) -> std::io::Result<()> {
    if !source.is_dir() {
        return Ok(());
    }

    if !target.exists() && fs::rename(source, target).is_ok() {
        return Ok(());
    }

    fs::create_dir_all(target)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let source_path = entry.path();
        let target_path = target.join(entry.file_name());
        if source_path.is_dir() {
            move_directory_contents_if_present(&source_path, &target_path)?;
        } else {
            move_file_if_present(&source_path, &target_path)?;
        }
    }
    remove_empty_directory(source);
    Ok(())
}

fn remove_empty_directory(path: &Path) {
    if path.is_dir() {
        let _ = fs::remove_dir(path);
    }
}

pub fn migrate_legacy_user_data() -> std::io::Result<()> {
    let current = company_root();
    for legacy in legacy_company_roots() {
        if !legacy.exists() || legacy == current {
            continue;
        }
        move_directory_contents_if_present(&legacy, &current)?;
        remove_empty_directory(&legacy);
    }
    Ok(())
}

fn migrate_legacy_adb_path() -> std::io::Result<()> {
    let legacy_dir = legacy_stable_adb_key_dir();
    let stable_dir = stable_adb_key_dir();
    fs::create_dir_all(&stable_dir)?;

    move_file_if_present(
        &legacy_dir.join(ADB_KEY_FILE),
        &stable_dir.join(ADB_KEY_FILE),
    )?;
    move_file_if_present(
        &legacy_dir.join(ADB_PUBLIC_KEY_FILE),
        &stable_dir.join(ADB_PUBLIC_KEY_FILE),
    )?;

    if legacy_dir.exists() {
        let _ = fs::remove_dir_all(legacy_dir);
    }

    Ok(())
}

fn migrate_legacy_language_path() -> std::io::Result<()> {
    move_file_if_present(&legacy_language_config_path(), &language_config_path())
}

fn migrate_legacy_apk_cache() -> std::io::Result<()> {
    let legacy = legacy_apk_cache_dir();
    let current = apk_cache_dir();
    if !legacy.exists() || legacy == current {
        return Ok(());
    }
    move_directory_contents_if_present(&legacy, &current)?;
    remove_empty_directory(&legacy);
    Ok(())
}

pub fn migrate_legacy_paths() -> std::io::Result<()> {
    fs::create_dir_all(company_root())?;
    fs::create_dir_all(config_root())?;
    migrate_legacy_user_data()?;
    migrate_legacy_adb_path()?;
    migrate_legacy_language_path()?;
    migrate_legacy_apk_cache()?;
    Ok(())
}

pub fn ensure_runtime_directories() -> std::io::Result<()> {
    migrate_legacy_paths()?;
    fs::create_dir_all(apk_cache_dir())?;
    fs::create_dir_all(stable_adb_key_dir())?;
    fs::create_dir_all(logs_dir())?;
    Ok(())
}

pub fn adb_key_path() -> PathBuf {
    stable_adb_key_path()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apk_download_dir_is_rooted_under_public_dwas_kr_gbst() {
        assert_eq!(
            apk_download_dir(13),
            config_root().join("apk").join("Android 13")
        );
    }

    #[test]
    fn public_profile_is_preferred_over_local_appdata_when_available() {
        if public_data_root().is_some() {
            assert!(company_root().ends_with(COMPANY_DIR));
            assert_eq!(
                company_root(),
                public_data_root().unwrap().join(COMPANY_DIR)
            );
        }
    }

    #[test]
    fn legacy_root_lists_localappdata_when_different_from_current() {
        let legacy = local_data_root().join(COMPANY_DIR);
        let legacies = legacy_company_roots();
        if legacy == company_root() {
            assert!(legacies.is_empty());
        } else {
            assert_eq!(legacies, vec![legacy]);
        }
    }
}
