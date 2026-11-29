//! Runtime localization (`ru`, `uk`, `en`) shared across the backend, tray menu,
//! CLI diagnostics, and persisted user preference.
use crate::error::AppError;
use serde::{Deserialize, Serialize};
use std::{
    fs::OpenOptions,
    io::Write,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU8, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

const LANGUAGE_FILE: &str = "language.json";
const MAX_LANGUAGE_BYTES: usize = 512;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    Ru,
    Uk,
    #[default]
    En,
}

impl Lang {
    pub const fn as_code(self) -> &'static str {
        match self {
            Self::Ru => "ru",
            Self::Uk => "uk",
            Self::En => "en",
        }
    }

    const fn to_u8(self) -> u8 {
        match self {
            Self::Ru => 0,
            Self::Uk => 1,
            Self::En => 2,
        }
    }

    const fn from_u8(value: u8) -> Self {
        match value {
            0 => Self::Ru,
            1 => Self::Uk,
            _ => Self::En,
        }
    }
}

static ACTIVE_LANG: AtomicU8 = AtomicU8::new(Lang::En.to_u8());

/// Normalizes a BCP-47/POSIX locale tag into a supported UI language (`ru-UA` -> `ru`,
/// `uk-UA` -> `uk`, `en-US` -> `en`). Unknown non-empty tags fall back to `En`.
pub fn normalize_locale(tag: &str) -> Option<Lang> {
    let trimmed = tag.trim();
    if trimmed.is_empty() {
        return None;
    }
    let primary = trimmed
        .split(['-', '_', '.', '@'])
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    Some(match primary.as_str() {
        "uk" | "ukr" => Lang::Uk,
        "ru" | "rus" => Lang::Ru,
        _ => Lang::En,
    })
}

/// Parses an explicit language setting strictly (`ru` | `uk` | `en`).
pub fn parse_strict(value: &str) -> Result<Lang, AppError> {
    match value.trim().to_ascii_lowercase().as_str() {
        "ru" => Ok(Lang::Ru),
        "uk" => Ok(Lang::Uk),
        "en" => Ok(Lang::En),
        _ => Err(AppError::new(
            "invalid_language",
            pick(
                "Неподдерживаемый язык. Доступны: ru, uk, en.",
                "Непідтримувана мова. Доступні: ru, uk, en.",
                "Unsupported language. Available: ru, uk, en.",
            ),
        )),
    }
}

#[cfg(windows)]
fn detect_windows_language() -> Option<Lang> {
    const LANG_RUSSIAN: u16 = 0x19;
    const LANG_UKRAINIAN: u16 = 0x22;

    unsafe extern "system" {
        fn GetUserDefaultUILanguage() -> u16;
        fn GetUserDefaultLocaleName(lp_locale_name: *mut u16, cch_locale_name: i32) -> i32;
    }

    // Check Windows UI display language first so `uk-UA`, `ru-RU`, and `ru-UA`
    // Windows installs map to Ukrainian/Russian, while English Windows keeps English.
    let ui_lang = unsafe { GetUserDefaultUILanguage() };
    if ui_lang != 0 {
        return Some(match ui_lang & 0x03ff {
            LANG_UKRAINIAN => Lang::Uk,
            LANG_RUSSIAN => Lang::Ru,
            _ => Lang::En,
        });
    }

    let mut buffer = [0u16; 85];
    let len = unsafe { GetUserDefaultLocaleName(buffer.as_mut_ptr(), buffer.len() as i32) };
    if len > 1 {
        let name = String::from_utf16_lossy(&buffer[..(len as usize).saturating_sub(1)]);
        return normalize_locale(&name);
    }
    None
}

#[cfg(not(windows))]
fn detect_windows_language() -> Option<Lang> {
    None
}

pub fn detect_os_language() -> Lang {
    if let Ok(value) = std::env::var("IRESIGN_LANG")
        && let Some(lang) = normalize_locale(&value)
    {
        return lang;
    }
    if let Some(lang) = detect_windows_language() {
        return lang;
    }
    for var in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(value) = std::env::var(var)
            && let Some(lang) = normalize_locale(&value)
        {
            return lang;
        }
    }
    Lang::En
}

#[derive(Deserialize, Serialize)]
struct StoredLanguage {
    schema: u8,
    lang: Lang,
}

pub fn language_path(directory: &Path) -> PathBuf {
    directory.join(LANGUAGE_FILE)
}

pub fn load_saved(directory: &Path) -> Option<Lang> {
    let path = language_path(directory);
    let meta = std::fs::symlink_metadata(&path).ok()?;
    if !meta.is_file() || meta.file_type().is_symlink() || meta.len() > MAX_LANGUAGE_BYTES as u64 {
        return None;
    }
    let bytes = std::fs::read(&path).ok()?;
    let parsed: StoredLanguage = serde_json::from_slice(&bytes).ok()?;
    (parsed.schema == 1).then_some(parsed.lang)
}

pub fn save(directory: &Path, lang: Lang) -> Result<(), AppError> {
    let error = || {
        AppError::new(
            "language_save",
            pick(
                "Не удалось сохранить выбранный язык.",
                "Не вдалося зберегти вибрану мову.",
                "Could not save the selected language.",
            ),
        )
    };
    std::fs::create_dir_all(directory).map_err(|_| error())?;
    let meta = std::fs::symlink_metadata(directory).map_err(|_| error())?;
    if !meta.is_dir() || meta.file_type().is_symlink() {
        return Err(error());
    }
    let payload = StoredLanguage { schema: 1, lang };
    let bytes = serde_json::to_vec_pretty(&payload).map_err(|_| error())?;
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|value| value.as_nanos())
        .unwrap_or(0);
    let temporary = directory.join(format!(".language-{}-{stamp}.tmp", std::process::id()));
    let write_result = (|| {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)
            .map_err(|_| error())?;
        file.write_all(&bytes).map_err(|_| error())?;
        file.sync_all().map_err(|_| error())?;
        drop(file);
        std::fs::rename(&temporary, language_path(directory)).map_err(|_| error())
    })();
    if write_result.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    write_result
}

/// Initializes the active runtime language from `IRESIGN_LANG`, CLI flag, saved
/// user preference in `directory`, or the OS UI language.
pub fn init(directory: Option<&Path>, cli_override: Option<&str>) -> Lang {
    let resolved = if let Some(flag) = cli_override {
        normalize_locale(flag).unwrap_or_else(detect_os_language)
    } else if let Ok(env) = std::env::var("IRESIGN_LANG") {
        normalize_locale(&env).unwrap_or_else(detect_os_language)
    } else if let Some(dir) = directory
        && let Some(saved) = load_saved(dir)
    {
        saved
    } else {
        detect_os_language()
    };
    set_current(resolved);
    resolved
}

pub fn current() -> Lang {
    Lang::from_u8(ACTIVE_LANG.load(Ordering::Relaxed))
}

pub fn set_current(lang: Lang) {
    ACTIVE_LANG.store(lang.to_u8(), Ordering::Relaxed);
}

#[inline]
pub fn pick(ru: &'static str, uk: &'static str, en: &'static str) -> &'static str {
    pick_for(current(), ru, uk, en)
}

#[inline]
pub const fn pick_for(
    lang: Lang,
    ru: &'static str,
    uk: &'static str,
    en: &'static str,
) -> &'static str {
    match lang {
        Lang::Ru => ru,
        Lang::Uk => uk,
        Lang::En => en,
    }
}

pub fn tray_labels(lang: Lang) -> (&'static str, &'static str, &'static str) {
    (
        pick_for(lang, "Открыть iReSign", "Відкрити iReSign", "Open iReSign"),
        pick_for(
            lang,
            "Проверить продления сейчас",
            "Перевірити продовження зараз",
            "Check renewals now",
        ),
        pick_for(lang, "Выход", "Вихід", "Quit"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicU64;

    static SEQ: AtomicU64 = AtomicU64::new(0);

    #[test]
    fn normalize_locale_covers_ru_ua_uk_and_fallbacks() {
        assert_eq!(normalize_locale(""), None);
        assert_eq!(normalize_locale("   "), None);
        assert_eq!(normalize_locale("ru"), Some(Lang::Ru));
        assert_eq!(normalize_locale("ru-RU"), Some(Lang::Ru));
        assert_eq!(normalize_locale("ru-UA"), Some(Lang::Ru));
        assert_eq!(normalize_locale("ru_UA.UTF-8"), Some(Lang::Ru));
        assert_eq!(normalize_locale("uk"), Some(Lang::Uk));
        assert_eq!(normalize_locale("uk-UA"), Some(Lang::Uk));
        assert_eq!(normalize_locale("en-US"), Some(Lang::En));
        assert_eq!(normalize_locale("de-DE"), Some(Lang::En));
    }

    #[test]
    fn language_file_roundtrip_and_strict_parsing() {
        let dir = std::env::temp_dir().join(format!(
            "iresign-i18n-test-{}-{}",
            std::process::id(),
            SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(load_saved(&dir), None);

        save(&dir, Lang::Uk).unwrap();
        assert_eq!(load_saved(&dir), Some(Lang::Uk));
        save(&dir, Lang::En).unwrap();
        assert_eq!(load_saved(&dir), Some(Lang::En));

        assert_eq!(parse_strict("ru").unwrap(), Lang::Ru);
        assert_eq!(parse_strict("uk").unwrap(), Lang::Uk);
        assert_eq!(parse_strict("en").unwrap(), Lang::En);
        assert_eq!(parse_strict("fr").unwrap_err().code, "invalid_language");

        let (open, check, quit) = tray_labels(Lang::Uk);
        assert!(!open.is_empty() && !check.is_empty() && !quit.is_empty());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
