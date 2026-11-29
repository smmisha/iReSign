use crate::i18n::{self, Lang, pick_for};
use rootcause::Report;
use serde::Serialize;

// Only fixed text and Apple numeric auth codes cross IPC. Dependency reports may
// contain account or device data and are never exported.
#[derive(Debug, Clone, Serialize)]
pub struct AppError {
    pub code: &'static str,
    pub message: String,
}

impl AppError {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }

    pub fn busy() -> Self {
        Self::new(
            "busy",
            i18n::pick(
                "Дождитесь завершения текущей операции.",
                "Дочекайтеся завершення поточної операції.",
                "Wait for the current operation to finish.",
            ),
        )
    }

    pub fn storage() -> Self {
        Self::new(
            "protected_storage",
            i18n::pick(
                "Защищённое хранилище Windows недоступно. Операция остановлена.",
                "Захищене сховище Windows недоступне. Операцію зупинено.",
                "Windows Protected Storage is unavailable. Operation stopped.",
            ),
        )
    }

    pub fn is_session_invalid(&self) -> bool {
        matches!(
            self.code,
            "not_logged_in"
                | "session_expired"
                | "apple_auth"
                | "account_locked"
                | "session_restore"
                | "session_corrupt"
        )
    }

    pub fn is_install_gate_block(&self) -> bool {
        matches!(
            self.code,
            "install_unconfirmed"
                | "install_timeout_unknown"
                | "install_reconciliation_required"
                | "operation_journal"
                | "install_effect_active"
        )
    }
}

impl AppError {
    pub(crate) fn from_report_for(lang: Lang, report: &Report) -> Self {
        // Inspect error categories internally; never export the raw report.
        for cause in report.iter_reports() {
            let context = cause.format_current_context().to_string();
            if matches!(
                context.trim(),
                "Authentication canceled"
                    | "No 2FA code provided, aborting"
                    | "No 2FA method selected, aborting"
            ) {
                return Self::new(
                    "login_canceled",
                    pick_for(
                        lang,
                        "Вход отменён пользователем.",
                        "Вхід скасовано користувачем.",
                        "Sign-in canceled by user.",
                    ),
                );
            }
            if cause.downcast_current_context::<keyring::Error>().is_some() {
                return Self::new(
                    "protected_storage",
                    pick_for(
                        lang,
                        "Защищённое хранилище Windows недоступно. Операция остановлена.",
                        "Захищене сховище Windows недоступне. Операцію зупинено.",
                        "Windows Protected Storage is unavailable. Operation stopped.",
                    ),
                );
            }
            if let Some(error) = cause.downcast_current_context::<isideload::SideloadError>() {
                use idevice::IdeviceError;
                use isideload::SideloadError;
                let diag = diagnostic_for(lang, report);
                return match error {
                    SideloadError::AuthWithMessage(-20209, _) => Self::new(
                        "account_locked",
                        format!(
                            "{}{}",
                            pick_for(
                                lang,
                                "Apple заблокировала вход. Проверьте учётную запись на сайте Apple.",
                                "Apple заблокувала вхід. Перевірте обліковий запис на сайті Apple.",
                                "Apple locked sign-in. Check your account on Apple's website.",
                            ),
                            diag
                        ),
                    ),
                    SideloadError::AuthWithMessage(-20101, _) => Self::new(
                        "apple_auth",
                        format!(
                            "{}{}",
                            pick_for(
                                lang,
                                "Apple отклонила Apple ID или пароль (код -20101).",
                                "Apple відхилила Apple ID або пароль (код -20101).",
                                "Apple rejected the Apple ID or password (code -20101).",
                            ),
                            diag
                        ),
                    ),
                    SideloadError::AuthWithMessage(code @ (-80045 | -80044), _) => Self::new(
                        "anisette_rejected",
                        format!(
                            "{}{}",
                            match lang {
                                Lang::Ru => format!(
                                    "Apple отклонила машинные данные Anisette (код {code}). Проверьте режим Anisette."
                                ),
                                Lang::Uk => format!(
                                    "Apple відхилила машинні дані Anisette (код {code}). Перевірте режим Anisette."
                                ),
                                Lang::En => format!(
                                    "Apple rejected Anisette machine data (code {code}). Check Anisette mode."
                                ),
                            },
                            diag
                        ),
                    ),
                    SideloadError::AuthWithMessage(code @ (-80046 | -22410 | -23782), _) => {
                        Self::new(
                            "developer_identity",
                            format!(
                                "{}{}",
                                match lang {
                                    Lang::Ru => format!(
                                        "Apple отклонила запрос токена разработчика (код {code}). Сбросьте состояние Anisette в расширенных настройках и войдите снова."
                                    ),
                                    Lang::Uk => format!(
                                        "Apple відхилила запит токена розробника (код {code}). Скиньте стан Anisette у розширених налаштуваннях та увійдіть знову."
                                    ),
                                    Lang::En => format!(
                                        "Apple rejected the developer token request (code {code}). Reset Anisette state in Advanced settings and sign in again."
                                    ),
                                },
                                diag
                            ),
                        )
                    }
                    SideloadError::AuthWithMessage(-22406, _) => Self::new(
                        "apple_rate_limit",
                        format!(
                            "{}{}",
                            pick_for(
                                lang,
                                "Слишком частые попытки входа в Apple Account (код -22406). Подождите 10–15 минут.",
                                "Занадто часті спроби входу в Apple Account (код -22406). Зачекайте 10–15 хвилин.",
                                "Too many Apple Account sign-in attempts (code -22406). Wait 10–15 minutes.",
                            ),
                            diag
                        ),
                    ),
                    SideloadError::AuthWithMessage(code, _) => Self::new(
                        "apple_auth",
                        format!(
                            "{}{}",
                            match lang {
                                Lang::Ru => format!(
                                    "Apple отклонила вход (код {code}). Проверьте Apple ID, пароль и 2FA."
                                ),
                                Lang::Uk => format!(
                                    "Apple відхилила вхід (код {code}). Перевірте Apple ID, пароль і 2FA."
                                ),
                                Lang::En => format!(
                                    "Apple rejected sign-in (code {code}). Check Apple ID, password, and 2FA."
                                ),
                            },
                            diag
                        ),
                    ),
                    SideloadError::DeveloperError(7460, _) => Self::new(
                        "apple_max_certs",
                        format!(
                            "{}{}",
                            pick_for(
                                lang,
                                "Достигнут лимит сертификатов разработки Apple (код 7460). Отзовите старый сертификат и повторите.",
                                "Досягнуто ліміту сертифікатів розробки Apple (код 7460). Відкличте старий сертифікат і повторіть.",
                                "Apple development certificate limit reached (code 7460). Revoke an old certificate and try again.",
                            ),
                            diag
                        ),
                    ),
                    SideloadError::DeveloperError(code @ (9401 | 9412), _) => Self::new(
                        "apple_app_id_limit",
                        format!(
                            "{}{}",
                            match lang {
                                Lang::Ru => format!(
                                    "Достигнут недельный лимит App ID бесплатного аккаунта Apple (код {code})."
                                ),
                                Lang::Uk => format!(
                                    "Досягнуто тижневого ліміту App ID безкоштовного акаунту Apple (код {code})."
                                ),
                                Lang::En => format!(
                                    "Weekly App ID limit reached for free Apple account (code {code})."
                                ),
                            },
                            diag
                        ),
                    ),
                    SideloadError::DeveloperError(code @ (36607 | 3018), _) => Self::new(
                        "apple_app_limit",
                        format!(
                            "{}{}",
                            match lang {
                                Lang::Ru => format!(
                                    "Достигнут лимит установленных приложений или устройств Apple (код {code})."
                                ),
                                Lang::Uk => format!(
                                    "Досягнуто ліміту встановлених додатків або пристроїв Apple (код {code})."
                                ),
                                Lang::En => format!(
                                    "Apple installed apps or registered devices limit reached (code {code})."
                                ),
                            },
                            diag
                        ),
                    ),
                    SideloadError::DeveloperError(code @ (1100 | 1101 | 2001), _) => Self::new(
                        "session_expired",
                        format!(
                            "{}{}",
                            match lang {
                                Lang::Ru => format!(
                                    "Сессия разработчика Apple истекла (код {code}). Войдите в Apple Account снова."
                                ),
                                Lang::Uk => format!(
                                    "Сесія розробника Apple завершилася (код {code}). Увійдіть в Apple Account знову."
                                ),
                                Lang::En => format!(
                                    "Apple developer session expired (code {code}). Sign in to Apple Account again."
                                ),
                            },
                            diag
                        ),
                    ),
                    SideloadError::DeveloperError(code, _) => Self::new(
                        "apple_developer",
                        format!(
                            "{}{}",
                            match lang {
                                Lang::Ru => format!(
                                    "Apple отклонила операцию с профилем или сертификатом (код {code}). Проверьте лимиты команды."
                                ),
                                Lang::Uk => format!(
                                    "Apple відхилила операцію з профілем або сертифікатом (код {code}). Перевірте ліміти команди."
                                ),
                                Lang::En => format!(
                                    "Apple rejected provisioning profile or certificate operation (code {code}). Check team limits."
                                ),
                            },
                            diag
                        ),
                    ),
                    SideloadError::InvalidBundle(_) => Self::new(
                        "invalid_ipa",
                        format!(
                            "{}{}",
                            pick_for(
                                lang,
                                "Структура IPA не подходит для подписи.",
                                "Структура IPA не підходить для підпису.",
                                "IPA bundle structure is not suitable for signing.",
                            ),
                            diag
                        ),
                    ),
                    SideloadError::IdeviceError(err) => match err {
                        IdeviceError::DeviceLocked => Self::new(
                            "device_locked",
                            format!(
                                "{}{}",
                                pick_for(
                                    lang,
                                    "iPhone заблокирован. Разблокируйте экран и повторите.",
                                    "iPhone заблокований. Розблокуйте екран і повторіть.",
                                    "iPhone is locked. Unlock the screen and try again.",
                                ),
                                diag
                            ),
                        ),
                        IdeviceError::DeveloperModeNotEnabled => Self::new(
                            "developer_mode",
                            format!(
                                "{}{}",
                                pick_for(
                                    lang,
                                    "На iPhone выключен режим разработчика. Включите его в Настройках → Конфиденциальность и безопасность → Режим разработчика.",
                                    "На iPhone вимкнено режим розробника. Увімкніть його в Налаштуваннях → Приватність і безпека → Режим розробника.",
                                    "Developer Mode is off on iPhone. Enable it in Settings → Privacy & Security → Developer Mode.",
                                ),
                                diag
                            ),
                        ),
                        IdeviceError::InvalidHostID
                        | IdeviceError::SessionInactive
                        | IdeviceError::GetProhibited => Self::new(
                            "device_trust",
                            format!(
                                "{}{}",
                                pick_for(
                                    lang,
                                    "iPhone не доверяет этому компьютеру. Разблокируйте iPhone, переподключите USB и нажмите «Доверять».",
                                    "iPhone не довіряє цьому компʼютеру. Розблокуйте iPhone, перепідключіть USB і натисніть «Довіряти».",
                                    "iPhone does not trust this computer. Unlock it, reconnect USB, and tap Trust.",
                                ),
                                diag
                            ),
                        ),
                        IdeviceError::DeviceNotFound => Self::new(
                            "device_absent",
                            format!(
                                "{}{}",
                                pick_for(
                                    lang,
                                    "iPhone отключился во время операции. Проверьте подключение и повторите.",
                                    "iPhone відключився під час операції. Перевірте підключення та повторіть.",
                                    "iPhone disconnected during the operation. Check connection and try again.",
                                ),
                                diag
                            ),
                        ),
                        IdeviceError::Timeout => Self::new(
                            "device_timeout",
                            format!(
                                "{}{}",
                                pick_for(
                                    lang,
                                    "iPhone не ответил вовремя. Проверьте подключение и разблокировку.",
                                    "iPhone не відповів вчасно. Перевірте підключення та розблокування.",
                                    "iPhone did not respond in time. Check connection and unlock state.",
                                ),
                                diag
                            ),
                        ),
                        IdeviceError::ApplicationVerificationFailed(_) => Self::new(
                            "app_verification",
                            format!(
                                "{}{}",
                                pick_for(
                                    lang,
                                    "iPhone отклонил проверку приложения (код 203): проверьте лимит 3 бесплатных приложений, профиль подписи и режим разработчика.",
                                    "iPhone відхилив перевірку додатка (код 203): перевірте ліміт 3 безкоштовних додатків, профіль підпису та режим розробника.",
                                    "iPhone rejected app verification (code 203): check the 3-app free account limit, provisioning profile, and Developer Mode.",
                                ),
                                diag
                            ),
                        ),
                        other => Self::new(
                            "device",
                            format!(
                                "{}{}",
                                match lang {
                                    Lang::Ru => format!(
                                        "Операция с iPhone не выполнена (код {}/{}). Проверьте подключение, разблокировку и доверие компьютеру.",
                                        other.code(),
                                        other.sub_code()
                                    ),
                                    Lang::Uk => format!(
                                        "Операцію з iPhone не виконано (код {}/{}). Перевірте підключення, розблокування та довіру компʼютеру.",
                                        other.code(),
                                        other.sub_code()
                                    ),
                                    Lang::En => format!(
                                        "iPhone operation failed (code {}/{}). Check connection, unlock state, and computer trust.",
                                        other.code(),
                                        other.sub_code()
                                    ),
                                },
                                diag
                            ),
                        ),
                    },
                    _ => Self::new(
                        "signing",
                        format!(
                            "{}{}",
                            pick_for(
                                lang,
                                "Подпись не выполнена. Проверьте сервис Anisette, сеть и лимиты Apple.",
                                "Підпис не виконано. Перевірте сервіс Anisette, мережу та ліміти Apple.",
                                "Signing failed. Check the Anisette service, network, and Apple limits.",
                            ),
                            diag
                        ),
                    ),
                };
            }
        }
        Self::new(
            "operation",
            format!(
                "{}{}",
                pick_for(
                    lang,
                    "Операция не выполнена. Проверьте подключение, сервис Anisette и состояние Apple Account.",
                    "Операцію не виконано. Перевірте підключення, сервіс Anisette та стан Apple Account.",
                    "Operation failed. Check device connection, Anisette service, and Apple Account status.",
                ),
                diagnostic_for(lang, report)
            ),
        )
    }
}

impl From<Report> for AppError {
    fn from(report: Report) -> Self {
        Self::from_report_for(i18n::current(), &report)
    }
}

/// Fixed step names for the fixed context strings the sign-in path attaches.
/// Only these names leave the process; the dependency text itself never does.
const STEPS: &[(&str, &str)] = &[
    ("Failed to fetch URL Bag", "url-bag"),
    ("Failed to parse URL Bag plist", "url-bag"),
    ("Failed to get anisette client info", "anisette"),
    (
        "Failed to request /v3/client_info from anisette server",
        "anisette-client-info",
    ),
    (
        "anisette server returned an error for /v3/client_info",
        "anisette-client-info",
    ),
    ("Failed to get anisette data for login", "anisette"),
    ("Failed to get anisette data for 2FA", "anisette"),
    ("Failed to get anisette headers", "anisette"),
    ("Failed to connect to provisioning socket", "anisette-ws"),
    ("Failed to provision", "anisette-provision"),
    ("Failed to start machine provisioning", "provisioning"),
    ("Failed to finish machine provisioning", "provisioning"),
    ("Failed to synchronize the machine", "resync"),
    ("Anisette resync failed", "resync"),
    ("Failed to log in to Apple ID", "login"),
    ("Failed to send initial login request", "login-init"),
    ("Failed to parse initial login response", "login-init"),
    ("Failed to send resynced init request", "login-init"),
    ("Failed to send proof login request", "login-proof"),
    ("Failed to parse proof login response", "login-proof"),
    ("Failed to get SPD from login response", "login-proof"),
    ("Failed to decrypt SPD from login response", "login-proof"),
    ("Failed to complete trusted device 2FA", "2fa-request"),
    ("Failed to request trusted device 2fa", "2fa-request"),
    ("Trusted device 2FA request failed", "2fa-request"),
    ("Failed to complete SMS 2FA", "2fa-sms-request"),
    ("Failed to request SMS 2FA", "2fa-sms-request"),
    ("SMS 2FA request failed", "2fa-sms-request"),
    ("Failed to verify trusted device 2FA", "2fa-verify"),
    ("Failed to submit trusted device 2fa code", "2fa-verify"),
    ("Trusted device 2FA code submission failed", "2fa-verify"),
    (
        "Failed to parse trusted device response plist",
        "2fa-verify",
    ),
    ("Failed to submit SMS 2FA code", "2fa-sms-verify"),
    ("Failed to build 2FA headers", "2fa-headers"),
    ("Failed to login again", "login-after-2fa"),
    ("Failed to get xcode token from Apple account", "app-token"),
    ("Failed to send app token request", "app-token"),
    ("Failed to get encrypted token", "app-token"),
    ("Failed to decrypt app token", "app-token"),
    ("Failed to send grandslam request", "apple-request"),
    (
        "Received error response from grandslam",
        "apple-http-status",
    ),
    (
        "Failed to parse grandslam response plist",
        "apple-response-format",
    ),
    ("Developer request failed", "developer"),
    ("Failed to parse developer request plist", "developer"),
    ("Failed to retrieve certificate identity", "certificate"),
    ("Failed to modify app bundle", "bundle"),
    ("Failed to sign app", "sign"),
    ("Failed to install app on device", "device-install"),
];

/// Where a dependency failure happened, as fixed step names plus the HTTP
/// status of the failed request. Empty when nothing recognizable is present.
pub(crate) fn diagnostic_for(lang: Lang, report: &Report) -> String {
    let mut steps: Vec<&'static str> = Vec::new();
    let mut status = None;
    for cause in report.iter_reports() {
        let text = cause.format_current_context().to_string();
        if let Some((_, step)) = STEPS.iter().find(|(literal, _)| *literal == text.trim())
            && !steps.contains(step)
        {
            steps.push(step);
        }
        if let Some(error) = cause.downcast_current_context::<reqwest::Error>() {
            status = status.or(error.status().map(|status| status.as_u16()));
        }
    }
    let mut parts = Vec::new();
    if !steps.is_empty() {
        let step_label = pick_for(lang, "этап", "етап", "step");
        parts.push(format!("{step_label} {}", steps.join(" > ")));
    }
    if let Some(status) = status {
        parts.push(format!("HTTP {status}"));
    }
    if parts.is_empty() {
        String::new()
    } else {
        let diag_label = pick_for(lang, "Диагностика", "Діагностика", "Diagnostics");
        format!(" {diag_label}: {}.", parts.join(", "))
    }
}

/// HTTP status of a failed request when Apple's answer is transient and the
/// same request is worth retrying.
pub fn retryable_status(report: &Report) -> Option<u16> {
    report.iter_reports().find_map(|cause| {
        cause
            .downcast_current_context::<reqwest::Error>()
            .and_then(|error| error.status())
            .map(|status| status.as_u16())
            .filter(|status| *status == 429 || (500..=599).contains(status))
    })
}

/// Apple's numeric sign-in status from a dependency report, if it carries one.
pub fn apple_auth_code(report: &Report) -> Option<i64> {
    report.iter_reports().find_map(|cause| {
        match cause.downcast_current_context::<isideload::SideloadError>() {
            Some(isideload::SideloadError::AuthWithMessage(code, _)) => Some(*code),
            _ => None,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use idevice::IdeviceError;
    use isideload::SideloadError;

    #[test]
    fn developer_and_idevice_errors_keep_safe_codes_without_leaking_text() {
        let cert_err = AppError::from(
            rootcause::report!(SideloadError::DeveloperError(
                7460,
                "secret-team-email".into()
            ))
            .into_dynamic(),
        );
        assert_eq!(cert_err.code, "apple_max_certs");
        assert!(cert_err.message.contains("7460"));
        assert!(!cert_err.message.contains("secret-team-email"));
        assert!(!cert_err.is_session_invalid());

        let app_id_err = AppError::from(
            rootcause::report!(SideloadError::DeveloperError(9401, "secret-bundle".into()))
                .into_dynamic(),
        );
        assert_eq!(app_id_err.code, "apple_app_id_limit");
        assert!(app_id_err.message.contains("9401"));
        assert!(!app_id_err.message.contains("secret-bundle"));

        let expired_err = AppError::from(
            rootcause::report!(SideloadError::DeveloperError(1100, "expired".into()))
                .into_dynamic(),
        );
        assert_eq!(expired_err.code, "session_expired");
        assert!(expired_err.is_session_invalid());

        let locked_err = AppError::from(
            rootcause::report!(SideloadError::IdeviceError(IdeviceError::DeviceLocked))
                .into_dynamic(),
        );
        assert_eq!(locked_err.code, "device_locked");
        assert!(!locked_err.is_session_invalid());

        let dev_mode_err = AppError::from(
            rootcause::report!(SideloadError::IdeviceError(
                IdeviceError::DeveloperModeNotEnabled
            ))
            .into_dynamic(),
        );
        assert_eq!(dev_mode_err.code, "developer_mode");

        let verify_err = AppError::from(
            rootcause::report!(SideloadError::IdeviceError(
                IdeviceError::ApplicationVerificationFailed("secret-path-and-udid".into())
            ))
            .into_dynamic(),
        );
        assert_eq!(verify_err.code, "app_verification");
        assert!(!verify_err.message.contains("secret-path-and-udid"));
    }

    #[test]
    fn from_report_for_localizes_messages_and_diagnostics_across_ru_uk_en() {
        let report = rootcause::report!(SideloadError::AuthWithMessage(
            -22406,
            "secret-email".into()
        ))
        .into_dynamic();
        let ru = AppError::from_report_for(Lang::Ru, &report);
        let uk = AppError::from_report_for(Lang::Uk, &report);
        let en = AppError::from_report_for(Lang::En, &report);
        assert_eq!(ru.code, "apple_rate_limit");
        assert!(ru.message.contains("-22406") && ru.message.contains("Подождите"));
        assert!(uk.message.contains("-22406") && uk.message.contains("Зачекайте"));
        assert!(en.message.contains("-22406") && en.message.contains("Wait"));
        for item in [&ru, &uk, &en] {
            assert!(!item.message.contains("secret-email"));
        }
    }
}
