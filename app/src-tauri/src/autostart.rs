//! Optional per-user Windows autostart entry. Unpackaged installs use
//! `HKCU\...\Run`, while Microsoft Store (MSIX) builds use the packaged
//! `StartupTask` declared in `AppxManifest.xml`.
use crate::{error::AppError, i18n};
use std::path::Path;

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const VALUE_NAME: &str = "iReSign";
pub const STARTUP_TASK_ID: &str = "iReSignAutostart";

fn autostart_error() -> AppError {
    AppError::new(
        "autostart",
        i18n::pick(
            "Не удалось изменить автозапуск Windows. Проверьте права текущего пользователя.",
            "Не вдалося змінити автозапуск Windows. Перевірте права поточного користувача.",
            "Could not change Windows autostart. Check current user permissions.",
        ),
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StartupOutcome {
    Enabled,
    Disabled,
    DisabledByUser,
    DisabledByPolicy,
}

fn startup_disabled_by_user_error() -> AppError {
    AppError::new(
        "autostart_disabled_by_user",
        i18n::pick(
            "Автозапуск отключён в параметрах Windows. Включите iReSign в разделе «Параметры → Приложения → Автозагрузка».",
            "Автозапуск вимкнено в параметрах Windows. Увімкніть iReSign у розділі «Параметри → Програми → Автозавантаження».",
            "Startup is turned off in Windows Settings. Enable iReSign under Settings → Apps → Startup.",
        ),
    )
}

fn startup_disabled_by_policy_error() -> AppError {
    AppError::new(
        "autostart_disabled_by_policy",
        i18n::pick(
            "Автозапуск запрещён политикой Windows или администратором этого ПК.",
            "Автозапуск заборонено політикою Windows або адміністратором цього ПК.",
            "Startup is blocked by Windows policy or your PC administrator.",
        ),
    )
}

fn classify_startup_state(raw_state: i32) -> StartupOutcome {
    match raw_state {
        2 | 4 => StartupOutcome::Enabled,
        1 => StartupOutcome::DisabledByUser,
        3 => StartupOutcome::DisabledByPolicy,
        _ => StartupOutcome::Disabled,
    }
}

pub fn command_for(executable: &Path) -> String {
    format!("\"{}\" --autostart", executable.display())
}

pub fn launched_by_autostart(args: &[String]) -> bool {
    args.iter().any(|value| value == "--autostart")
}

#[cfg(windows)]
pub fn is_packaged() -> bool {
    use windows::Win32::{
        Foundation::ERROR_INSUFFICIENT_BUFFER,
        Storage::Packaging::Appx::GetCurrentPackageFamilyName,
    };
    let mut length = 0u32;
    let status = unsafe { GetCurrentPackageFamilyName(&mut length, None) };
    status == ERROR_INSUFFICIENT_BUFFER
}

#[cfg(not(windows))]
pub fn is_packaged() -> bool {
    false
}

#[cfg(windows)]
fn with_packaged_task<T, F>(f: F) -> Result<T, AppError>
where
    F: FnOnce(&windows::ApplicationModel::StartupTask) -> windows::core::Result<T> + Send,
    T: Send,
{
    use windows::{
        ApplicationModel::StartupTask,
        Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize},
        core::HSTRING,
    };

    struct RoGuard(bool);
    impl Drop for RoGuard {
        fn drop(&mut self) {
            if self.0 {
                unsafe { RoUninitialize() };
            }
        }
    }

    std::thread::scope(|scope| {
        scope
            .spawn(|| {
                let initialized = unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.is_ok();
                let _guard = RoGuard(initialized);
                let task = StartupTask::GetAsync(&HSTRING::from(STARTUP_TASK_ID))?.join()?;
                f(&task)
            })
            .join()
            .map_err(|_| autostart_error())?
            .map_err(|_| autostart_error())
    })
}

#[cfg(windows)]
fn registry_enabled() -> Result<bool, AppError> {
    use std::io::ErrorKind;
    use winreg::{RegKey, enums::HKEY_CURRENT_USER};
    let run = match RegKey::predef(HKEY_CURRENT_USER).open_subkey(RUN_KEY) {
        Ok(key) => key,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(false),
        Err(_) => return Err(autostart_error()),
    };
    match run.get_value::<String, _>(VALUE_NAME) {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
        Err(_) => Err(autostart_error()),
    }
}

#[cfg(windows)]
fn registry_set(enabled: bool) -> Result<(), AppError> {
    use std::io::ErrorKind;
    use winreg::{RegKey, enums::HKEY_CURRENT_USER};
    let (run, _) = RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey(RUN_KEY)
        .map_err(|_| autostart_error())?;
    if enabled {
        let executable = std::env::current_exe().map_err(|_| autostart_error())?;
        run.set_value(VALUE_NAME, &command_for(&executable))
            .map_err(|_| autostart_error())?;
    } else {
        match run.delete_value(VALUE_NAME) {
            Ok(()) => {}
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(_) => return Err(autostart_error()),
        }
    }
    Ok(())
}

#[cfg(windows)]
pub fn enabled() -> Result<bool, AppError> {
    if is_packaged() {
        let state = with_packaged_task(|task| task.State())?;
        return Ok(classify_startup_state(state.0) == StartupOutcome::Enabled);
    }
    registry_enabled()
}

#[cfg(windows)]
pub fn set(enabled: bool) -> Result<(), AppError> {
    if is_packaged() {
        let outcome = with_packaged_task(|task| {
            if enabled {
                let state = task.RequestEnableAsync()?.join()?;
                Ok(classify_startup_state(state.0))
            } else {
                let current = task.State()?;
                if current == windows::ApplicationModel::StartupTaskState::EnabledByPolicy {
                    return Ok(StartupOutcome::DisabledByPolicy);
                }
                task.Disable()?;
                Ok(StartupOutcome::Disabled)
            }
        })?;
        return match outcome {
            StartupOutcome::Enabled | StartupOutcome::Disabled => Ok(()),
            StartupOutcome::DisabledByUser => Err(startup_disabled_by_user_error()),
            StartupOutcome::DisabledByPolicy => Err(startup_disabled_by_policy_error()),
        };
    }
    registry_set(enabled)
}

#[cfg(not(windows))]
pub fn enabled() -> Result<bool, AppError> {
    Ok(false)
}

#[cfg(not(windows))]
pub fn set(_enabled: bool) -> Result<(), AppError> {
    Err(autostart_error())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_quotes_executable_and_marks_background_launch() {
        assert_eq!(
            command_for(Path::new(r"C:\Program Files\iReSign\iReSign.exe")),
            r#""C:\Program Files\iReSign\iReSign.exe" --autostart"#
        );
        assert!(launched_by_autostart(&[
            "iReSign.exe".into(),
            "--autostart".into()
        ]));
        assert!(!launched_by_autostart(&["iReSign.exe".into()]));
    }

    #[test]
    fn startup_task_state_maps_enabled_and_blocked_outcomes() {
        assert_eq!(classify_startup_state(0), StartupOutcome::Disabled);
        assert_eq!(classify_startup_state(1), StartupOutcome::DisabledByUser);
        assert_eq!(classify_startup_state(2), StartupOutcome::Enabled);
        assert_eq!(classify_startup_state(3), StartupOutcome::DisabledByPolicy);
        assert_eq!(classify_startup_state(4), StartupOutcome::Enabled);
        assert!(!is_packaged());
    }
}
