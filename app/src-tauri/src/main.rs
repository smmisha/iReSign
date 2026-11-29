#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod anisette;
mod archive;
mod autostart;
mod coreadi;
mod device;
mod error;
mod i18n;
mod ipa;
mod macadi;
mod operation;
mod renewal;
mod session;
mod storage;

use error::AppError;
use isideload::{
    auth::apple_account::{AppleAccount, TwoFactorCallbackParams, TwoFactorCallbackResponse},
    dev::developer_session::{DeveloperSession, DevicesApi},
    sideload::{SideloaderBuilder, builder::MaxCertsBehavior, sideloader::Sideloader},
    util::callbacks::{ExtensionsBehaviorCallbackBox, MaxCertsCallbackBox},
};
use serde::{Deserialize, Serialize};
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use tauri::{
    Emitter, Manager, State, WindowEvent,
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};
use tauri_plugin_dialog::DialogExt;
use tokio::sync::{Mutex as AsyncMutex, oneshot};
use zeroize::Zeroizing;

pub(crate) type Signer = Sideloader<MaxCertsCallbackBox, ExtensionsBehaviorCallbackBox>;
pub(crate) type Challenge = Arc<Mutex<Option<oneshot::Sender<TwoFactorCallbackResponse>>>>;

#[derive(Clone, Copy, PartialEq, Eq)]
enum LoginAttemptOutcome {
    Succeeded,
    Canceled,
    RateLimited,
    Failed,
}

#[derive(Default)]
struct LoginGuard {
    attempts: Vec<std::time::Instant>,
    blocked_until: Option<std::time::Instant>,
}

impl LoginGuard {
    const WINDOW: Duration = Duration::from_secs(600);

    fn prune(&mut self, now: std::time::Instant) {
        self.attempts
            .retain(|at| now.saturating_duration_since(*at) < Self::WINDOW);
    }

    fn remaining_secs(&self, now: std::time::Instant) -> u64 {
        let Some(until) = self.blocked_until else {
            return 0;
        };
        if until <= now {
            return 0;
        }
        let diff = until.duration_since(now);
        let secs = diff.as_secs();
        if diff.subsec_nanos() > 0 {
            secs + 1
        } else {
            secs
        }
    }

    fn check(&mut self, now: std::time::Instant) -> Result<(), u64> {
        self.prune(now);
        let secs = self.remaining_secs(now);
        if secs > 0 { Err(secs) } else { Ok(()) }
    }

    fn record_outcome(&mut self, now: std::time::Instant, outcome: LoginAttemptOutcome) -> u64 {
        self.prune(now);
        let delay = match outcome {
            LoginAttemptOutcome::Canceled => Duration::from_secs(5),
            LoginAttemptOutcome::RateLimited => {
                self.attempts.push(now);
                Duration::from_secs(180)
            }
            LoginAttemptOutcome::Succeeded => {
                self.attempts.push(now);
                Duration::from_secs(15)
            }
            LoginAttemptOutcome::Failed => {
                self.attempts.push(now);
                match self.attempts.len() {
                    0..=2 => Duration::from_secs(15),
                    3 => Duration::from_secs(45),
                    _ => Duration::from_secs(120),
                }
            }
        };
        let next_until = now + delay;
        self.blocked_until = Some(match self.blocked_until {
            Some(existing) if existing > next_until => existing,
            _ => next_until,
        });
        self.remaining_secs(now)
    }
}

pub(crate) struct TrayItems {
    open: MenuItem<tauri::Wry>,
    check: MenuItem<tauri::Wry>,
    quit: MenuItem<tauri::Wry>,
}

pub(crate) struct Runtime {
    pub(crate) busy: AsyncMutex<()>,
    pub(crate) signer: AsyncMutex<Option<Signer>>,
    pub(crate) selected_device: Mutex<Option<String>>,
    pub(crate) selected_ipa: Mutex<Option<Arc<ipa::StagedIpa>>>,
    pub(crate) challenge: Challenge,
    pub(crate) renewal: Mutex<renewal::PlanState>,
    pub(crate) renewal_kick: tokio::sync::Notify,
    pub(crate) session: Mutex<session::SessionView>,
    pub(crate) last_manual_install: Mutex<Option<renewal::ManualInstall>>,
    pub(crate) login_guard: Mutex<LoginGuard>,
    pub(crate) quitting: AtomicBool,
    pub(crate) tray_ready: AtomicBool,
    pub(crate) tray_items: Mutex<Option<TrayItems>>,
}

impl Default for Runtime {
    fn default() -> Self {
        Self {
            busy: AsyncMutex::new(()),
            signer: AsyncMutex::new(None),
            selected_device: Mutex::new(None),
            selected_ipa: Mutex::new(None),
            challenge: Arc::new(Mutex::new(None)),
            renewal: Mutex::new(renewal::PlanState::default()),
            renewal_kick: tokio::sync::Notify::new(),
            session: Mutex::new(session::SessionView::default()),
            last_manual_install: Mutex::new(None),
            login_guard: Mutex::new(LoginGuard::default()),
            quitting: AtomicBool::new(false),
            tray_ready: AtomicBool::new(false),
            tray_items: Mutex::new(None),
        }
    }
}

#[tauri::command]
fn get_language() -> &'static str {
    i18n::current().as_code()
}

#[tauri::command]
fn set_language(
    app: tauri::AppHandle,
    state: State<'_, Runtime>,
    lang: String,
) -> Result<&'static str, AppError> {
    let parsed = i18n::parse_strict(&lang)?;
    let directory = data_directory(&app)?;
    i18n::save(&directory, parsed)?;
    i18n::set_current(parsed);
    if let Ok(items) = state.tray_items.lock()
        && let Some(items) = items.as_ref()
    {
        let (open_text, check_text, quit_text) = i18n::tray_labels(parsed);
        let _ = items.open.set_text(open_text);
        let _ = items.check.set_text(check_text);
        let _ = items.quit.set_text(quit_text);
    }
    renewal::emit(&app, &state);
    let _ = app.emit("language-changed", parsed.as_code());
    Ok(parsed.as_code())
}

#[tauri::command]
fn protected_storage_available() -> bool {
    storage::protected_storage().is_ok()
}

#[tauri::command]
async fn list_devices() -> Result<Vec<device::DeviceInfo>, AppError> {
    device::list().await
}

pub(crate) fn data_directory(_app: &tauri::AppHandle) -> Result<std::path::PathBuf, AppError> {
    // A portable `data` folder next to the executable owns the whole profile:
    // renewal list, staged IPAs, install effects and Anisette identity backups.
    // Without it the per-user LOCALAPPDATA location is used.
    local_data_directory().ok_or_else(|| {
        AppError::new(
            "application_storage",
            i18n::pick(
                "Каталог данных приложения недоступен. Операция остановлена.",
                "Каталог даних додатка недоступний. Операцію зупинено.",
                "Application data directory is unavailable. Operation stopped.",
            ),
        )
    })
}

#[tauri::command]
async fn select_device(state: State<'_, Runtime>, udid: String) -> Result<(), AppError> {
    let _busy = state.busy.try_lock().map_err(|_| AppError::busy())?;
    if !device::list().await?.iter().any(|d| d.udid == udid) {
        return Err(AppError::new(
            "device_absent",
            i18n::pick(
                "Выбранный iPhone отключён. Обновите список устройств.",
                "Вибраний iPhone відключено. Оновіть список пристроїв.",
                "Selected iPhone is disconnected. Refresh the device list.",
            ),
        ));
    }
    *state.selected_device.lock().map_err(|_| AppError::busy())? = Some(udid);
    Ok(())
}

#[tauri::command]
async fn choose_ipa(
    app: tauri::AppHandle,
    state: State<'_, Runtime>,
) -> Result<Option<ipa::IpaInfo>, AppError> {
    let _busy = state.busy.try_lock().map_err(|_| AppError::busy())?;
    let staging = data_directory(&app)?.join("ipa-staging");
    let filter_name = i18n::pick("Приложение iPhone", "Додаток iPhone", "iPhone application");
    let path = tauri::async_runtime::spawn_blocking(move || {
        app.dialog()
            .file()
            .add_filter(filter_name, &["ipa"])
            .blocking_pick_file()
    })
    .await
    .map_err(|_| {
        AppError::new(
            "file_dialog",
            i18n::pick(
                "Не удалось открыть окно выбора IPA.",
                "Не вдалося відкрити вікно вибору IPA.",
                "Could not open the IPA file picker.",
            ),
        )
    })?;
    let Some(path) = path else {
        return Ok(None);
    };
    let path = path.into_path().map_err(|_| {
        AppError::new(
            "ipa_path",
            i18n::pick(
                "Выберите локальный IPA-файл.",
                "Виберіть локальний IPA-файл.",
                "Select a local IPA file.",
            ),
        )
    })?;
    let staged = tauri::async_runtime::spawn_blocking(move || ipa::stage(path, &staging))
        .await
        .map_err(|_| {
            AppError::new(
                "invalid_ipa",
                i18n::pick(
                    "Не удалось прочитать IPA.",
                    "Не вдалося прочитати IPA.",
                    "Could not read the IPA.",
                ),
            )
        })??;
    let info = staged.info().clone();
    *state.selected_ipa.lock().map_err(|_| AppError::busy())? = Some(Arc::new(staged));
    Ok(Some(info))
}

fn anisette_url(value: &str) -> Result<String, AppError> {
    crate::anisette::validate_url(value)
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct TwoFactorPhone {
    id: u32,
    label: String,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct TwoFactorPrompt {
    mode: &'static str,
    numbers: Vec<TwoFactorPhone>,
    selected_number_id: Option<u32>,
    retry: bool,
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
enum TwoFactorAction {
    SubmitCode { code: String },
    SendSms { number_id: u32 },
    SendToDevices,
    ResendCode,
    Abort,
}

struct TempDirGuard(std::path::PathBuf);

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let temp_root = std::env::temp_dir();
        if !self.0.starts_with(&temp_root) {
            return;
        }
        if let Some(extracted_root) = self.0.parent().and_then(|parent| parent.parent())
            && extracted_root.starts_with(&temp_root)
            && extracted_root
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.ends_with("_extracted"))
        {
            let _ = std::fs::remove_dir_all(extracted_root);
        } else {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
}

pub(crate) async fn sign_and_install(
    signer: &mut Signer,
    provider: &idevice::provider::UsbmuxdProvider,
    journal: &std::path::Path,
    ipa_path: std::path::PathBuf,
    sha256: &str,
    udid: &str,
    bundle_id: &str,
) -> Result<(), AppError> {
    let device_info = tokio::time::timeout(
        Duration::from_secs(60),
        isideload::util::device::IdeviceInfo::from_device(provider),
    )
    .await
    .map_err(|_| {
        AppError::new(
            "device_timeout",
            i18n::pick(
                "iPhone не ответил при чтении сведений устройства.",
                "iPhone не відповів під час читання відомостей пристрою.",
                "iPhone did not respond while reading device info.",
            ),
        )
    })?
    .map_err(AppError::from)?;
    let team = tokio::time::timeout(Duration::from_secs(90), signer.get_team())
        .await
        .map_err(|_| {
            AppError::new(
                "developer_timeout",
                i18n::pick(
                    "Apple не ответила на запрос команды разработчика.",
                    "Apple не відповіла на запит команди розробника.",
                    "Apple did not respond to the developer team request.",
                ),
            )
        })?
        .map_err(AppError::from)?;
    tokio::time::timeout(
        Duration::from_secs(90),
        signer.get_dev_session().ensure_device_registered(
            &team,
            &device_info.name,
            &device_info.udid,
            None,
        ),
    )
    .await
    .map_err(|_| {
        AppError::new(
            "developer_timeout",
            i18n::pick(
                "Apple не ответила при регистрации устройства.",
                "Apple не відповіла під час реєстрації пристрою.",
                "Apple did not respond while registering the device.",
            ),
        )
    })?
    .map_err(AppError::from)?;
    let (signed_app_path, _special) = tokio::time::timeout(
        Duration::from_secs(300),
        signer.sign_app(
            ipa_path,
            Some(team),
            false,
            None::<fn(f32) -> std::future::Ready<()>>,
            None,
            Some(&device_info.udid),
        ),
    )
    .await
    .map_err(|_| {
        AppError::new(
            "signing_timeout",
            i18n::pick(
                "Истекло время ожидания подписи IPA.",
                "Вичерпано час очікування підпису IPA.",
                "IPA signing timed out.",
            ),
        )
    })?
    .map_err(AppError::from)?;
    let _cleanup = TempDirGuard(signed_app_path.clone());
    let effect = operation::InstallEffect::begin(journal, sha256, udid, bundle_id)?;
    effect
        .run(operation::INSTALL_DEADLINE, async {
            isideload::sideload::install::install_app(provider, &signed_app_path, |_| {})
                .await
                .map_err(AppError::from)
        })
        .await
}

fn anisette_check() -> AppError {
    AppError::new(
        "anisette_check",
        i18n::pick(
            "Anisette-сервис недоступен или не завершил провижининг.",
            "Anisette-сервіс недоступний або не завершив провіжинінг.",
            "The Anisette service is unavailable or failed to finish provisioning.",
        ),
    )
}

#[tauri::command]
fn builtin_anisette_available() -> bool {
    anisette::builtin_available()
}

#[tauri::command]
fn login_cooldown_remaining(state: State<'_, Runtime>) -> u64 {
    state
        .login_guard
        .lock()
        .map(|guard| guard.remaining_secs(std::time::Instant::now()))
        .unwrap_or(0)
}

#[tauri::command]
fn anisette_settings(app: tauri::AppHandle) -> Result<anisette::AnisetteSettingsView, AppError> {
    Ok(anisette::settings_view_from(&data_directory(&app)?))
}

#[tauri::command]
fn save_anisette_settings(
    app: tauri::AppHandle,
    state: State<'_, Runtime>,
    client_info: String,
    user_agent: String,
    force_custom_headers: bool,
) -> Result<anisette::AnisetteSettingsView, AppError> {
    let _busy = state.busy.try_lock().map_err(|_| AppError::busy())?;
    let directory = data_directory(&app)?;
    let config = anisette::validate_config(&client_info, &user_agent, force_custom_headers)?;
    anisette::save_config_to(&directory, &config)?;
    Ok(anisette::settings_view_from(&directory))
}

#[tauri::command]
async fn reset_anisette_state(state: State<'_, Runtime>, mode: String) -> Result<(), AppError> {
    let _busy = state.busy.try_lock().map_err(|_| AppError::busy())?;
    anisette::reset_state(&mode).await
}

// Login flow adapted from iloader (MIT). No arbitrary tracing/log files are enabled.
#[tauri::command]
async fn login_new(
    app: tauri::AppHandle,
    state: State<'_, Runtime>,
    email: String,
    password: String,
    anisette_server: String,
    persist_session: bool,
) -> Result<(), AppError> {
    let _busy = state.busy.try_lock().map_err(|_| AppError::busy())?;
    let password = Zeroizing::new(password);
    let email = email.trim().to_lowercase();
    if email.is_empty() || password.is_empty() {
        return Err(AppError::new(
            "credentials",
            i18n::pick(
                "Введите Apple Account и пароль.",
                "Введіть Apple Account і пароль.",
                "Enter Apple Account and password.",
            ),
        ));
    }
    let url = anisette_url(&anisette_server)?;
    if let Err(secs) = state
        .login_guard
        .lock()
        .map_err(|_| AppError::busy())?
        .check(std::time::Instant::now())
    {
        let _ = app.emit("login-cooldown", secs);
        return Err(AppError::new(
            "login_cooldown",
            match i18n::current() {
                i18n::Lang::Ru => format!(
                    "Подождите {secs} сек. перед следующей попыткой входа, чтобы избежать блокировки Apple (-22406)."
                ),
                i18n::Lang::Uk => format!(
                    "Зачекайте {secs} сек. перед наступною спробою входу, щоб уникнути блокування Apple (-22406)."
                ),
                i18n::Lang::En => format!(
                    "Wait {secs} sec. before the next sign-in attempt to avoid an Apple rate limit (-22406)."
                ),
            },
        ));
    }
    let provider = anisette::provider(&url).await?;
    let challenge = state.challenge.clone();
    let challenge_callback = challenge.clone();
    let app_callback = app.clone();
    let callback = move |params: TwoFactorCallbackParams| {
        let app = app_callback.clone();
        let challenge = challenge_callback.clone();
        async move {
            let (tx, rx) = oneshot::channel();
            *challenge
                .lock()
                .map_err(|_| rootcause::report!("Authentication unavailable"))? = Some(tx);
            let mode = if params.unknown {
                "choose"
            } else if params.sms {
                "sms"
            } else {
                "device"
            };
            let numbers = params
                .numbers
                .into_iter()
                .map(|number| {
                    let label = if !number.number_with_dial_code.is_empty() {
                        number.number_with_dial_code
                    } else {
                        format!("••{}", number.last_two_digits)
                    };
                    TwoFactorPhone {
                        id: number.id,
                        label,
                    }
                })
                .collect();
            app.emit(
                "two-factor-required",
                TwoFactorPrompt {
                    mode,
                    numbers,
                    selected_number_id: params.selected_number_id,
                    retry: params.last_error.is_some(),
                },
            )?;
            let response = tokio::time::timeout(Duration::from_secs(180), rx).await??;
            Ok(response)
        }
    };
    let result: Result<(), AppError> = async {
        let login = tokio::time::timeout(
            Duration::from_secs(300),
            AppleAccount::builder(&email)
                .anisette_provider(provider)
                .login(&password, callback),
        )
        .await;
        // Always remove the sender, including timeout/error paths.
        challenge.lock().map_err(|_| AppError::busy())?.take();
        let _ = app.emit("two-factor-closed", ());
        let mut account = login.map_err(|_| {
            AppError::new(
                "login_timeout",
                i18n::pick(
                    "Вход не завершён за пять минут. Повторите позже.",
                    "Вхід не завершено за пʼять хвилин. Спробуйте пізніше.",
                    "Sign-in did not complete within five minutes. Try again later.",
                ),
            )
        })??;
        // Sign-in is done; the Xcode token and signing requests must present as a Mac.
        anisette::claim_developer_identity(&mut account)
            .await
            .map_err(|_| {
                AppError::new(
                    "identity_claim",
                    i18n::pick(
                        "Не удалось переключить сессию Apple на идентичность разработчика. Повторите вход.",
                        "Не вдалося перемкнути сесію Apple на ідентичність розробника. Повторіть вхід.",
                        "Could not switch the Apple session to developer identity. Sign in again.",
                    ),
                )
            })?;
        // Save the technical session as soon as sign-in is complete: Apple can refuse
        // or throttle the Xcode token request, and the stored session lets the next
        // attempt continue without the password and 2FA.
        let mut storage_error = None;
        if persist_session {
            match account.spd.clone() {
                Some(spd) => {
                    if session::save_record_async(email.clone(), url.clone(), spd)
                        .await
                        .is_err()
                    {
                        storage_error = Some(AppError::new(
                            "session_storage",
                            i18n::pick(
                                "Вход выполнен, но сессию не удалось сохранить в защищённом хранилище. Она действует только до перезапуска.",
                                "Вхід виконано, але сесію не вдалося зберегти в захищеному сховищі. Вона діє лише до перезапуску.",
                                "Sign-in succeeded, but the session could not be saved in Protected Storage. It remains active only until restart.",
                            ),
                        ));
                    }
                }
                None => {
                    storage_error = Some(AppError::new(
                        "session_storage",
                        i18n::pick(
                            "Вход выполнен, но данные сессии Apple недоступны для сохранения. Сессия действует только до перезапуска.",
                            "Вхід виконано, але дані сесії Apple недоступні для збереження. Сесія діє лише до перезапуску.",
                            "Sign-in succeeded, but Apple session data is unavailable for saving. It remains active only until restart.",
                        ),
                    ));
                }
            }
        } else {
            session::delete_record_async().await?;
        }
        let session = developer_session_with_retry(&mut account).await?;
        let email_for_view = email.clone();
        let stored = persist_session && storage_error.is_none();
        let signer =
            SideloaderBuilder::<MaxCertsCallbackBox, ExtensionsBehaviorCallbackBox>::new(session, email)
                .machine_name("iReSign".into())
                .storage(storage::protected_storage()?)
                .max_certs_behavior(MaxCertsBehavior::Error)
                .build();
        *state.signer.lock().await = Some(signer);
        {
            let mut view = state.session.lock().map_err(|_| AppError::busy())?;
            *view = session::SessionView {
                status: "active",
                email: Some(email_for_view),
                stored,
            };
        }
        session::emit(&app, &state);
        state.renewal_kick.notify_one();
        if let Some(error) = storage_error {
            return Err(error);
        }
        Ok(())
    }
    .await;
    let outcome = match &result {
        Ok(()) => LoginAttemptOutcome::Succeeded,
        Err(error) if error.code == "login_canceled" => LoginAttemptOutcome::Canceled,
        Err(error) if error.code == "apple_rate_limit" => LoginAttemptOutcome::RateLimited,
        Err(_) => LoginAttemptOutcome::Failed,
    };
    let cooldown = state
        .login_guard
        .lock()
        .map_err(|_| AppError::busy())?
        .record_outcome(std::time::Instant::now(), outcome);
    let _ = app.emit("login-cooldown", cooldown);
    result
}

pub(crate) enum DeveloperTokenError {
    Timeout,
    Report(rootcause::Report),
}

/// Apple answers the developer token request with transient 429/5xx while it
/// throttles or restarts the service. Sign-in is already complete, so retry a
/// bounded number of times with backoff instead of demanding the password and
/// 2FA again.
pub(crate) async fn developer_session_with_retry_raw(
    account: &mut AppleAccount,
) -> Result<DeveloperSession, DeveloperTokenError> {
    const DELAYS_SECONDS: [u64; 4] = [0, 10, 20, 30];
    for (index, delay) in DELAYS_SECONDS.iter().enumerate() {
        if *delay > 0 {
            tokio::time::sleep(Duration::from_secs(*delay)).await;
        }
        let attempt = tokio::time::timeout(
            Duration::from_secs(90),
            DeveloperSession::from_account(account),
        )
        .await
        .map_err(|_| DeveloperTokenError::Timeout)?;
        match attempt {
            Ok(session) => return Ok(session),
            Err(report) => {
                let retryable = error::retryable_status(&report).is_some();
                if !retryable || index + 1 == DELAYS_SECONDS.len() {
                    return Err(DeveloperTokenError::Report(report));
                }
            }
        }
    }
    Err(DeveloperTokenError::Timeout)
}

async fn developer_session_with_retry(
    account: &mut AppleAccount,
) -> Result<DeveloperSession, AppError> {
    developer_session_with_retry_raw(account)
        .await
        .map_err(|failure| match failure {
            DeveloperTokenError::Timeout => AppError::new(
                "developer_timeout",
                i18n::pick(
                    "Apple не ответила на запрос сессии разработчика.",
                    "Apple не відповіла на запит сесії розробника.",
                    "Apple did not respond to the developer session request.",
                ),
            ),
            DeveloperTokenError::Report(report) => AppError::from(report),
        })
}

#[tauri::command]
fn submit_two_factor(state: State<'_, Runtime>, action: TwoFactorAction) -> Result<(), AppError> {
    let response = match action {
        TwoFactorAction::SubmitCode { code } => {
            if code.len() != 6 || !code.bytes().all(|b| b.is_ascii_digit()) {
                return Err(AppError::new(
                    "two_factor_code",
                    i18n::pick(
                        "Введите шестизначный код.",
                        "Введіть шестизначний код.",
                        "Enter a six-digit code.",
                    ),
                ));
            }
            TwoFactorCallbackResponse::SubmitCode(code)
        }
        TwoFactorAction::SendSms { number_id } => TwoFactorCallbackResponse::SendSms(number_id),
        TwoFactorAction::SendToDevices => TwoFactorCallbackResponse::SendToDevices,
        TwoFactorAction::ResendCode => TwoFactorCallbackResponse::ResendCode,
        TwoFactorAction::Abort => TwoFactorCallbackResponse::Abort,
    };
    let sender = state
        .challenge
        .lock()
        .map_err(|_| AppError::busy())?
        .take()
        .ok_or(AppError::new(
            "no_challenge",
            i18n::pick(
                "Запрос подтверждения уже закрыт.",
                "Запит підтвердження вже закрито.",
                "The verification prompt is already closed.",
            ),
        ))?;
    sender.send(response).map_err(|_| {
        AppError::new(
            "expired_challenge",
            i18n::pick(
                "Время подтверждения истекло.",
                "Час підтвердження вичерпано.",
                "The verification prompt expired.",
            ),
        )
    })
}

#[tauri::command]
async fn logout(app: tauri::AppHandle, state: State<'_, Runtime>) -> Result<(), AppError> {
    let _busy = state.busy.try_lock().map_err(|_| AppError::busy())?;
    // Remove the stored session first. If storage is unavailable, keep the live
    // session and report the failure instead of silently restoring it next start.
    session::delete_record_async().await?;
    *state.signer.lock().await = None;
    {
        let mut view = state.session.lock().map_err(|_| AppError::busy())?;
        *view = session::SessionView::default();
    }
    session::emit(&app, &state);
    Ok(())
}

#[tauri::command]
async fn install_ipa(app: tauri::AppHandle, state: State<'_, Runtime>) -> Result<(), AppError> {
    let _busy = state.busy.try_lock().map_err(|_| AppError::busy())?;
    let udid = state
        .selected_device
        .lock()
        .map_err(|_| AppError::busy())?
        .clone()
        .ok_or(AppError::new(
            "device_selection",
            i18n::pick(
                "Сначала выберите iPhone.",
                "Спочатку виберіть iPhone.",
                "Select an iPhone first.",
            ),
        ))?;
    let staged = state
        .selected_ipa
        .lock()
        .map_err(|_| AppError::busy())?
        .clone()
        .ok_or(AppError::new(
            "ipa_selection",
            i18n::pick(
                "Сначала выберите IPA.",
                "Спочатку виберіть IPA.",
                "Select an IPA first.",
            ),
        ))?;
    let journal = data_directory(&app)?.join("install-effects");
    operation::InstallEffect::ensure_available(&journal, &udid)?;
    let check = staged.clone();
    tauri::async_runtime::spawn_blocking(move || check.verify())
        .await
        .map_err(|_| {
            AppError::new(
                "invalid_ipa",
                i18n::pick(
                    "Не удалось проверить копию IPA.",
                    "Не вдалося перевірити копію IPA.",
                    "Could not verify the IPA copy.",
                ),
            )
        })??;
    let provider = device::provider(&udid).await?;
    let mut guard = state.signer.lock().await;
    let signer = guard.as_mut().ok_or(AppError::new(
        "not_logged_in",
        i18n::pick(
            "Сначала выполните вход Apple Account.",
            "Спочатку виконайте вхід Apple Account.",
            "Sign in to your Apple Account first.",
        ),
    ))?;
    let info = staged.info().clone();
    // Pre-sign and install are split so Apple/signing failures before touching the device
    // do not poison the install gate, while any failure during device transfer keeps it closed.
    let result = sign_and_install(
        signer,
        &provider,
        &journal,
        info.path.clone(),
        &info.sha256,
        &udid,
        &info.bundle_id,
    )
    .await;
    if let Err(ref error) = result {
        if error.is_session_invalid() {
            *guard = None;
            session::mark_inactive(&app, &state);
        }
    } else {
        // Refresh the stored profile expiry for an app that is already tracked for
        // renewal. Failure here never turns a successful install into an error.
        let installed_at = renewal::current_time_ms();
        let resolved_expiry = renewal::note_install_success(
            &app,
            signer,
            &provider,
            &udid,
            &info.bundle_id,
            &info.sha256,
        )
        .await;
        if let Ok(mut slot) = state.last_manual_install.lock() {
            *slot = Some(renewal::ManualInstall {
                device_udid: udid.clone(),
                bundle_id: info.bundle_id.clone(),
                ipa_sha256: info.sha256.clone(),
                installed_at,
                profile_expires_at: resolved_expiry,
            });
        }
    }
    drop(staged); // Keep the protected snapshot handle alive through the whole library operation.
    result
}

fn require_selected_device(state: &Runtime, udid: &str) -> Result<(), AppError> {
    if state
        .selected_device
        .lock()
        .map_err(|_| AppError::busy())?
        .as_deref()
        != Some(udid)
    {
        return Err(AppError::new(
            "device_selection",
            i18n::pick(
                "Сначала выберите iPhone этой операции.",
                "Спочатку виберіть iPhone цієї операції.",
                "Select the iPhone for this operation first.",
            ),
        ));
    }
    Ok(())
}

#[tauri::command]
fn pending_install(
    app: tauri::AppHandle,
    state: State<'_, Runtime>,
    udid: String,
) -> Result<Option<operation::PendingInstall>, AppError> {
    require_selected_device(&state, &udid)?;
    operation::pending(&data_directory(&app)?.join("install-effects"), &udid)
}

#[tauri::command]
fn pending_installs(app: tauri::AppHandle) -> Result<Vec<operation::PendingInstall>, AppError> {
    operation::list_pending(&data_directory(&app)?.join("install-effects"))
}

#[tauri::command]
fn resolve_install_effect(
    app: tauri::AppHandle,
    state: State<'_, Runtime>,
    udid: String,
    effect_id: String,
) -> Result<(), AppError> {
    let _busy = state.busy.try_lock().map_err(|_| AppError::busy())?;
    operation::resolve_after_manual_check(
        &data_directory(&app)?.join("install-effects"),
        &udid,
        &effect_id,
    )
}

/// State directory for the renewal list, staged IPAs and the WebView cache.
///
/// A `data` folder next to the executable makes the install portable: the whole
/// profile then lives with the program. The Apple session itself is never stored
/// here — it stays in Windows Credential Manager and is shared by user, not path.
pub(crate) fn local_data_directory() -> Option<std::path::PathBuf> {
    if let Ok(executable) = std::env::current_exe()
        && let Some(portable) = executable.parent().map(|parent| parent.join("data"))
        && portable.is_dir()
    {
        return Some(portable);
    }
    let context: tauri::Context<tauri::Wry> = tauri::generate_context!();
    let identifier = context.config().identifier.clone();
    std::env::var_os("LOCALAPPDATA").map(|root| std::path::PathBuf::from(root).join(identifier))
}

fn cli_data_directory() -> Result<std::path::PathBuf, AppError> {
    local_data_directory().ok_or_else(|| {
        AppError::new(
            "application_storage",
            i18n::pick(
                "Каталог данных приложения недоступен. Операция остановлена.",
                "Каталог даних додатка недоступний. Операцію зупинено.",
                "Application data directory is unavailable. Operation stopped.",
            ),
        )
    })
}

fn cli_finish(result: Result<serde_json::Value, AppError>) -> ! {
    match result {
        Ok(value) => {
            println!("{value}");
            std::process::exit(0);
        }
        Err(error) => {
            println!("{}", serde_json::to_string(&error).unwrap());
            std::process::exit(1);
        }
    }
}

fn err_cli_device_absent() -> AppError {
    AppError::new(
        "device",
        i18n::pick(
            "iPhone не подключён.",
            "iPhone не підключено.",
            "iPhone is not connected.",
        ),
    )
}

fn err_cli_install_proxy_apps() -> AppError {
    AppError::new(
        "installation_proxy",
        i18n::pick(
            "iPhone не отдал список приложений.",
            "iPhone не віддав список додатків.",
            "iPhone did not return the installed apps list.",
        ),
    )
}

fn err_cli_install_proxy_unavailable() -> AppError {
    AppError::new(
        "installation_proxy",
        i18n::pick(
            "Служба установки iPhone недоступна. Разблокируйте телефон и подтвердите доверие.",
            "Служба встановлення iPhone недоступна. Розблокуйте телефон і підтвердьте довіру.",
            "iPhone installation service is unavailable. Unlock the phone and confirm trust.",
        ),
    )
}

fn strip_lang_flag(args: Vec<String>) -> (Vec<String>, Option<String>) {
    let mut filtered = Vec::with_capacity(args.len());
    let mut override_lang = None;
    let mut iter = args.into_iter();
    if let Some(exe) = iter.next() {
        filtered.push(exe);
    }
    while let Some(arg) = iter.next() {
        if arg == "--lang" {
            if let Some(value) = iter.next() {
                override_lang = Some(value);
            }
        } else if let Some(value) = arg.strip_prefix("--lang=") {
            override_lang = Some(value.to_string());
        } else {
            filtered.push(arg);
        }
    }
    (filtered, override_lang)
}

fn main() {
    trace("main: start");
    rustls::crypto::aws_lc_rs::default_provider()
        .install_default()
        .expect("TLS initialization failed");
    isideload::init().expect("Error initialization failed");
    // Panic payloads and dependency reports are not exported to UI or files.
    if std::env::var_os("IRESIGN_TRACE").is_none() {
        std::panic::set_hook(Box::new(|_| {}));
    }
    let (args, cli_lang) = strip_lang_flag(std::env::args().collect());
    i18n::init(local_data_directory().as_deref(), cli_lang.as_deref());
    if args.get(1).is_some_and(|s| s == "--check-frontend") {
        let context: tauri::Context<tauri::Wry> = tauri::generate_context!();
        let index = context.assets().get(&"index.html".into());
        let embedded = cfg!(feature = "custom-protocol") && index.is_some();
        let private_webview = context
            .config()
            .app
            .windows
            .first()
            .is_some_and(|window| window.incognito);
        println!(
            "{}",
            serde_json::json!({"embeddedFrontend": embedded, "assetCount": context.assets().iter().count(), "privateWebview": private_webview})
        );
        if !embedded {
            std::process::exit(1);
        }
        return;
    }
    if args.get(1).is_some_and(|s| s == "--check-ipa") {
        let result = args
            .get(2)
            .ok_or_else(|| {
                AppError::new(
                    "ipa_path",
                    i18n::pick(
                        "Укажите путь к IPA.",
                        "Вкажіть шлях до IPA.",
                        "Specify a path to the IPA.",
                    ),
                )
            })
            .and_then(|path| ipa::inspect(path.into()));
        match result {
            Ok(info) => println!("{}", serde_json::to_string(&info).unwrap()),
            Err(error) => {
                println!("{}", serde_json::to_string(&error).unwrap());
                std::process::exit(1);
            }
        }
        return;
    }
    if args.get(1).is_some_and(|s| s == "--check-renewal") {
        let Some(directory) = local_data_directory() else {
            println!(
                "{}",
                serde_json::json!({"error": "local_app_data_unavailable"})
            );
            std::process::exit(1);
        };
        let summary = renewal::check_summary(&directory);
        println!("{summary}");
        if summary
            .get("error")
            .and_then(serde_json::Value::as_str)
            .is_some()
        {
            std::process::exit(1);
        }
        return;
    }
    if args.get(1).is_some_and(|s| s == "--check-session") {
        let stored = session::exists(&session::WindowsStore).unwrap_or(false);
        println!("{}", serde_json::json!({"stored": stored}));
        return;
    }
    if args.get(1).is_some_and(|s| s == "--check-session-restore") {
        let runtime = tokio::runtime::Runtime::new().expect("Runtime unavailable");
        let result = runtime.block_on(async {
            let Some(record) = session::load_record_async().await? else {
                return Ok::<_, AppError>(serde_json::json!({"stored": false, "restored": false}));
            };
            let _signer = session::restore_signer(record).await?;
            Ok::<_, AppError>(serde_json::json!({"stored": true, "restored": true}))
        });
        cli_finish(result);
    }
    if args.get(1).is_some_and(|s| s == "--renewal-track") {
        let Some(ipa_arg) = args.get(2).cloned() else {
            cli_finish(Err(AppError::new(
                "ipa_path",
                i18n::pick(
                    "Укажите путь к IPA.",
                    "Вкажіть шлях до IPA.",
                    "Specify a path to the IPA.",
                ),
            )));
        };
        let rest = &args[3..];
        let enable = rest.iter().any(|s| s == "--enable");
        let device_filter = rest
            .windows(2)
            .find(|pair| pair[0] == "--device")
            .map(|pair| pair[1].clone());
        let runtime = tokio::runtime::Runtime::new().expect("Runtime unavailable");
        let result = runtime.block_on(async move {
            let directory = cli_data_directory()?;
            renewal::cli_track_ipa(
                &directory,
                std::path::PathBuf::from(ipa_arg),
                device_filter.as_deref(),
                enable,
            )
            .await
        });
        cli_finish(result);
    }
    if args.get(1).is_some_and(|s| s == "--renewal-enable") {
        let enabled = match args.get(2).map(String::as_str) {
            Some("on" | "true" | "1") => Ok(true),
            Some("off" | "false" | "0") => Ok(false),
            _ => Err(AppError::new(
                "renewal_plan",
                i18n::pick(
                    "Укажите on или off для --renewal-enable.",
                    "Вкажіть on або off для --renewal-enable.",
                    "Specify on or off for --renewal-enable.",
                ),
            )),
        };
        cli_finish(enabled.and_then(|value| {
            let directory = cli_data_directory()?;
            renewal::cli_set_enabled(&directory, value)
        }));
    }
    if args.get(1).is_some_and(|s| s == "--renew-now") {
        let filter = args.get(2).cloned();
        let runtime = tokio::runtime::Runtime::new().expect("Runtime unavailable");
        let result = runtime.block_on(async move {
            let directory = cli_data_directory()?;
            renewal::cli_renew_now(&directory, filter.as_deref()).await
        });
        cli_finish(result);
    }
    if args.get(1).is_some_and(|s| s == "--check-session-storage") {
        match session::self_test() {
            Ok(()) => println!(
                "{}",
                serde_json::json!({"saved": true, "roundTrip": true, "cleared": true})
            ),
            Err(error) => {
                println!("{}", serde_json::to_string(&error).unwrap());
                std::process::exit(1);
            }
        }
        return;
    }
    if args.get(1).is_some_and(|s| s == "--check-anisette") {
        let Some(value) = args.get(2) else {
            println!(
                "{}",
                serde_json::json!({
                    "error": "anisette_url",
                    "message": i18n::pick(
                        "Укажите URL Anisette-сервиса.",
                        "Вкажіть URL Anisette-сервісу.",
                        "Specify the Anisette service URL."
                    )
                })
            );
            std::process::exit(1);
        };
        let runtime = tokio::runtime::Runtime::new().expect("Runtime unavailable");
        let result = runtime.block_on(async {
            let url = anisette_url(value)?;
            let provider = anisette::provider(&url).await?;
            let mut account = AppleAccount::builder("iresign-check@example.invalid")
                .anisette_provider(provider)
                .build()
                .await
                .map_err(|_| anisette_check())?;
            let client = account.grandslam_client.clone();
            tokio::time::timeout(
                Duration::from_secs(120),
                account.anisette_generator.get_anisette_data(client),
            )
            .await
            .map_err(|_| {
                AppError::new(
                    "anisette_timeout",
                    i18n::pick(
                        "Anisette-сервис не завершил провижининг за две минуты.",
                        "Anisette-сервіс не завершив провіжинінг за дві хвилини.",
                        "The Anisette service did not finish provisioning within two minutes.",
                    ),
                )
            })?
            .map_err(|_| anisette_check())?;
            Ok::<(), AppError>(())
        });
        match result {
            Ok(()) => println!(
                "{}",
                serde_json::json!({"reachable": true, "provisioned": true})
            ),
            Err(error) => {
                println!("{}", serde_json::to_string(&error).unwrap());
                std::process::exit(1);
            }
        }
        return;
    }
    if args.get(1).is_some_and(|s| s == "--check-anisette-login") {
        // Starts a sign-in for an account that cannot exist. Apple answers the
        // first request with an account error only when it accepts the machine;
        // a rejected machine gets -80045 before any account check.
        let runtime = tokio::runtime::Runtime::new().expect("Runtime unavailable");
        let outcome = runtime.block_on(async {
            let url = anisette_url(args.get(2).map(String::as_str).unwrap_or_default())?;
            let provider = anisette::provider(&url).await?;
            let login = tokio::time::timeout(
                Duration::from_secs(180),
                AppleAccount::builder("iresign-check@example.invalid")
                    .anisette_provider(provider)
                    .login("iresign-check", |_params| async {
                        Err::<TwoFactorCallbackResponse, _>(rootcause::report!(
                            "Authentication canceled"
                        ))
                    }),
            )
            .await
            .map_err(|_| anisette_check())?;
            Ok::<_, AppError>(match login {
                Ok(_) => None,
                Err(report) => error::apple_auth_code(&report),
            })
        });
        match outcome {
            Ok(Some(code)) => {
                let accepted = !matches!(code, -80045 | -80044);
                println!(
                    "{}",
                    serde_json::json!({"appleCode": code, "machineAccepted": accepted})
                );
                if !accepted {
                    std::process::exit(1);
                }
            }
            Ok(None) => {
                println!(
                    "{}",
                    serde_json::json!({
                        "error": "anisette_login_check",
                        "message": i18n::pick(
                            "Apple не вернула код ответа. Повторите позже.",
                            "Apple не повернула код відповіді. Повторіть пізніше.",
                            "Apple did not return a response code. Try again later."
                        )
                    })
                );
                std::process::exit(1);
            }
            Err(error) => {
                println!("{}", serde_json::to_string(&error).unwrap());
                std::process::exit(1);
            }
        }
        return;
    }
    if args.get(1).is_some_and(|s| s == "--diagnostics") {
        let runtime = tokio::runtime::Runtime::new().expect("Runtime unavailable");
        let result = runtime.block_on(device::list());
        let (devices, error) = match result {
            Ok(devices) => (devices.iter().map(|d| serde_json::json!({ "ios": d.version, "connection": d.connection_type })).collect::<Vec<_>>(), None),
            Err(error) => (Vec::new(), Some(error)),
        };
        println!(
            "{}",
            serde_json::json!({"product":"iReSign", "version":env!("CARGO_PKG_VERSION"),
            "protectedStorage":storage::protected_storage().is_ok(), "devices":devices, "deviceError":error})
        );
        return;
    }
    fn require_bundle_arg(args: &[String], flag: &str) -> String {
        args.get(2).cloned().unwrap_or_else(|| {
            cli_finish(Err(AppError::new(
                "invalid_argument",
                match i18n::current() {
                    i18n::Lang::Ru => format!("Укажите bundleId приложения для {flag}."),
                    i18n::Lang::Uk => format!("Вкажіть bundleId додатка для {flag}."),
                    i18n::Lang::En => format!("Specify the app bundleId for {flag}."),
                },
            )))
        })
    }
    if args.get(1).is_some_and(|s| s == "--check-installed") {
        use idevice::{IdeviceService, services::installation_proxy::InstallationProxyClient};
        let bundle = require_bundle_arg(&args, "--check-installed");
        let runtime = tokio::runtime::Runtime::new().expect("Runtime unavailable");
        let result = runtime.block_on(async {
            let devices = device::list().await?;
            let device = devices
                .into_iter()
                .next()
                .ok_or_else(err_cli_device_absent)?;
            let provider = device::provider(&device.udid).await?;
            let mut client = InstallationProxyClient::connect(&provider)
                .await
                .map_err(|_| err_cli_install_proxy_unavailable())?;
            let apps = client
                .get_apps(None, None)
                .await
                .map_err(|_| err_cli_install_proxy_apps())?;
            let app_count = apps.len();
            // Sideloaded builds get the team suffix appended by Apple, e.g.
            // `com.example.app.TEAMID`, so accept the prefixed id too.
            let suffix = format!("{bundle}.");
            let installed_bundle = apps
                .keys()
                .find(|id| **id == bundle || id.starts_with(&suffix))
                .cloned();
            let info = installed_bundle.as_ref().and_then(|id| apps.get(id));
            let version = info
                .and_then(|value| value.as_dictionary())
                .and_then(|dict| dict.get("CFBundleShortVersionString"))
                .and_then(|value| value.as_string())
                .map(str::to_string);
            Ok::<_, AppError>(serde_json::json!({
                "device": device.udid,
                "ios": device.version,
                "bundleId": bundle,
                "installed": info.is_some(),
                "installedBundleId": installed_bundle,
                "appCount": app_count,
                "version": version,
            }))
        });
        match result {
            Ok(value) => println!("{value}"),
            Err(error) => {
                println!("{}", serde_json::to_string(&error).unwrap());
                std::process::exit(1);
            }
        }
        return;
    }
    if args.get(1).is_some_and(|s| s == "--install-ipa") {
        let Some(path) = args.get(2).cloned() else {
            println!(
                "{}",
                serde_json::json!({
                    "error": i18n::pick("Укажите путь к IPA.", "Вкажіть шлях до IPA.", "Specify a path to the IPA.")
                })
            );
            std::process::exit(1);
        };
        let runtime = tokio::runtime::Runtime::new().expect("Runtime unavailable");
        let outcome = runtime.block_on(async move {
            let info = ipa::inspect(std::path::PathBuf::from(path))
                .map_err(|error| serde_json::to_string(&error).unwrap())?;
            let record = session::load_record_async()
                .await
                .map_err(|error| serde_json::to_string(&error).unwrap())?
                .ok_or_else(|| {
                    serde_json::to_string(&AppError::new(
                        "session",
                        i18n::pick(
                            "Нет сохранённой сессии Apple.",
                            "Немає збереженої сесії Apple.",
                            "No saved Apple session.",
                        ),
                    ))
                    .unwrap()
                })?;
            let mut signer = session::restore_signer(record)
                .await
                .map_err(|error| serde_json::to_string(&error).unwrap())?;
            let devices = device::list()
                .await
                .map_err(|error| serde_json::to_string(&error).unwrap())?;
            let device = devices
                .into_iter()
                .next()
                .ok_or_else(|| serde_json::to_string(&err_cli_device_absent()).unwrap())?;
            let provider = device::provider(&device.udid)
                .await
                .map_err(|error| serde_json::to_string(&error).unwrap())?;
            signer
                .install_app(
                    &provider,
                    info.path.clone(),
                    false,
                    None::<fn(f32) -> std::future::Ready<()>>,
                    None,
                )
                .await
                .map_err(|report| format!("{report}\n{report:?}"))?;
            Ok::<_, String>(serde_json::json!({
                "installed": true,
                "device": device.udid,
                "bundleId": info.bundle_id,
                "sha256": info.sha256,
            }))
        });
        match outcome {
            Ok(value) => println!("{value}"),
            Err(text) => {
                println!("{}", serde_json::json!({ "install_error": text }));
                std::process::exit(1);
            }
        }
        return;
    }
    if args.get(1).is_some_and(|s| s == "--list-apps") {
        use idevice::{IdeviceService, services::installation_proxy::InstallationProxyClient};
        let needle = args.get(2).cloned().unwrap_or_default().to_lowercase();
        let runtime = tokio::runtime::Runtime::new().expect("Runtime unavailable");
        let result = runtime.block_on(async {
            let devices = device::list().await?;
            let device = devices
                .into_iter()
                .next()
                .ok_or_else(err_cli_device_absent)?;
            let provider = device::provider(&device.udid).await?;
            let mut client = InstallationProxyClient::connect(&provider)
                .await
                .map_err(|_| err_cli_install_proxy_unavailable())?;
            let apps = client
                .get_apps(None, None)
                .await
                .map_err(|_| err_cli_install_proxy_apps())?;
            let mut matches = Vec::new();
            for (bundle, value) in &apps {
                if !needle.is_empty() && !bundle.to_lowercase().contains(&needle) {
                    continue;
                }
                let dict = value.as_dictionary();
                let version = dict
                    .and_then(|dict| dict.get("CFBundleShortVersionString"))
                    .and_then(|value| value.as_string())
                    .map(str::to_string);
                matches.push(serde_json::json!({"bundleId": bundle, "version": version}));
            }
            Ok::<_, AppError>(serde_json::json!({
                "device": device.udid,
                "appCount": apps.len(),
                "matches": matches,
            }))
        });
        match result {
            Ok(value) => println!("{value}"),
            Err(error) => {
                println!("{}", serde_json::to_string(&error).unwrap());
                std::process::exit(1);
            }
        }
        return;
    }
    if args.get(1).is_some_and(|s| s == "--app-info") {
        use idevice::{IdeviceService, services::installation_proxy::InstallationProxyClient};
        let needle = require_bundle_arg(&args, "--app-info");
        let runtime = tokio::runtime::Runtime::new().expect("Runtime unavailable");
        let result = runtime.block_on(async {
            let devices = device::list().await?;
            let device = devices
                .into_iter()
                .next()
                .ok_or_else(err_cli_device_absent)?;
            let provider = device::provider(&device.udid).await?;
            let mut client = InstallationProxyClient::connect(&provider)
                .await
                .map_err(|_| err_cli_install_proxy_unavailable())?;
            let apps = client
                .get_apps(None, None)
                .await
                .map_err(|_| err_cli_install_proxy_apps())?;
            let found = apps
                .iter()
                .find(|(id, _)| id.contains(&needle))
                .map(|(id, value)| (id.clone(), value.clone()));
            let Some((bundle, value)) = found else {
                return Ok::<_, AppError>(
                    serde_json::json!({"found": false, "appCount": apps.len()}),
                );
            };
            let dict = value.as_dictionary().cloned().unwrap_or_default();
            let text = |key: &str| {
                dict.get(key)
                    .and_then(|value| value.as_string())
                    .map(str::to_string)
            };
            let boolean = |key: &str| dict.get(key).and_then(|value| value.as_boolean());
            let number = |key: &str| dict.get(key).and_then(|value| value.as_signed_integer());
            let icons = dict
                .get("CFBundleIcons")
                .and_then(|value| value.as_dictionary())
                .and_then(|icons| icons.get("CFBundlePrimaryIcon"))
                .and_then(|value| value.as_dictionary())
                .and_then(|primary| primary.get("CFBundleIconFiles"))
                .and_then(|value| value.as_array())
                .map(|files| {
                    files
                        .iter()
                        .filter_map(|file| file.as_string().map(str::to_string))
                        .collect::<Vec<_>>()
                });
            Ok::<_, AppError>(serde_json::json!({
                "found": true,
                "bundleId": bundle,
                "displayName": text("CFBundleDisplayName"),
                "name": text("CFBundleName"),
                "executable": text("CFBundleExecutable"),
                "version": text("CFBundleShortVersionString"),
                "build": text("CFBundleVersion"),
                "applicationType": text("ApplicationType"),
                "isPlaceholder": boolean("IsPlaceholder"),
                "signerIdentity": text("SignerIdentity"),
                "path": text("Path"),
                "iconFiles": icons,
                "installedSize": number("StaticDiskUsage"),
            }))
        });
        match result {
            Ok(value) => println!("{value}"),
            Err(error) => {
                println!("{}", serde_json::to_string(&error).unwrap());
                std::process::exit(1);
            }
        }
        return;
    }
    if args.get(1).is_some_and(|s| s == "--icon-check") {
        use idevice::{IdeviceService, services::springboardservices::SpringBoardServicesClient};
        let bundle = require_bundle_arg(&args, "--icon-check");
        let runtime = tokio::runtime::Runtime::new().expect("Runtime unavailable");
        let result = runtime.block_on(async {
            let devices = device::list().await?;
            let device = devices
                .into_iter()
                .next()
                .ok_or_else(err_cli_device_absent)?;
            let provider = device::provider(&device.udid).await?;
            let mut client = SpringBoardServicesClient::connect(&provider)
                .await
                .map_err(|_| {
                    AppError::new(
                        "springboard",
                        i18n::pick(
                            "SpringBoard iPhone недоступен. Разблокируйте телефон.",
                            "SpringBoard iPhone недоступний. Розблокуйте телефон.",
                            "iPhone SpringBoard is unavailable. Unlock the phone.",
                        ),
                    )
                })?;
            let png = client.get_icon_pngdata(bundle.clone()).await;
            let icon_path = png.as_ref().ok().map(|bytes| {
                let path = std::env::temp_dir().join("iresign-device-icon.png");
                let _ = std::fs::write(&path, bytes);
                (path.display().to_string(), bytes.len())
            });
            let state = client.get_icon_state(None).await;
            let mut hits: Vec<String> = Vec::new();
            if let Ok(value) = &state {
                fn walk(value: &plist::Value, needle: &str, path: &str, hits: &mut Vec<String>) {
                    match value {
                        plist::Value::String(text) => {
                            if text == needle && hits.len() < 20 {
                                hits.push(path.to_string());
                            }
                        }
                        plist::Value::Array(items) => {
                            for (index, item) in items.iter().enumerate() {
                                walk(item, needle, &format!("{path}[{index}]"), hits);
                            }
                        }
                        plist::Value::Dictionary(dict) => {
                            for (key, item) in dict {
                                walk(item, needle, &format!("{path}.{key}"), hits);
                            }
                        }
                        _ => {}
                    }
                }
                walk(value, &bundle, "$", &mut hits);
            }
            Ok::<_, AppError>(serde_json::json!({
                "device": device.udid,
                "bundleId": bundle,
                "iconPng": icon_path,
                "iconStateReadable": state.is_ok(),
                "iconStateHits": hits,
            }))
        });
        match result {
            Ok(value) => println!("{value}"),
            Err(error) => {
                println!("{}", serde_json::to_string(&error).unwrap());
                std::process::exit(1);
            }
        }
        return;
    }
    if args.get(1).is_some_and(|s| s == "--uninstall-app") {
        use idevice::{IdeviceService, services::installation_proxy::InstallationProxyClient};
        let bundle = args.get(2).cloned().unwrap_or_default();
        if bundle.is_empty() {
            println!(
                "{}",
                serde_json::json!({
                    "error": i18n::pick("Укажите bundle id.", "Вкажіть bundle id.", "Specify a bundle id.")
                })
            );
            std::process::exit(1);
        }
        let runtime = tokio::runtime::Runtime::new().expect("Runtime unavailable");
        let result = runtime.block_on(async {
            let devices = device::list().await?;
            let device = devices
                .into_iter()
                .next()
                .ok_or_else(err_cli_device_absent)?;
            let provider = device::provider(&device.udid).await?;
            let mut client = InstallationProxyClient::connect(&provider)
                .await
                .map_err(|_| {
                    AppError::new(
                        "installation_proxy",
                        i18n::pick(
                            "Служба установки iPhone недоступна.",
                            "Служба встановлення iPhone недоступна.",
                            "iPhone installation service is unavailable.",
                        ),
                    )
                })?;
            client.uninstall(bundle.clone(), None).await.map_err(|_| {
                AppError::new(
                    "uninstall",
                    i18n::pick(
                        "iPhone не удалил приложение.",
                        "iPhone не видалив додаток.",
                        "iPhone failed to uninstall the app.",
                    ),
                )
            })?;
            Ok::<_, AppError>(serde_json::json!({"removed": bundle, "device": device.udid}))
        });
        match result {
            Ok(value) => println!("{value}"),
            Err(error) => {
                println!("{}", serde_json::to_string(&error).unwrap());
                std::process::exit(1);
            }
        }
        return;
    }
    if args.get(1).is_some_and(|s| s == "--amfi") {
        use idevice::{
            IdeviceService,
            services::{amfi::AmfiClient, misagent::MisagentClient},
        };
        let action = args.get(2).cloned().unwrap_or_else(|| "status".to_string());
        let runtime = tokio::runtime::Runtime::new().expect("Runtime unavailable");
        let result = runtime.block_on(async {
            let devices = device::list().await?;
            let device = devices
                .into_iter()
                .next()
                .ok_or_else(err_cli_device_absent)?;
            let provider = device::provider(&device.udid).await?;
            let mut amfi = AmfiClient::connect(&provider).await.map_err(|_| {
                AppError::new(
                    "amfi",
                    i18n::pick(
                        "Служба AMFI iPhone недоступна.",
                        "Служба AMFI iPhone недоступна.",
                        "iPhone AMFI service is unavailable.",
                    ),
                )
            })?;
            let value = match action.as_str() {
                "status" => serde_json::json!({
                    "developerMode": amfi
                        .get_developer_mode_status()
                        .await
                        .map_err(|_| AppError::new(
                            "amfi",
                            i18n::pick(
                                "Не удалось узнать режим разработчика.",
                                "Не вдалося дізнатися стан режиму розробника.",
                                "Could not check Developer Mode status.",
                            ),
                        ))?,
                }),
                "enable" => {
                    amfi.enable_developer_mode().await.map_err(|_| {
                        AppError::new(
                            "amfi",
                            i18n::pick(
                                "iPhone не включил режим разработчика.",
                                "iPhone не увімкнув режим розробника.",
                                "iPhone failed to enable Developer Mode.",
                            ),
                        )
                    })?;
                    serde_json::json!({"enabled": true, "reboot": true})
                }
                "reveal" => {
                    amfi.reveal_developer_mode_option_in_ui()
                        .await
                        .map_err(|_| {
                            AppError::new(
                                "amfi",
                                i18n::pick(
                                    "iPhone не показал пункт режима разработчика.",
                                    "iPhone не показав пункт режиму розробника.",
                                    "iPhone did not reveal the Developer Mode option.",
                                ),
                            )
                        })?;
                    serde_json::json!({"revealed": true})
                }
                "trust" => {
                    let uuid = args.get(3).cloned().unwrap_or_default();
                    let trusted = amfi.trust_app_signer(uuid.clone()).await.map_err(|_| {
                        AppError::new(
                            "amfi",
                            i18n::pick(
                                "iPhone не доверил профиль подписи.",
                                "iPhone не надав довіру профілю підпису.",
                                "iPhone did not trust the signing profile.",
                            ),
                        )
                    })?;
                    serde_json::json!({"trusted": trusted, "uuid": uuid})
                }
                "profiles" => {
                    let mut misagent = MisagentClient::connect(&provider).await.map_err(|_| {
                        AppError::new(
                            "misagent",
                            i18n::pick(
                                "Служба профилей iPhone недоступна.",
                                "Служба профілів iPhone недоступна.",
                                "iPhone provisioning service is unavailable.",
                            ),
                        )
                    })?;
                    let profiles = misagent.copy_all().await.map_err(|_| {
                        AppError::new(
                            "misagent",
                            i18n::pick(
                                "iPhone не отдал профили.",
                                "iPhone не віддав профілі.",
                                "iPhone did not return provisioning profiles.",
                            ),
                        )
                    })?;
                    let mut list = Vec::new();
                    for data in &profiles {
                        let text = String::from_utf8_lossy(data);
                        list.push(serde_json::json!({
                            "uuid": plist_string(&text, "UUID"),
                            "name": plist_string(&text, "Name"),
                            "team": plist_string(&text, "TeamIdentifier"),
                            "bytes": data.len(),
                        }));
                    }
                    serde_json::json!({"profiles": list})
                }
                other => serde_json::json!({"error": format!("unknown action {other}")}),
            };
            Ok::<_, AppError>(serde_json::json!({
                "device": device.udid,
                "action": action,
                "result": value,
            }))
        });
        match result {
            Ok(value) => println!("{value}"),
            Err(error) => {
                println!("{}", serde_json::to_string(&error).unwrap());
                std::process::exit(1);
            }
        }
        return;
    }
    if args.get(1).is_some_and(|s| s == "--device-log") {
        use idevice::{IdeviceService, services::syslog_relay::SyslogRelayClient};
        let seconds: u64 = args
            .get(2)
            .and_then(|value| value.parse().ok())
            .unwrap_or(60);
        let filter = args.get(3).cloned().unwrap_or_default().to_lowercase();
        let runtime = tokio::runtime::Runtime::new().expect("Runtime unavailable");
        let result = runtime.block_on(async {
            let devices = device::list().await?;
            let device = devices
                .into_iter()
                .next()
                .ok_or_else(err_cli_device_absent)?;
            let provider = device::provider(&device.udid).await?;
            let mut client = SyslogRelayClient::connect(&provider).await.map_err(|_| {
                AppError::new(
                    "syslog",
                    i18n::pick(
                        "Журнал iPhone недоступен.",
                        "Журнал iPhone недоступний.",
                        "iPhone log relay is unavailable.",
                    ),
                )
            })?;
            let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(seconds);
            let mut captured = 0usize;
            while tokio::time::Instant::now() < deadline {
                match tokio::time::timeout(std::time::Duration::from_secs(2), client.next()).await {
                    Ok(Ok(line)) => {
                        if filter.is_empty() || line.to_lowercase().contains(&filter) {
                            println!("{line}");
                            captured += 1;
                        }
                    }
                    Ok(Err(_)) => break,
                    Err(_) => continue,
                }
            }
            Ok::<_, AppError>(serde_json::json!({
                "device": device.udid,
                "seconds": seconds,
                "lines": captured,
            }))
        });
        match result {
            Ok(value) => println!("{value}"),
            Err(error) => {
                println!("{}", serde_json::to_string(&error).unwrap());
                std::process::exit(1);
            }
        }
        return;
    }
    trace("main: builder");
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .manage(Runtime::default())
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let state = window.state::<Runtime>();
                if !state.quitting.load(Ordering::Relaxed)
                    && state.tray_ready.load(Ordering::Relaxed)
                {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .setup(|app| {
            trace("main: setup");
            let (open_text, check_text, quit_text) = i18n::tray_labels(i18n::current());
            let open_item = MenuItem::with_id(app, "open", open_text, true, None::<&str>)?;
            let check_item = MenuItem::with_id(app, "check_now", check_text, true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", quit_text, true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open_item, &check_item, &quit_item])?;
            if let Ok(mut items) = app.state::<Runtime>().tray_items.lock() {
                *items = Some(TrayItems {
                    open: open_item.clone(),
                    check: check_item.clone(),
                    quit: quit_item.clone(),
                });
            }
            let mut tray_builder = TrayIconBuilder::with_id("main-tray")
                .tooltip("iReSign")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "open" => {
                        if let Some(window) = app.get_webview_window("main") {
                            let _ = window.show();
                            let _ = window.unminimize();
                            let _ = window.set_focus();
                        }
                    }
                    "check_now" => {
                        let state = app.state::<Runtime>();
                        state.renewal_kick.notify_one();
                    }
                    "quit" => {
                        let state = app.state::<Runtime>();
                        state.quitting.store(true, Ordering::Relaxed);
                        app.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                        && let Some(window) = tray.app_handle().get_webview_window("main")
                    {
                        let _ = window.show();
                        let _ = window.unminimize();
                        let _ = window.set_focus();
                    }
                });
            if let Some(icon) = app.default_window_icon() {
                tray_builder = tray_builder.icon(icon.clone());
            }
            if tray_builder.build(app).is_ok() {
                app.state::<Runtime>()
                    .tray_ready
                    .store(true, Ordering::Relaxed);
            }
            if autostart::launched_by_autostart(&std::env::args().collect::<Vec<_>>())
                && let Some(window) = app.get_webview_window("main")
            {
                if app.state::<Runtime>().tray_ready.load(Ordering::Relaxed) {
                    let _ = window.hide();
                } else {
                    let _ = window.minimize();
                }
            }
            if let Some(dir) = local_data_directory() {
                let staging = dir.join("ipa-staging");
                tauri::async_runtime::spawn_blocking(move || ipa::cleanup_stale(&staging));
            }
            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                renewal::initialize(handle).await;
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_language,
            set_language,
            protected_storage_available,
            builtin_anisette_available,
            login_cooldown_remaining,
            anisette_settings,
            save_anisette_settings,
            reset_anisette_state,
            list_devices,
            select_device,
            choose_ipa,
            login_new,
            submit_two_factor,
            logout,
            install_ipa,
            pending_install,
            pending_installs,
            resolve_install_effect,
            renewal::renewal_status,
            renewal::set_renewal_settings,
            renewal::set_tracked_app_enabled,
            renewal::track_current_app,
            renewal::untrack_app,
            renewal::renew_now,
            renewal::check_renewals_now,
            renewal::reset_renewal_plan,
            renewal::set_autostart,
            renewal::retry_restore_session,
            session::session_state,
            session::forget_stored_session
        ])
        .run(tauri::generate_context!())
        .map(|()| trace("main: run returned ok"))
        .unwrap_or_else(|error| {
            trace(&format!("main: run failed: {error}"));
            panic!("Application initialization failed");
        });
}

/// First `<key>KEY</key><string>VALUE</string>` pair in an embedded profile.
fn plist_string(text: &str, key: &str) -> Option<String> {
    let marker = format!("<key>{key}</key>");
    let start = text.find(&marker)? + marker.len();
    let rest = &text[start..];
    let value_start = rest.find("<string>")? + "<string>".len();
    let value_rest = &rest[value_start..];
    let end = value_rest.find("</string>")?;
    Some(value_rest[..end].to_string())
}

/// Temporary startup tracing for diagnosing launch failures. Enabled only when
/// `IRESIGN_TRACE` is set; writes to `%TEMP%\iresign-trace.log`.
fn trace(message: &str) {
    if std::env::var_os("IRESIGN_TRACE").is_none() {
        return;
    }
    let path = std::env::temp_dir().join("iresign-trace.log");
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        use std::io::Write;
        let _ = writeln!(file, "{message}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn requires_explicit_secure_anisette() {
        assert_eq!(
            anisette_url("https://example.com/").unwrap(),
            "https://example.com"
        );
        assert_eq!(
            anisette_url("http://127.0.0.1:6969/").unwrap(),
            "http://127.0.0.1:6969"
        );
        assert_eq!(
            anisette_url("http://localhost:6969").unwrap(),
            "http://localhost:6969"
        );
        assert!(anisette_url("http://[::1]:6969").is_ok());
        assert_eq!(anisette_url("builtin").unwrap(), anisette::BUILTIN);
        assert_eq!(anisette_url(anisette::BUILTIN).unwrap(), anisette::BUILTIN);
        for url in [
            "",
            "example.com",
            "http://example.com",
            "http://192.168.1.10:6969",
            "http://127.0.0.2:6969",
            "https://user:pass@example.com",
            "https://example.com/?token=fixture",
            "https://example.com/#fragment",
        ] {
            assert!(anisette_url(url).is_err());
        }
    }
    #[test]
    fn known_failure_steps_are_named_without_dependency_text() {
        use rootcause::prelude::ResultExt;
        fn request() -> Result<(), rootcause::Report> {
            Err(rootcause::report!("fixture-sensitive-content"))
                .context("Received error response from grandslam")?;
            Ok(())
        }
        fn login() -> Result<(), rootcause::Report> {
            request().context("Failed to login again")?;
            Ok(())
        }
        let report = login().unwrap_err();
        let error_ru = AppError::from_report_for(i18n::Lang::Ru, &report);
        assert!(
            error_ru
                .message
                .ends_with("Диагностика: этап login-after-2fa > apple-http-status.")
        );
        let error_uk = AppError::from_report_for(i18n::Lang::Uk, &report);
        assert!(
            error_uk
                .message
                .ends_with("Діагностика: етап login-after-2fa > apple-http-status.")
        );
        let error_en = AppError::from_report_for(i18n::Lang::En, &report);
        assert!(
            error_en
                .message
                .ends_with("Diagnostics: step login-after-2fa > apple-http-status.")
        );
        for item in [&error_ru, &error_uk, &error_en] {
            assert!(!item.message.contains("fixture-sensitive-content"));
            assert!(!item.message.contains("grandslam"));
        }
    }
    #[test]
    fn dependency_reports_are_not_exported() {
        let error = AppError::from(rootcause::report!("fixture-sensitive-content"));
        let serialized = serde_json::to_string(&error).unwrap();
        assert!(!serialized.contains("fixture-sensitive-content"));
    }

    #[test]
    fn login_guard_enforces_escalating_cooldowns_and_rate_limit_backoff() {
        let mut guard = LoginGuard::default();
        let t0 = std::time::Instant::now();
        assert!(guard.check(t0).is_ok());

        // Canceled 2FA gets a brief 5s pause without counting toward failures.
        assert_eq!(guard.record_outcome(t0, LoginAttemptOutcome::Canceled), 5);
        assert_eq!(guard.check(t0 + Duration::from_secs(2)), Err(3));
        assert!(guard.check(t0 + Duration::from_secs(6)).is_ok());

        // First two failed attempts trigger 15s cooldowns; 3rd -> 45s; 4th -> 120s.
        let t1 = t0 + Duration::from_secs(10);
        assert_eq!(guard.record_outcome(t1, LoginAttemptOutcome::Failed), 15);
        assert_eq!(guard.check(t1 + Duration::from_secs(5)), Err(10));

        let t2 = t1 + Duration::from_secs(20);
        assert!(guard.check(t2).is_ok());
        assert_eq!(guard.record_outcome(t2, LoginAttemptOutcome::Failed), 15);

        let t3 = t2 + Duration::from_secs(20);
        assert_eq!(guard.record_outcome(t3, LoginAttemptOutcome::Failed), 45);

        let t4 = t3 + Duration::from_secs(50);
        assert_eq!(guard.record_outcome(t4, LoginAttemptOutcome::Failed), 120);

        // Explicit -22406 rate limit applies 180s backoff.
        let t5 = t4 + Duration::from_secs(130);
        assert_eq!(
            guard.record_outcome(t5, LoginAttemptOutcome::RateLimited),
            180
        );
        assert_eq!(guard.remaining_secs(t5 + Duration::from_secs(60)), 120);

        // Rolling 10-minute window prunes stale attempts.
        let t6 = t5 + Duration::from_secs(610);
        assert!(guard.check(t6).is_ok());
        assert_eq!(guard.record_outcome(t6, LoginAttemptOutcome::Failed), 15);
    }
}
