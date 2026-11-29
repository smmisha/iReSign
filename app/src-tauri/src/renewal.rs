//! Automatic renewal of selected apps while iReSign is running.
//!
//! A tracked app is a (iPhone, bundle id) pair with the exact IPA digest approved
//! by the user. The scheduler checks the profile expiry reported by Apple and
//! re-signs/reinstalls before it lapses. Every real install still goes through the
//! conservative install-effect journal, so an unconfirmed attempt blocks retries
//! until the user verifies the iPhone.
use crate::{
    Runtime, Signer, archive, autostart, data_directory, device,
    error::AppError,
    i18n, ipa,
    operation::{self, InstallEffect},
    session,
};
use idevice::{IdeviceService, provider::UsbmuxdProvider, services::misagent::MisagentClient};
use isideload::dev::app_ids::AppIdsApi;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    fs::OpenOptions,
    io::Write,
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, Emitter, Manager, State};

pub const MAX_APPS: usize = 32;
const MIN_RENEW_BEFORE_HOURS: u64 = 6;
const MAX_RENEW_BEFORE_HOURS: u64 = 168;
const MIN_CHECK_INTERVAL_MINUTES: u64 = 1;
const MAX_CHECK_INTERVAL_MINUTES: u64 = 1440;
const UNKNOWN_EXPIRY_COOLDOWN_HOURS: u64 = 6;
const SUCCESS_COOLDOWN_HOURS: u64 = 6;
const FAILURE_RETRY_MINUTES: u64 = 10;
const PROFILE_QUERY_TIMEOUT: Duration = Duration::from_secs(90);
const MAX_PLAN_BYTES: usize = 128 * 1024;

#[derive(Clone, Copy)]
pub struct LiveMessage(&'static str, &'static str, &'static str);

impl LiveMessage {
    pub fn text(self) -> &'static str {
        i18n::pick(self.0, self.1, self.2)
    }
}

const MSG_INACTIVE: LiveMessage = LiveMessage(
    "Автопродление выключено.",
    "Автопродовження вимкнено.",
    "Automatic renewal is off.",
);
const MSG_NO_APPS: LiveMessage = LiveMessage(
    "Нет приложений с включённым продлением.",
    "Немає додатків з увімкненим продовженням.",
    "No apps have renewal enabled.",
);
const MSG_WAITING: LiveMessage = LiveMessage(
    "Ожидание следующей проверки срока профиля.",
    "Очікування наступної перевірки терміну профілю.",
    "Waiting for the next profile expiry check.",
);
const MSG_CHECKING: LiveMessage = LiveMessage(
    "Проверка iPhone и сроков профиля…",
    "Перевірка iPhone і термінів профілю…",
    "Checking iPhone and profile expiry…",
);
const MSG_RENEWING: LiveMessage = LiveMessage(
    "Продление приложения…",
    "Продовження додатка…",
    "Renewing app…",
);
const MSG_SESSION: LiveMessage = LiveMessage(
    "Нужен вход Apple Account: сессия не восстановлена.",
    "Потрібен вхід Apple Account: сесію не відновлено.",
    "Apple Account sign-in required: session was not restored.",
);
const MSG_DEVICE: LiveMessage = LiveMessage(
    "iPhone не подключён по USB. Продление ждёт устройства.",
    "iPhone не підключено через USB. Продовження чекає на пристрій.",
    "iPhone is not connected over USB. Waiting for the device.",
);
const MSG_BLOCKED: LiveMessage = LiveMessage(
    "Предыдущая установка не подтверждена. Проверьте iPhone и разрешите повтор.",
    "Попереднє встановлення не підтверджено. Перевірте iPhone і дозвольте повтор.",
    "Previous installation is unconfirmed. Check the iPhone and allow a retry.",
);
const MSG_PLAN: LiveMessage = LiveMessage(
    "Список автопродления недоступен или повреждён. Сбросьте список.",
    "Список автопродовження недоступний або пошкоджений. Скиньте список.",
    "The renewal list is unavailable or damaged. Reset the list.",
);
const MSG_SAVE: LiveMessage = LiveMessage(
    "Не удалось сохранить состояние автопродления.",
    "Не вдалося зберегти стан автопродовження.",
    "Could not save automatic renewal state.",
);

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Succeeded,
    Failed,
    Blocked,
}

fn default_true() -> bool {
    true
}

fn default_schema() -> u8 {
    1
}

fn default_renew_before() -> u64 {
    48
}

fn default_check_interval() -> u64 {
    15
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackedApp {
    pub id: String,
    pub bundle_id: String,
    pub name: String,
    pub version: String,
    pub device_udid: String,
    pub ipa_sha256: String,
    #[serde(default)]
    pub profile_expires_at: Option<u64>,
    #[serde(default)]
    pub last_renewed_at: Option<u64>,
    #[serde(default)]
    pub last_checked_at: Option<u64>,
    #[serde(default)]
    pub last_attempt_at: Option<u64>,
    #[serde(default)]
    pub last_outcome: Option<Outcome>,
    #[serde(default)]
    pub last_error_code: Option<String>,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    #[serde(default = "default_schema")]
    pub schema: u8,
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_renew_before")]
    pub renew_before_hours: u64,
    #[serde(default = "default_check_interval")]
    pub check_interval_minutes: u64,
    #[serde(default)]
    pub apps: Vec<TrackedApp>,
}

impl Default for Plan {
    fn default() -> Self {
        Self {
            schema: 1,
            enabled: false,
            renew_before_hours: default_renew_before(),
            check_interval_minutes: default_check_interval(),
            apps: Vec::new(),
        }
    }
}

#[derive(Clone)]
pub struct Live {
    pub scheduler: &'static str,
    pub message: LiveMessage,
    pub current_app: Option<String>,
    pub last_check_at: Option<u64>,
    pub next_check_at: Option<u64>,
}

impl Default for Live {
    fn default() -> Self {
        Self {
            scheduler: "inactive",
            message: MSG_INACTIVE,
            current_app: None,
            last_check_at: None,
            next_check_at: None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct ManualInstall {
    pub device_udid: String,
    pub bundle_id: String,
    pub ipa_sha256: String,
    pub installed_at: u64,
    pub profile_expires_at: Option<u64>,
}

#[derive(Default)]
pub struct PlanState {
    pub plan: Plan,
    pub live: Live,
    pub load_error: Option<LiveMessage>,
    pub last_restore_attempt_at: Option<u64>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RenewalStatus {
    pub enabled: bool,
    pub renew_before_hours: u64,
    pub check_interval_minutes: u64,
    pub scheduler: &'static str,
    pub scheduler_message: &'static str,
    pub current_app: Option<String>,
    pub last_check_at: Option<u64>,
    pub next_check_at: Option<u64>,
    pub autostart: bool,
    pub apps: Vec<TrackedApp>,
}

fn plan_error() -> AppError {
    AppError::new(
        "renewal_plan",
        i18n::pick(
            "Список автопродления повреждён или недоступен. Сбросьте список и добавьте приложение заново.",
            "Список автопродовження пошкоджений або недоступний. Скиньте список і додайте додаток знову.",
            "The automatic renewal list is damaged or unavailable. Reset the list and add the app again.",
        ),
    )
}

pub(crate) fn current_time_ms() -> u64 {
    now_ms()
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|value| value.as_millis() as u64)
        .unwrap_or(0)
}

pub fn plan_path(directory: &Path) -> PathBuf {
    directory.join("renewal.json")
}

pub fn tracked_id(device_udid: &str, bundle_id: &str) -> String {
    format!(
        "{:x}",
        Sha256::digest(format!("{device_udid}\n{bundle_id}").as_bytes())
    )
}

fn valid_sha256(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit())
}

fn valid_bundle_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 255
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
}

fn valid_device_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 256
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

fn valid_text(value: &str, max: usize) -> bool {
    value.len() <= max && !value.chars().any(char::is_control)
}

fn valid_error_code(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn validate_plan(plan: &Plan) -> Result<(), AppError> {
    if plan.schema != 1
        || !(MIN_RENEW_BEFORE_HOURS..=MAX_RENEW_BEFORE_HOURS).contains(&plan.renew_before_hours)
        || !(MIN_CHECK_INTERVAL_MINUTES..=MAX_CHECK_INTERVAL_MINUTES)
            .contains(&plan.check_interval_minutes)
        || plan.apps.len() > MAX_APPS
    {
        return Err(plan_error());
    }
    let now = now_ms();
    let latest = now.saturating_add(10 * 365 * 24 * 60 * 60 * 1000);
    let mut ids = HashSet::new();
    for app in &plan.apps {
        if !valid_sha256(&app.ipa_sha256)
            || !valid_bundle_id(&app.bundle_id)
            || !valid_device_id(&app.device_udid)
            || !valid_text(&app.name, 256)
            || !valid_text(&app.version, 64)
            || app.id != tracked_id(&app.device_udid, &app.bundle_id)
            || !ids.insert(app.id.as_str())
            || app
                .last_error_code
                .as_deref()
                .is_some_and(|code| !valid_error_code(code))
        {
            return Err(plan_error());
        }
        for stamp in [
            app.profile_expires_at,
            app.last_renewed_at,
            app.last_checked_at,
            app.last_attempt_at,
        ]
        .into_iter()
        .flatten()
        {
            if stamp == 0 || stamp > latest {
                return Err(plan_error());
            }
        }
    }
    Ok(())
}

pub fn load_plan(directory: &Path) -> Result<Plan, AppError> {
    let path = plan_path(directory);
    let bytes = match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Plan::default()),
        Err(_) => return Err(plan_error()),
    };
    if bytes.is_empty() || bytes.len() > MAX_PLAN_BYTES {
        return Err(plan_error());
    }
    let plan: Plan = serde_json::from_slice(&bytes).map_err(|_| plan_error())?;
    validate_plan(&plan)?;
    Ok(plan)
}

pub fn save_plan(directory: &Path, plan: &Plan) -> Result<(), AppError> {
    validate_plan(plan)?;
    std::fs::create_dir_all(directory).map_err(|_| plan_error())?;
    let metadata = std::fs::symlink_metadata(directory).map_err(|_| plan_error())?;
    if !metadata.is_dir() || metadata.file_type().is_symlink() {
        return Err(plan_error());
    }
    let bytes = serde_json::to_vec_pretty(plan).map_err(|_| plan_error())?;
    if bytes.is_empty() || bytes.len() > MAX_PLAN_BYTES {
        return Err(plan_error());
    }
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|value| value.as_nanos())
        .unwrap_or(0);
    let temporary = directory.join(format!(".renewal-{}-{stamp}.tmp", std::process::id()));
    let result = (|| {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)
            .map_err(|_| plan_error())?;
        file.write_all(&bytes).map_err(|_| plan_error())?;
        file.sync_all().map_err(|_| plan_error())?;
        drop(file);
        std::fs::rename(&temporary, plan_path(directory)).map_err(|_| plan_error())
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    result
}

pub fn due(app: &TrackedApp, now: u64, renew_before_hours: u64) -> bool {
    if !app.enabled {
        return false;
    }
    if let Some(attempt) = app.last_attempt_at
        && now < attempt.saturating_add(FAILURE_RETRY_MINUTES * 60_000)
    {
        return false;
    }
    // A successful renewal installs a fresh profile. Never reinstall on every tick
    // just because the configured renewal window is as long as the profile itself
    // or because the expiry query failed after the install.
    if app.last_outcome == Some(Outcome::Succeeded)
        && let Some(renewed) = app.last_renewed_at
        && now < renewed.saturating_add(SUCCESS_COOLDOWN_HOURS * 3_600_000)
    {
        return false;
    }
    match app.profile_expires_at {
        Some(expiry) => now.saturating_add(renew_before_hours.saturating_mul(3_600_000)) >= expiry,
        None => match app.last_renewed_at {
            Some(last) => now >= last.saturating_add(UNKNOWN_EXPIRY_COOLDOWN_HOURS * 3_600_000),
            None => true,
        },
    }
}

pub fn status(state: &Runtime) -> RenewalStatus {
    let value = state
        .renewal
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let error = value.load_error.is_some();
    RenewalStatus {
        enabled: value.plan.enabled,
        renew_before_hours: value.plan.renew_before_hours,
        check_interval_minutes: value.plan.check_interval_minutes,
        scheduler: if error { "error" } else { value.live.scheduler },
        scheduler_message: if error {
            MSG_PLAN.text()
        } else {
            value.live.message.text()
        },
        current_app: if error {
            None
        } else {
            value.live.current_app.clone()
        },
        last_check_at: value.live.last_check_at,
        next_check_at: value.live.next_check_at,
        autostart: autostart::enabled().unwrap_or(false),
        apps: value.plan.apps.clone(),
    }
}

pub fn emit(app: &AppHandle, state: &Runtime) {
    let _ = app.emit("renewal-status", status(state));
}

fn set_live(
    state: &Runtime,
    scheduler: &'static str,
    message: LiveMessage,
    current_app: Option<String>,
    last_check_at: Option<u64>,
    next_check_at: Option<u64>,
) {
    let mut value = state
        .renewal
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    value.live.scheduler = scheduler;
    value.live.message = message;
    value.live.current_app = current_app;
    if last_check_at.is_some() {
        value.live.last_check_at = last_check_at;
    }
    value.live.next_check_at = next_check_at;
}

fn update_app(state: &Runtime, id: &str, change: impl FnOnce(&mut TrackedApp)) -> bool {
    let mut value = state
        .renewal
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    match value.plan.apps.iter_mut().find(|app| app.id == id) {
        Some(app) => {
            change(app);
            true
        }
        None => false,
    }
}

fn persist(app: &AppHandle, state: &Runtime) -> Result<(), AppError> {
    let directory = data_directory(app)?;
    // Keep the plan lock across the write so a command cannot replace the file with
    // a snapshot that lacks a just-recorded renewal result.
    let value = state
        .renewal
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    save_plan(&directory, &value.plan)
}

fn mark_failure(state: &Runtime, id: &str, code: &'static str, now: u64) -> bool {
    update_app(state, id, |app| {
        app.last_outcome = Some(Outcome::Failed);
        app.last_error_code = Some(code.to_string());
        app.last_attempt_at = Some(now);
        app.last_checked_at = Some(now);
    })
}

fn mark_blocked(state: &Runtime, id: &str, now: u64) -> bool {
    update_app(state, id, |app| {
        app.last_outcome = Some(Outcome::Blocked);
        app.last_error_code = Some("install_reconciliation_required".to_string());
        app.last_attempt_at = Some(now);
        app.last_checked_at = Some(now);
    })
}

pub async fn profile_expiry(signer: &mut Signer, bundle_id: &str) -> Result<Option<u64>, AppError> {
    let team = signer.get_team().await.map_err(AppError::from)?;
    let expected = format!("{bundle_id}.{}", team.team_id);
    let listed = signer
        .get_dev_session()
        .list_app_ids(&team, None)
        .await
        .map_err(AppError::from)?;
    let Some(app_id) = listed
        .app_ids
        .iter()
        .find(|app| app.identifier == expected)
        .or_else(|| {
            listed
                .app_ids
                .iter()
                .find(|app| app.identifier == bundle_id)
        })
        .cloned()
    else {
        return Ok(None);
    };
    let profile = signer
        .get_dev_session()
        .download_team_provisioning_profile(&team, &app_id, None)
        .await
        .map_err(AppError::from)?;
    let expiry: SystemTime = profile.date_expire.into();
    let millis = expiry
        .duration_since(UNIX_EPOCH)
        .map_err(|_| {
            AppError::new(
                "profile_query",
                i18n::pick(
                    "Не удалось получить срок профиля из Apple. Проверьте сессию и сеть.",
                    "Не вдалося отримати термін профілю з Apple. Перевірте сесію та мережу.",
                    "Could not get the provisioning profile expiration from Apple. Check your session and network.",
                ),
            )
        })?
        .as_millis();
    Ok(Some(millis as u64))
}

fn parse_device_profile_expiry(raw: &[u8], bundle_id: &str) -> Option<u64> {
    let start = raw
        .windows(5)
        .position(|window| window == b"<?xml")
        .or_else(|| raw.windows(6).position(|window| window == b"<plist"))?;
    let end_rel = raw[start..]
        .windows(8)
        .position(|window| window == b"</plist>")?;
    let xml = &raw[start..start + end_rel + 8];
    let value = plist::Value::from_reader(std::io::Cursor::new(xml)).ok()?;
    let dict = value.as_dictionary()?;
    let app_identifier = dict
        .get("Entitlements")
        .and_then(plist::Value::as_dictionary)
        .and_then(|entitlements| entitlements.get("application-identifier"))
        .and_then(plist::Value::as_string)?;
    let (team_prefix, rest) = app_identifier.split_once('.')?;
    if team_prefix.is_empty() || (rest != bundle_id && rest != format!("{bundle_id}.{team_prefix}"))
    {
        return None;
    }
    let expiration = dict.get("ExpirationDate")?.as_date()?;
    let system_time: SystemTime = expiration.into();
    let millis = system_time.duration_since(UNIX_EPOCH).ok()?.as_millis();
    Some(millis as u64)
}

pub async fn profile_expiry_on_device(provider: &UsbmuxdProvider, bundle_id: &str) -> Option<u64> {
    let work = async {
        let mut misagent = MisagentClient::connect(provider).await.ok()?;
        let profiles = misagent.copy_all().await.ok()?;
        profiles
            .iter()
            .filter_map(|raw| parse_device_profile_expiry(raw, bundle_id))
            .max()
    };
    tokio::time::timeout(Duration::from_secs(20), work)
        .await
        .ok()
        .flatten()
}

async fn resolve_expiry(
    signer: &mut Signer,
    provider: &UsbmuxdProvider,
    bundle_id: &str,
) -> Option<u64> {
    if let Ok(Ok(Some(expiry))) =
        tokio::time::timeout(PROFILE_QUERY_TIMEOUT, profile_expiry(signer, bundle_id)).await
    {
        return Some(expiry);
    }
    profile_expiry_on_device(provider, bundle_id).await
}

/// Called after a successful manual install. If the exact app is already tracked,
/// record the fresh profile expiry and the successful renewal result.
pub async fn note_install_success(
    app: &AppHandle,
    signer: &mut Signer,
    provider: &UsbmuxdProvider,
    device_udid: &str,
    bundle_id: &str,
    sha256: &str,
) -> Option<u64> {
    let state = app.state::<Runtime>();
    let id = tracked_id(device_udid, bundle_id);
    let tracked = {
        let value = state
            .renewal
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        value
            .plan
            .apps
            .iter()
            .any(|tracked| tracked.id == id && tracked.ipa_sha256 == sha256)
    };
    if !tracked {
        return None;
    }
    let expiry = resolve_expiry(signer, provider, bundle_id).await;
    let now = now_ms();
    let changed = update_app(&state, &id, |tracked| {
        tracked.last_renewed_at = Some(now);
        tracked.last_attempt_at = Some(now);
        tracked.last_checked_at = Some(now);
        tracked.profile_expires_at = expiry;
        tracked.last_outcome = Some(Outcome::Succeeded);
        tracked.last_error_code = None;
    });
    if changed {
        let _ = persist(app, &state);
        emit(app, &state);
    }
    expiry
}

fn apply_manual_install(app: &mut TrackedApp, manual: &ManualInstall, checked_at: u64) {
    if app.device_udid != manual.device_udid
        || app.bundle_id != manual.bundle_id
        || app.ipa_sha256 != manual.ipa_sha256
    {
        return;
    }
    app.last_renewed_at = Some(manual.installed_at);
    app.last_attempt_at = Some(manual.installed_at);
    app.last_checked_at = Some(checked_at);
    app.last_outcome = Some(Outcome::Succeeded);
    app.last_error_code = None;
    if app.profile_expires_at.is_none() {
        app.profile_expires_at = manual.profile_expires_at;
    }
}

enum AttemptOutcome {
    Succeeded {
        completed_at: u64,
        expiry: Option<u64>,
    },
    Blocked {
        at: u64,
        error: AppError,
    },
    Failed {
        at: u64,
        error: AppError,
    },
}

fn apply_attempt_outcome(app: &mut TrackedApp, outcome: &AttemptOutcome) {
    match outcome {
        AttemptOutcome::Succeeded {
            completed_at,
            expiry,
        } => {
            app.last_renewed_at = Some(*completed_at);
            app.last_attempt_at = Some(*completed_at);
            app.last_checked_at = Some(*completed_at);
            app.profile_expires_at = *expiry;
            app.last_outcome = Some(Outcome::Succeeded);
            app.last_error_code = None;
        }
        AttemptOutcome::Blocked { at, .. } => {
            app.last_outcome = Some(Outcome::Blocked);
            app.last_error_code = Some("install_reconciliation_required".to_string());
            app.last_attempt_at = Some(*at);
            app.last_checked_at = Some(*at);
        }
        AttemptOutcome::Failed { at, error } => {
            app.last_outcome = Some(Outcome::Failed);
            app.last_error_code = Some(error.code.to_string());
            app.last_attempt_at = Some(*at);
            app.last_checked_at = Some(*at);
        }
    }
}

fn upsert_tracked_app(
    plan: &mut Plan,
    device_udid: &str,
    info: &ipa::IpaInfo,
    expiry: Option<u64>,
    manual: Option<&ManualInstall>,
    checked_at: u64,
    enable_plan: bool,
) -> Result<String, AppError> {
    let id = tracked_id(device_udid, &info.bundle_id);
    if let Some(existing) = plan.apps.iter_mut().find(|app| app.id == id) {
        existing.name = info.name.clone();
        existing.version = info.version.clone();
        existing.ipa_sha256 = info.sha256.clone();
        existing.enabled = true;
        if let Some(expiry) = expiry {
            existing.profile_expires_at = Some(expiry);
        }
        if let Some(manual) = manual {
            apply_manual_install(existing, manual, checked_at);
        }
    } else {
        if plan.apps.len() >= MAX_APPS {
            return Err(AppError::new(
                "renewal_limit",
                i18n::pick(
                    "Достигнут предел отслеживаемых приложений.",
                    "Досягнуто ліміту відстежуваних додатків.",
                    "Tracked apps limit reached.",
                ),
            ));
        }
        let mut tracked = TrackedApp {
            id: id.clone(),
            bundle_id: info.bundle_id.clone(),
            name: info.name.clone(),
            version: info.version.clone(),
            device_udid: device_udid.to_string(),
            ipa_sha256: info.sha256.clone(),
            profile_expires_at: expiry,
            last_renewed_at: None,
            last_checked_at: None,
            last_attempt_at: None,
            last_outcome: None,
            last_error_code: None,
            enabled: true,
        };
        if let Some(manual) = manual {
            apply_manual_install(&mut tracked, manual, checked_at);
        }
        plan.apps.push(tracked);
    }
    if enable_plan {
        plan.enabled = true;
    }
    Ok(id)
}

fn err_app_not_found() -> AppError {
    AppError::new(
        "renewal_app",
        i18n::pick(
            "Приложение не найдено в списке автопродления. Обновите состояние.",
            "Додаток не знайдено у списку автопродовження. Оновіть стан.",
            "The app was not found in the renewal list. Refresh state.",
        ),
    )
}

fn err_not_logged_in() -> AppError {
    AppError::new(
        "not_logged_in",
        i18n::pick(
            "Сначала выполните вход Apple Account.",
            "Спочатку виконайте вхід Apple Account.",
            "Sign in to your Apple Account first.",
        ),
    )
}

fn err_ipa_verify() -> AppError {
    AppError::new(
        "invalid_ipa",
        i18n::pick(
            "Не удалось проверить копию IPA.",
            "Не вдалося перевірити копію IPA.",
            "Could not verify the IPA copy.",
        ),
    )
}

fn err_ipa_archive() -> AppError {
    AppError::new(
        "renewal_ipa",
        i18n::pick(
            "Не удалось сохранить копию IPA.",
            "Не вдалося зберегти копію IPA.",
            "Could not save the IPA copy.",
        ),
    )
}

fn err_device_disconnected() -> AppError {
    AppError::new(
        "device",
        i18n::pick(
            "Выбранный iPhone не подключён. Подключите его по USB и разблокируйте.",
            "Вибраний iPhone не підключено. Підключіть його через USB і розблокуйте.",
            "The selected iPhone is not connected. Connect it via USB and unlock it.",
        ),
    )
}

fn select_tracked_for_cli(plan: &Plan, filter: Option<&str>) -> Result<TrackedApp, AppError> {
    match filter.map(str::trim).filter(|value| !value.is_empty()) {
        Some(needle) => {
            if let Some(exact) = plan.apps.iter().find(|app| app.id == needle) {
                return Ok(exact.clone());
            }
            let by_bundle: Vec<&TrackedApp> = plan
                .apps
                .iter()
                .filter(|app| app.bundle_id == needle)
                .collect();
            match by_bundle.as_slice() {
                [single] => Ok((*single).clone()),
                _ => Err(AppError::new(
                    "renewal_app",
                    i18n::pick(
                        "Приложение не найдено в списке автопродления или найдено на нескольких iPhone.",
                        "Додаток не знайдено у списку автопродовження або знайдено на кількох iPhone.",
                        "The app was not found in the renewal list or exists on multiple iPhones.",
                    ),
                )),
            }
        }
        None => match plan.apps.as_slice() {
            [single] => Ok(single.clone()),
            _ => Err(AppError::new(
                "renewal_app",
                i18n::pick(
                    "Укажите идентификатор или bundleId отслеживаемого приложения.",
                    "Вкажіть ідентифікатор або bundleId відстежуваного додатка.",
                    "Specify the id or bundleId of the tracked app.",
                ),
            )),
        },
    }
}

async fn execute_tracked_install(
    signer: &mut Signer,
    provider: &UsbmuxdProvider,
    journal: &Path,
    ipa_path: PathBuf,
    tracked: &TrackedApp,
) -> AttemptOutcome {
    match crate::sign_and_install(
        signer,
        provider,
        journal,
        ipa_path,
        &tracked.ipa_sha256,
        &tracked.device_udid,
        &tracked.bundle_id,
    )
    .await
    {
        Ok(_) => AttemptOutcome::Succeeded {
            expiry: resolve_expiry(signer, provider, &tracked.bundle_id).await,
            completed_at: now_ms(),
        },
        Err(error) => {
            let at = now_ms();
            if error.is_install_gate_block() {
                AttemptOutcome::Blocked { at, error }
            } else {
                AttemptOutcome::Failed { at, error }
            }
        }
    }
}

pub async fn initialize(app: AppHandle) {
    let state = app.state::<Runtime>();
    let directory = data_directory(&app).ok();
    let loaded = match directory.clone() {
        Some(directory) => tauri::async_runtime::spawn_blocking(move || load_plan(&directory))
            .await
            .ok()
            .and_then(Result::ok),
        None => None,
    };
    {
        let mut value = state
            .renewal
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        match loaded {
            Some(plan) => {
                value.plan = plan;
                value.load_error = None;
            }
            None => value.load_error = Some(MSG_PLAN),
        }
        value.live = Live::default();
        value.live.next_check_at = Some(now_ms().saturating_add(30_000));
    }
    emit(&app, &state);
    restore_session(&app).await;
    scheduler(app).await;
}

async fn restore_session(app: &AppHandle) {
    let state = app.state::<Runtime>();
    let _busy = state.busy.lock().await;
    restore_session_unlocked(app).await;
}

async fn restore_session_unlocked(app: &AppHandle) {
    let state = app.state::<Runtime>();
    {
        let mut value = state
            .renewal
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        value.last_restore_attempt_at = Some(now_ms());
    }
    if state.signer.lock().await.is_some() {
        return;
    }
    let stored = session::stored_async().await.unwrap_or(false);
    let loaded = session::load_record_async().await;
    match loaded {
        Ok(Some(record)) => {
            let email = record.email.clone();
            {
                let mut view = state
                    .session
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                *view = session::SessionView {
                    status: "restoring",
                    email: Some(email.clone()),
                    stored: true,
                };
            }
            session::emit(app, &state);
            match session::restore_signer(record).await {
                Ok(signer) => {
                    *state.signer.lock().await = Some(signer);
                    let mut view = state
                        .session
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    *view = session::SessionView {
                        status: "active",
                        email: Some(email),
                        stored: true,
                    };
                }
                Err(_) => {
                    let mut view = state
                        .session
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    *view = session::SessionView {
                        status: "failed",
                        email: Some(email),
                        stored: true,
                    };
                }
            }
        }
        Ok(None) => {
            let mut view = state
                .session
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            *view = session::SessionView::default();
        }
        Err(_) => {
            let mut view = state
                .session
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            *view = session::SessionView {
                status: "failed",
                email: None,
                stored,
            };
        }
    }
    session::emit(app, &state);
}

pub async fn scheduler(app: AppHandle) {
    loop {
        let state = app.state::<Runtime>();
        let next = state
            .renewal
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .live
            .next_check_at;
        let wait = next
            .map(|value| value.saturating_sub(now_ms()))
            .unwrap_or(1_000)
            .clamp(1_000, 300_000);
        tokio::select! {
            _ = tokio::time::sleep(Duration::from_millis(wait)) => {}
            _ = state.renewal_kick.notified() => {}
        }
        tick(&app).await;
    }
}

async fn tick(app: &AppHandle) {
    let state = app.state::<Runtime>();
    let _busy = match state.busy.try_lock() {
        Ok(guard) => guard,
        Err(_) => {
            // Another operation owns the device/signer. Recheck later instead of
            // spinning on an already elapsed deadline.
            let mut value = state
                .renewal
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            value.live.next_check_at = Some(now_ms().saturating_add(30_000));
            return;
        }
    };
    let now = now_ms();
    let (plan, load_error) = {
        let value = state
            .renewal
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        (value.plan.clone(), value.load_error.is_some())
    };
    let interval = plan.check_interval_minutes.saturating_mul(60_000);
    let next = now.saturating_add(interval);
    if load_error {
        set_live(&state, "error", MSG_PLAN, None, Some(now), Some(next));
        emit(app, &state);
        return;
    }
    if !plan.enabled {
        set_live(
            &state,
            "inactive",
            MSG_INACTIVE,
            None,
            Some(now),
            Some(next),
        );
        emit(app, &state);
        return;
    }
    if plan.apps.iter().all(|app| !app.enabled) {
        set_live(&state, "inactive", MSG_NO_APPS, None, Some(now), Some(next));
        emit(app, &state);
        return;
    }
    let due_apps: Vec<TrackedApp> = plan
        .apps
        .iter()
        .filter(|app| due(app, now, plan.renew_before_hours))
        .cloned()
        .collect();
    if due_apps.is_empty() {
        set_live(&state, "waiting", MSG_WAITING, None, Some(now), Some(next));
        emit(app, &state);
        return;
    }
    set_live(&state, "checking", MSG_CHECKING, None, None, None);
    emit(app, &state);
    let devices = match device::list().await {
        Ok(devices) => devices,
        Err(_) => {
            set_live(
                &state,
                "device_unavailable",
                MSG_DEVICE,
                None,
                Some(now),
                Some(now.saturating_add(120_000)),
            );
            emit(app, &state);
            return;
        }
    };
    if !due_apps.iter().any(|tracked| {
        devices
            .iter()
            .any(|device| device.udid == tracked.device_udid)
    }) {
        set_live(
            &state,
            "device_unavailable",
            MSG_DEVICE,
            None,
            Some(now),
            Some(now.saturating_add(120_000)),
        );
        emit(app, &state);
        return;
    }
    if state.signer.lock().await.is_none() {
        let last_restore = state
            .renewal
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .last_restore_attempt_at;
        let can_retry_restore = session::stored_async().await.unwrap_or(false)
            && last_restore.is_none_or(|stamp| now >= stamp.saturating_add(15 * 60_000));
        if can_retry_restore {
            restore_session_unlocked(app).await;
        }
    }
    if state.signer.lock().await.is_none() {
        set_live(
            &state,
            "session_required",
            MSG_SESSION,
            None,
            Some(now),
            Some(next),
        );
        emit(app, &state);
        return;
    }
    let Ok(directory) = data_directory(app) else {
        set_live(&state, "error", MSG_SAVE, None, Some(now), Some(next));
        emit(app, &state);
        return;
    };
    let archive_directory = archive::directory(&directory);
    let journal = directory.join("install-effects");
    let mut changed = false;
    let mut stopped = false;
    let mut final_kind = ("waiting", MSG_WAITING, None);
    for tracked in due_apps {
        if stopped {
            break;
        }
        if !devices
            .iter()
            .any(|device| device.udid == tracked.device_udid)
        {
            final_kind = ("device_unavailable", MSG_DEVICE, Some(tracked.name.clone()));
            continue;
        }
        if InstallEffect::ensure_available(&journal, &tracked.device_udid).is_err() {
            changed |= mark_blocked(&state, &tracked.id, now);
            final_kind = ("blocked", MSG_BLOCKED, Some(tracked.name.clone()));
            continue;
        }
        let path = match archive::verify(&archive_directory, &tracked.ipa_sha256) {
            Ok(path) => path,
            Err(_) => {
                changed |= mark_failure(&state, &tracked.id, "renewal_ipa", now);
                continue;
            }
        };
        set_live(
            &state,
            "renewing",
            MSG_RENEWING,
            Some(tracked.name.clone()),
            None,
            None,
        );
        emit(app, &state);
        let provider = match device::provider(&tracked.device_udid).await {
            Ok(provider) => provider,
            Err(_) => {
                changed |= mark_failure(&state, &tracked.id, "device", now);
                continue;
            }
        };
        let mut guard = state.signer.lock().await;
        let Some(signer) = guard.as_mut() else {
            break;
        };
        let outcome = execute_tracked_install(signer, &provider, &journal, path, &tracked).await;
        changed |= update_app(&state, &tracked.id, |app| {
            apply_attempt_outcome(app, &outcome);
        });
        match outcome {
            AttemptOutcome::Succeeded { .. } => {}
            AttemptOutcome::Blocked { .. } => {
                final_kind = ("blocked", MSG_BLOCKED, Some(tracked.name.clone()));
                stopped = true;
            }
            AttemptOutcome::Failed { error, .. } => {
                if error.is_session_invalid() {
                    *guard = None;
                    session::mark_inactive(app, &state);
                    final_kind = ("session_required", MSG_SESSION, Some(tracked.name.clone()));
                    stopped = true;
                }
            }
        }
    }
    let finished = now_ms();
    let next_after = finished.saturating_add(interval);
    if changed && persist(app, &state).is_err() {
        set_live(
            &state,
            "error",
            MSG_SAVE,
            None,
            Some(finished),
            Some(next_after),
        );
        emit(app, &state);
        return;
    }
    set_live(
        &state,
        final_kind.0,
        final_kind.1,
        final_kind.2,
        Some(finished),
        Some(next_after),
    );
    emit(app, &state);
}

fn require_tracked(state: &Runtime, id: &str) -> Result<TrackedApp, AppError> {
    state
        .renewal
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .plan
        .apps
        .iter()
        .find(|app| app.id == id)
        .cloned()
        .ok_or_else(err_app_not_found)
}

#[tauri::command]
pub fn renewal_status(state: State<'_, Runtime>) -> RenewalStatus {
    status(&state)
}

#[tauri::command]
pub fn set_renewal_settings(
    app: AppHandle,
    state: State<'_, Runtime>,
    enabled: bool,
    renew_before_hours: u64,
    check_interval_minutes: u64,
) -> Result<RenewalStatus, AppError> {
    if !(MIN_RENEW_BEFORE_HOURS..=MAX_RENEW_BEFORE_HOURS).contains(&renew_before_hours)
        || !(MIN_CHECK_INTERVAL_MINUTES..=MAX_CHECK_INTERVAL_MINUTES)
            .contains(&check_interval_minutes)
    {
        return Err(plan_error());
    }
    let directory = data_directory(&app)?;
    {
        let mut value = state
            .renewal
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if value.load_error.is_some() {
            return Err(plan_error());
        }
        value.plan.enabled = enabled;
        value.plan.renew_before_hours = renew_before_hours;
        value.plan.check_interval_minutes = check_interval_minutes;
        save_plan(&directory, &value.plan)?;
    }
    set_live(
        &state,
        if enabled { "waiting" } else { "inactive" },
        if enabled { MSG_WAITING } else { MSG_INACTIVE },
        None,
        None,
        Some(now_ms()),
    );
    state.renewal_kick.notify_one();
    emit(&app, &state);
    Ok(status(&state))
}

#[tauri::command]
pub fn set_tracked_app_enabled(
    app: AppHandle,
    state: State<'_, Runtime>,
    id: String,
    enabled: bool,
) -> Result<RenewalStatus, AppError> {
    let directory = data_directory(&app)?;
    {
        let mut value = state
            .renewal
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if value.load_error.is_some() {
            return Err(plan_error());
        }
        let app = value
            .plan
            .apps
            .iter_mut()
            .find(|app| app.id == id)
            .ok_or_else(err_app_not_found)?;
        app.enabled = enabled;
        save_plan(&directory, &value.plan)?;
    }
    if enabled {
        set_live(&state, "waiting", MSG_WAITING, None, None, Some(now_ms()));
        state.renewal_kick.notify_one();
    }
    emit(&app, &state);
    Ok(status(&state))
}

#[tauri::command]
pub async fn track_current_app(
    app: AppHandle,
    state: State<'_, Runtime>,
) -> Result<RenewalStatus, AppError> {
    let _busy = state.busy.try_lock().map_err(|_| AppError::busy())?;
    let udid = state
        .selected_device
        .lock()
        .map_err(|_| AppError::busy())?
        .clone()
        .ok_or_else(|| {
            AppError::new(
                "device_selection",
                i18n::pick(
                    "Сначала выберите iPhone.",
                    "Спочатку виберіть iPhone.",
                    "Select an iPhone first.",
                ),
            )
        })?;
    let staged = state
        .selected_ipa
        .lock()
        .map_err(|_| AppError::busy())?
        .clone()
        .ok_or_else(|| {
            AppError::new(
                "ipa_selection",
                i18n::pick(
                    "Сначала выберите IPA.",
                    "Спочатку виберіть IPA.",
                    "Select an IPA first.",
                ),
            )
        })?;
    if state.signer.lock().await.is_none() {
        return Err(err_not_logged_in());
    }
    let info = staged.info().clone();
    let check = staged.clone();
    tauri::async_runtime::spawn_blocking(move || check.verify())
        .await
        .map_err(|_| err_ipa_verify())??;
    let directory = data_directory(&app)?;
    let archive_directory = archive::directory(&directory);
    let source = info.path.clone();
    let sha256 = info.sha256.clone();
    tauri::async_runtime::spawn_blocking(move || {
        archive::ensure(&archive_directory, &source, &sha256)
    })
    .await
    .map_err(|_| err_ipa_archive())??;
    let expiry = {
        let mut guard = state.signer.lock().await;
        let signer = guard.as_mut().ok_or_else(err_not_logged_in)?;
        let portal = tokio::time::timeout(
            PROFILE_QUERY_TIMEOUT,
            profile_expiry(signer, &info.bundle_id),
        )
        .await
        .ok()
        .and_then(Result::ok)
        .flatten();
        match portal {
            Some(value) => Some(value),
            None => match device::provider(&udid).await {
                Ok(provider) => profile_expiry_on_device(&provider, &info.bundle_id).await,
                Err(_) => None,
            },
        }
    };
    let now = now_ms();
    let manual = state
        .last_manual_install
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone();
    let keep: HashSet<String>;
    {
        let mut value = state
            .renewal
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if value.load_error.is_some() {
            return Err(plan_error());
        }
        let mut next_plan = value.plan.clone();
        upsert_tracked_app(
            &mut next_plan,
            &udid,
            &info,
            expiry,
            manual.as_ref(),
            now,
            true,
        )?;
        save_plan(&directory, &next_plan)?;
        value.plan = next_plan;
        keep = value
            .plan
            .apps
            .iter()
            .map(|app| app.ipa_sha256.clone())
            .collect();
    }
    let cleanup_directory = archive::directory(&directory);
    tauri::async_runtime::spawn_blocking(move || archive::cleanup(&cleanup_directory, &keep))
        .await
        .ok();
    set_live(&state, "waiting", MSG_WAITING, None, None, Some(now));
    state.renewal_kick.notify_one();
    emit(&app, &state);
    Ok(status(&state))
}

#[tauri::command]
pub async fn untrack_app(
    app: AppHandle,
    state: State<'_, Runtime>,
    id: String,
) -> Result<RenewalStatus, AppError> {
    // The busy guard prevents deleting an archived IPA while a renewal is reading it.
    let _busy = state.busy.try_lock().map_err(|_| AppError::busy())?;
    let directory = data_directory(&app)?;
    let keep: HashSet<String>;
    {
        let mut value = state
            .renewal
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if value.load_error.is_some() {
            return Err(plan_error());
        }
        value.plan.apps.retain(|app| app.id != id);
        save_plan(&directory, &value.plan)?;
        keep = value
            .plan
            .apps
            .iter()
            .map(|app| app.ipa_sha256.clone())
            .collect();
    }
    let cleanup_directory = archive::directory(&directory);
    tauri::async_runtime::spawn_blocking(move || archive::cleanup(&cleanup_directory, &keep))
        .await
        .ok();
    emit(&app, &state);
    Ok(status(&state))
}

#[tauri::command]
pub async fn renew_now(
    app: AppHandle,
    state: State<'_, Runtime>,
    id: String,
) -> Result<RenewalStatus, AppError> {
    let _busy = state.busy.try_lock().map_err(|_| AppError::busy())?;
    let tracked = require_tracked(&state, &id)?;
    let directory = data_directory(&app)?;
    let journal = directory.join("install-effects");
    if InstallEffect::ensure_available(&journal, &tracked.device_udid).is_err() {
        mark_blocked(&state, &tracked.id, now_ms());
        let _ = persist(&app, &state);
        emit(&app, &state);
        return Err(operation::reconciliation_required());
    }
    let path = archive::verify(&archive::directory(&directory), &tracked.ipa_sha256)?;
    let devices = device::list().await?;
    if !devices
        .iter()
        .any(|device| device.udid == tracked.device_udid)
    {
        return Err(err_device_disconnected());
    }
    let provider = device::provider(&tracked.device_udid).await?;
    let mut guard = state.signer.lock().await;
    let signer = guard.as_mut().ok_or_else(err_not_logged_in)?;
    set_live(
        &state,
        "renewing",
        MSG_RENEWING,
        Some(tracked.name.clone()),
        None,
        None,
    );
    emit(&app, &state);
    let outcome = execute_tracked_install(signer, &provider, &journal, path, &tracked).await;
    update_app(&state, &tracked.id, |app| {
        apply_attempt_outcome(app, &outcome);
    });
    let persisted = persist(&app, &state);
    match outcome {
        AttemptOutcome::Succeeded { completed_at, .. } => {
            set_live(
                &state,
                "waiting",
                MSG_WAITING,
                None,
                Some(completed_at),
                Some(now_ms()),
            );
            emit(&app, &state);
            persisted?;
            Ok(status(&state))
        }
        AttemptOutcome::Blocked { at, error } => {
            set_live(
                &state,
                "blocked",
                MSG_BLOCKED,
                None,
                Some(at),
                Some(now_ms()),
            );
            emit(&app, &state);
            Err(error)
        }
        AttemptOutcome::Failed { at, error } => {
            if error.is_session_invalid() {
                *guard = None;
                session::mark_inactive(&app, &state);
                set_live(
                    &state,
                    "session_required",
                    MSG_SESSION,
                    None,
                    Some(at),
                    Some(now_ms()),
                );
            } else {
                set_live(
                    &state,
                    "waiting",
                    MSG_WAITING,
                    None,
                    Some(at),
                    Some(now_ms()),
                );
            }
            emit(&app, &state);
            Err(error)
        }
    }
}

#[tauri::command]
pub fn check_renewals_now(app: AppHandle, state: State<'_, Runtime>) -> RenewalStatus {
    set_live(&state, "waiting", MSG_WAITING, None, None, Some(now_ms()));
    state.renewal_kick.notify_one();
    emit(&app, &state);
    status(&state)
}

#[tauri::command]
pub fn reset_renewal_plan(
    app: AppHandle,
    state: State<'_, Runtime>,
) -> Result<RenewalStatus, AppError> {
    let _busy = state.busy.try_lock().map_err(|_| AppError::busy())?;
    let directory = data_directory(&app)?;
    let path = plan_path(&directory);
    if path.exists() {
        let archive = directory.join(format!("renewal.corrupt-{}.json", now_ms()));
        std::fs::rename(&path, &archive).map_err(|_| plan_error())?;
    }
    {
        let mut value = state
            .renewal
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        value.plan = Plan::default();
        value.load_error = None;
        value.live = Live::default();
        value.live.next_check_at = Some(now_ms());
        save_plan(&directory, &value.plan)?;
    }
    archive::cleanup(&archive::directory(&directory), &HashSet::new());
    state.renewal_kick.notify_one();
    emit(&app, &state);
    Ok(status(&state))
}

#[tauri::command]
pub fn set_autostart(
    app: AppHandle,
    state: State<'_, Runtime>,
    enabled: bool,
) -> Result<RenewalStatus, AppError> {
    autostart::set(enabled)?;
    emit(&app, &state);
    Ok(status(&state))
}

#[tauri::command]
pub async fn retry_restore_session(
    app: AppHandle,
    state: State<'_, Runtime>,
) -> Result<session::SessionState, AppError> {
    let _busy = state.busy.try_lock().map_err(|_| AppError::busy())?;
    if state.signer.lock().await.is_none() {
        if !session::stored_async().await? {
            return Err(session::session_restore());
        }
        restore_session_unlocked(&app).await;
        if state.signer.lock().await.is_none() {
            return Err(session::session_restore());
        }
        state.renewal_kick.notify_one();
    }
    Ok(state
        .session
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .state())
}

pub async fn cli_track_ipa(
    directory: &Path,
    ipa_path: PathBuf,
    device_filter: Option<&str>,
    enable_plan: bool,
) -> Result<serde_json::Value, AppError> {
    let staging = directory.join("ipa-staging");
    let staged = tokio::task::spawn_blocking(move || ipa::stage(ipa_path, &staging))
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
    let check = std::sync::Arc::new(staged);
    let check_verify = check.clone();
    tokio::task::spawn_blocking(move || check_verify.verify())
        .await
        .map_err(|_| err_ipa_verify())??;

    let devices = device::list().await?;
    let target = match device_filter
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        Some(filter) => devices.into_iter().find(|item| item.udid == filter),
        None => devices.into_iter().next(),
    }
    .ok_or_else(|| {
        AppError::new(
            "device",
            i18n::pick(
                "iPhone не подключён.",
                "iPhone не підключено.",
                "iPhone is not connected.",
            ),
        )
    })?;

    let mut next_plan = load_plan(directory)?;
    let device_expiry = match device::provider(&target.udid).await {
        Ok(provider) => profile_expiry_on_device(&provider, &info.bundle_id).await,
        Err(_) => None,
    };
    let expiry = match device_expiry {
        Some(value) => Some(value),
        None => match session::load_record_async().await.ok().flatten() {
            Some(record) => match session::restore_signer(record).await {
                Ok(mut signer) => tokio::time::timeout(
                    PROFILE_QUERY_TIMEOUT,
                    profile_expiry(&mut signer, &info.bundle_id),
                )
                .await
                .ok()
                .and_then(Result::ok)
                .flatten(),
                Err(_) => None,
            },
            None => None,
        },
    };

    let archive_directory = archive::directory(directory);
    let source = info.path.clone();
    let sha256 = info.sha256.clone();
    tokio::task::spawn_blocking(move || archive::ensure(&archive_directory, &source, &sha256))
        .await
        .map_err(|_| err_ipa_archive())??;
    drop(check);

    let now = now_ms();
    let tracked = upsert_tracked_app(
        &mut next_plan,
        &target.udid,
        &info,
        expiry,
        None,
        now,
        enable_plan,
    )?;
    save_plan(directory, &next_plan)?;
    let keep: HashSet<String> = next_plan
        .apps
        .iter()
        .map(|app| app.ipa_sha256.clone())
        .collect();
    let cleanup_directory = archive::directory(directory);
    tokio::task::spawn_blocking(move || archive::cleanup(&cleanup_directory, &keep))
        .await
        .ok();
    Ok(serde_json::json!({
        "trackedId": tracked,
        "bundleId": info.bundle_id,
        "profileExpiresAt": expiry,
        "summary": check_summary(directory),
    }))
}

pub fn cli_set_enabled(directory: &Path, enabled: bool) -> Result<serde_json::Value, AppError> {
    let mut plan = load_plan(directory)?;
    plan.enabled = enabled;
    save_plan(directory, &plan)?;
    Ok(check_summary(directory))
}

pub async fn cli_renew_now(
    directory: &Path,
    filter: Option<&str>,
) -> Result<serde_json::Value, AppError> {
    let mut plan = load_plan(directory)?;
    let tracked = select_tracked_for_cli(&plan, filter)?;
    let journal = directory.join("install-effects");
    if InstallEffect::ensure_available(&journal, &tracked.device_udid).is_err() {
        let now = now_ms();
        if let Some(app) = plan.apps.iter_mut().find(|item| item.id == tracked.id) {
            apply_attempt_outcome(
                app,
                &AttemptOutcome::Blocked {
                    at: now,
                    error: operation::reconciliation_required(),
                },
            );
            let _ = save_plan(directory, &plan);
        }
        return Err(operation::reconciliation_required());
    }
    let path = archive::verify(&archive::directory(directory), &tracked.ipa_sha256)?;
    let devices = device::list().await?;
    if !devices
        .iter()
        .any(|device| device.udid == tracked.device_udid)
    {
        return Err(err_device_disconnected());
    }
    let provider = device::provider(&tracked.device_udid).await?;
    let record = session::load_record_async().await?.ok_or_else(|| {
        AppError::new(
            "not_logged_in",
            i18n::pick(
                "Нет сохранённой сессии Apple.",
                "Немає збереженої сесії Apple.",
                "No saved Apple session.",
            ),
        )
    })?;
    let mut signer = session::restore_signer(record).await?;
    let outcome = execute_tracked_install(&mut signer, &provider, &journal, path, &tracked).await;
    if let Some(app) = plan.apps.iter_mut().find(|item| item.id == tracked.id) {
        apply_attempt_outcome(app, &outcome);
    }
    save_plan(directory, &plan)?;
    match outcome {
        AttemptOutcome::Succeeded {
            completed_at,
            expiry,
        } => Ok(serde_json::json!({
            "renewed": true,
            "trackedId": tracked.id,
            "bundleId": tracked.bundle_id,
            "completedAt": completed_at,
            "profileExpiresAt": expiry,
            "summary": check_summary(directory),
        })),
        AttemptOutcome::Blocked { error, .. } | AttemptOutcome::Failed { error, .. } => Err(error),
    }
}

/// Read-only summary for `--check-renewal`. Device UDIDs are hashed.
pub fn check_summary(directory: &Path) -> serde_json::Value {
    let (plan, error) = match load_plan(directory) {
        Ok(plan) => (plan, None),
        Err(_) => (Plan::default(), Some("renewal_plan")),
    };
    let apps: Vec<serde_json::Value> = plan
        .apps
        .iter()
        .map(|app| {
            serde_json::json!({
                "id": app.id,
                "bundleId": app.bundle_id,
                "device": format!("{:x}", Sha256::digest(app.device_udid.as_bytes()))[..12].to_string(),
                "profileExpiresAt": app.profile_expires_at,
                "lastRenewedAt": app.last_renewed_at,
                "lastOutcome": app.last_outcome,
                "lastErrorCode": app.last_error_code,
                "enabled": app.enabled,
            })
        })
        .collect();
    serde_json::json!({
        "schema": 1,
        "enabled": plan.enabled,
        "renewBeforeHours": plan.renew_before_hours,
        "checkIntervalMinutes": plan.check_interval_minutes,
        "apps": apps,
        "autostart": autostart::enabled().unwrap_or(false),
        "error": error,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static SEQUENCE: AtomicU64 = AtomicU64::new(0);

    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "iresign-renewal-test-{}-{}-{}",
                std::process::id(),
                now_ms(),
                SEQUENCE.fetch_add(1, Ordering::Relaxed)
            ));
            std::fs::create_dir(&path).unwrap();
            Self(path)
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            assert!(self.0.starts_with(std::env::temp_dir()));
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn app() -> TrackedApp {
        let udid = "fixture-device";
        let bundle = "dev.iresign.fixture";
        TrackedApp {
            id: tracked_id(udid, bundle),
            bundle_id: bundle.into(),
            name: "Fixture".into(),
            version: "1.0".into(),
            device_udid: udid.into(),
            ipa_sha256: "a".repeat(64),
            profile_expires_at: Some(10_000_000),
            last_renewed_at: None,
            last_checked_at: None,
            last_attempt_at: None,
            last_outcome: None,
            last_error_code: None,
            enabled: true,
        }
    }

    fn plan() -> Plan {
        Plan {
            schema: 1,
            enabled: true,
            renew_before_hours: 48,
            check_interval_minutes: 15,
            apps: vec![app()],
        }
    }

    #[test]
    fn plan_roundtrip_is_atomic_and_leaves_no_temporary_file() {
        let fixture = Fixture::new();
        let value = plan();
        save_plan(&fixture.0, &value).unwrap();
        let loaded = load_plan(&fixture.0).unwrap();
        assert_eq!(loaded.apps.len(), 1);
        assert_eq!(loaded.apps[0].bundle_id, "dev.iresign.fixture");
        assert_eq!(
            loaded.apps[0].id,
            tracked_id("fixture-device", "dev.iresign.fixture")
        );
        let leftovers: Vec<_> = std::fs::read_dir(&fixture.0)
            .unwrap()
            .filter_map(Result::ok)
            .filter(|entry| entry.file_name().to_string_lossy().starts_with(".renewal-"))
            .collect();
        assert!(leftovers.is_empty());
    }

    #[test]
    fn missing_plan_is_an_empty_disabled_plan() {
        let fixture = Fixture::new();
        let loaded = load_plan(&fixture.0).unwrap();
        assert!(!loaded.enabled);
        assert!(loaded.apps.is_empty());
        assert_eq!(loaded.schema, 1);
    }

    #[test]
    fn corrupt_plan_fails_closed_and_can_be_reported() {
        let fixture = Fixture::new();
        std::fs::write(plan_path(&fixture.0), b"{not json").unwrap();
        assert_eq!(load_plan(&fixture.0).unwrap_err().code, "renewal_plan");
        let summary = check_summary(&fixture.0);
        assert_eq!(summary["error"], "renewal_plan");
        assert_eq!(summary["apps"].as_array().unwrap().len(), 0);
    }

    #[test]
    fn rejects_tampered_or_traversing_plan_fields() {
        let fixture = Fixture::new();
        let mut value = plan();
        value.apps[0].ipa_sha256 = "../../escape".into();
        assert_eq!(
            save_plan(&fixture.0, &value).unwrap_err().code,
            "renewal_plan"
        );

        let mut value = plan();
        value.apps[0].bundle_id = "../escape".into();
        assert_eq!(
            save_plan(&fixture.0, &value).unwrap_err().code,
            "renewal_plan"
        );

        let mut value = plan();
        value.apps[0].id = "0".repeat(64);
        assert_eq!(
            save_plan(&fixture.0, &value).unwrap_err().code,
            "renewal_plan"
        );

        let mut value = plan();
        value.renew_before_hours = 0;
        assert_eq!(
            save_plan(&fixture.0, &value).unwrap_err().code,
            "renewal_plan"
        );

        let mut value = plan();
        value.apps.push(value.apps[0].clone());
        assert_eq!(
            save_plan(&fixture.0, &value).unwrap_err().code,
            "renewal_plan"
        );
    }

    #[test]
    fn due_uses_expiry_window_unknown_cooldown_and_retry_delay() {
        let now = 1_000_000_000u64;
        let mut value = app();
        value.profile_expires_at = Some(now + 49 * 3_600_000);
        assert!(!due(&value, now, 48));
        value.profile_expires_at = Some(now + 47 * 3_600_000);
        assert!(due(&value, now, 48));

        let mut unknown = app();
        unknown.profile_expires_at = None;
        unknown.last_renewed_at = Some(now - 7 * 3_600_000);
        assert!(due(&unknown, now, 48));
        unknown.last_renewed_at = Some(now - 3_600_000);
        assert!(!due(&unknown, now, 48));

        let mut failed = app();
        failed.profile_expires_at = Some(now);
        failed.last_attempt_at = Some(now - 60_000);
        assert!(!due(&failed, now, 48));
        failed.last_attempt_at = Some(now - 11 * 60_000);
        assert!(due(&failed, now, 48));

        let mut succeeded = app();
        succeeded.profile_expires_at = Some(now + 3_600_000);
        succeeded.last_renewed_at = Some(now - 3_600_000);
        succeeded.last_outcome = Some(Outcome::Succeeded);
        assert!(!due(&succeeded, now, 168));
        succeeded.last_renewed_at = Some(now - 7 * 3_600_000);
        assert!(due(&succeeded, now, 168));

        let mut disabled = app();
        disabled.enabled = false;
        assert!(!due(&disabled, now, 48));
    }

    #[test]
    fn repeated_save_replaces_previous_plan() {
        let fixture = Fixture::new();
        let mut value = plan();
        save_plan(&fixture.0, &value).unwrap();
        value.enabled = false;
        value.apps[0].name = "Updated".into();
        save_plan(&fixture.0, &value).unwrap();
        let loaded = load_plan(&fixture.0).unwrap();
        assert!(!loaded.enabled);
        assert_eq!(loaded.apps[0].name, "Updated");
    }

    #[test]
    fn summary_does_not_expose_raw_device_udid() {
        let fixture = Fixture::new();
        save_plan(&fixture.0, &plan()).unwrap();
        let summary = serde_json::to_string(&check_summary(&fixture.0)).unwrap();
        assert!(!summary.contains("fixture-device"));
        assert!(summary.contains("bundleId"));
    }

    #[test]
    fn parses_device_provisioning_profile_expiration_for_team_suffixed_bundle() {
        let raw = b"CMS\0\0<?xml version=\"1.0\" encoding=\"UTF-8\"?>
<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">
<plist version=\"1.0\"><dict>
  <key>Entitlements</key><dict>
    <key>application-identifier</key><string>TEAM123.dev.iresign.fixture.TEAM123</string>
  </dict>
  <key>ExpirationDate</key><date>2030-01-01T00:00:00Z</date>
</dict></plist>\0\0";
        let expiry = parse_device_profile_expiry(raw, "dev.iresign.fixture").unwrap();
        assert!(expiry > 1_800_000_000_000);
        assert!(parse_device_profile_expiry(raw, "dev.iresign.other").is_none());
    }

    #[test]
    fn manual_install_seed_prevents_immediate_renewal_when_expiry_unknown() {
        let mut tracked = app();
        tracked.profile_expires_at = None;
        tracked.last_renewed_at = None;
        tracked.last_attempt_at = None;
        tracked.last_outcome = None;
        let now = 2_000_000_000u64;
        let manual = ManualInstall {
            device_udid: tracked.device_udid.clone(),
            bundle_id: tracked.bundle_id.clone(),
            ipa_sha256: tracked.ipa_sha256.clone(),
            installed_at: now,
            profile_expires_at: None,
        };
        apply_manual_install(&mut tracked, &manual, now);
        assert_eq!(tracked.last_outcome, Some(Outcome::Succeeded));
        assert_eq!(tracked.last_renewed_at, Some(now));
        assert!(!due(&tracked, now + 60_000, 48));

        let mut other = app();
        other.profile_expires_at = None;
        other.last_renewed_at = None;
        other.last_attempt_at = None;
        other.last_outcome = None;
        other.ipa_sha256 = "b".repeat(64);
        apply_manual_install(&mut other, &manual, now);
        assert_eq!(other.last_outcome, None);
        assert!(due(&other, now + 60_000, 48));
    }

    #[test]
    fn upsert_select_enable_and_attempt_outcome_behave_consistently() {
        let fixture = Fixture::new();
        let mut value = Plan::default();
        let info = ipa::IpaInfo {
            name: "SampleApp".into(),
            bundle_id: "com.example.app".into(),
            version: "0.1.7".into(),
            sha256: "c".repeat(64),
            path: fixture.0.join("unused.ipa"),
        };
        let future_expiry = now_ms() + 7 * 86_400_000;
        let id = upsert_tracked_app(
            &mut value,
            "udid-1",
            &info,
            Some(future_expiry),
            None,
            1_000_000,
            true,
        )
        .unwrap();
        assert!(value.enabled);
        assert_eq!(value.apps.len(), 1);
        assert_eq!(select_tracked_for_cli(&value, None).unwrap().id, id);
        assert_eq!(
            select_tracked_for_cli(&value, Some("com.example.app"))
                .unwrap()
                .id,
            id
        );
        assert_eq!(
            select_tracked_for_cli(&value, Some("missing"))
                .unwrap_err()
                .code,
            "renewal_app"
        );

        save_plan(&fixture.0, &value).unwrap();
        let disabled = cli_set_enabled(&fixture.0, false).unwrap();
        assert_eq!(disabled["enabled"], false);
        assert_eq!(cli_set_enabled(&fixture.0, true).unwrap()["enabled"], true);

        let mut tracked = value.apps[0].clone();
        apply_attempt_outcome(
            &mut tracked,
            &AttemptOutcome::Failed {
                at: 2_000_000,
                error: AppError::new("session_restore", "restore failed"),
            },
        );
        assert_eq!(tracked.last_outcome, Some(Outcome::Failed));
        assert_eq!(tracked.last_error_code.as_deref(), Some("session_restore"));

        apply_attempt_outcome(
            &mut tracked,
            &AttemptOutcome::Blocked {
                at: 3_000_000,
                error: operation::reconciliation_required(),
            },
        );
        assert_eq!(tracked.last_outcome, Some(Outcome::Blocked));
        assert_eq!(
            tracked.last_error_code.as_deref(),
            Some("install_reconciliation_required")
        );

        apply_attempt_outcome(
            &mut tracked,
            &AttemptOutcome::Succeeded {
                completed_at: 4_000_000,
                expiry: Some(5_000_000),
            },
        );
        assert_eq!(tracked.last_outcome, Some(Outcome::Succeeded));
        assert_eq!(tracked.last_error_code, None);
        assert_eq!(tracked.last_renewed_at, Some(4_000_000));
        assert_eq!(tracked.profile_expires_at, Some(5_000_000));
    }
}
