//! Anisette for Apple sign-in: either a user-supplied v3 service or the
//! built-in provider backed by the emulated macOS CoreADI backend (`macadi.rs`).
//!
//! The built-in provider keeps everything on this computer. Machine
//! provisioning and resync go straight to Apple through isideload's own
//! GrandSlam client. isideload can only build its `AnisetteData` inside
//! `RemoteV3AnisetteProvider`, so the one-time passwords are handed to it
//! through a loopback-only endpoint with a per-run secret path.
use crate::{
    coreadi::{AdiError, Machine, NOT_PROVISIONED},
    error::AppError,
    i18n, storage,
};
use base64::prelude::*;
use isideload::{
    anisette::{
        AnisetteClientInfo, AnisetteDataResponse, AnisetteProvider,
        remote_v3::RemoteV3AnisetteProvider,
    },
    auth::{apple_account::AppleAccount, grandslam::GrandSlam},
    util::storage::{InMemoryStorage, SideloadingStorage},
};
use plist::{Dictionary, Value};
use rootcause::prelude::*;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::OpenOptions,
    io::Write,
    net::Ipv4Addr,
    path::Path,
    sync::{Arc, Mutex, MutexGuard, PoisonError, Weak},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
};

/// Value of the Anisette field that selects the built-in provider.
pub const BUILTIN: &str = "builtin:coreadi";
const IDENTITY_KEY: &str = "coreadi_identity";
const MAX_REQUEST: usize = 64 * 1024;

pub fn is_loopback_http(url: &url::Url) -> bool {
    url.scheme() == "http"
        && matches!(
            url.host_str(),
            Some("127.0.0.1") | Some("localhost") | Some("::1") | Some("[::1]")
        )
}

pub fn validate_url(value: &str) -> Result<String, AppError> {
    let error = || {
        AppError::new(
            "anisette_url",
            i18n::pick(
                "Введите HTTPS-адрес своего Anisette-сервиса (или http://127.0.0.1:порт для локального) без пароля, query или fragment.",
                "Введіть HTTPS-адресу свого Anisette-сервісу (або http://127.0.0.1:порт для локального) без пароля, query або fragment.",
                "Enter the HTTPS URL of your Anisette service (or http://127.0.0.1:port for local) without credentials, query, or fragment.",
            ),
        )
    };
    if matches!(value.trim(), "builtin" | BUILTIN) {
        return Ok(BUILTIN.to_string());
    }
    let url = url::Url::parse(value.trim()).map_err(|_| error())?;
    if (url.scheme() != "https" && !is_loopback_http(&url))
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err(error());
    }
    Ok(url.as_str().trim_end_matches('/').to_string())
}

pub const DEFAULT_DEVELOPER_CLIENT_INFO: &str =
    "<MacBookAir10,1> <Mac OS X;27.3;26C5035r> <com.apple.AuthKit/1 (com.apple.akd/1.0)>";
pub const DEFAULT_DEVELOPER_USER_AGENT: &str = "akd/1.0 CFNetwork/3896.300.31 Darwin/27.3.0";
const CONFIG_FILE: &str = "anisette-config.json";
const MAX_HEADER_LEN: usize = 512;
const MAX_CONFIG_BYTES: usize = 8 * 1024;

#[derive(Default, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnisetteConfig {
    #[serde(default)]
    pub client_info: Option<String>,
    #[serde(default)]
    pub user_agent: Option<String>,
    #[serde(default)]
    pub force_custom_headers: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AnisetteSettingsView {
    pub client_info: String,
    pub user_agent: String,
    pub force_custom_headers: bool,
    pub default_client_info: String,
    pub default_user_agent: String,
    pub is_custom: bool,
}

fn valid_header_value(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= MAX_HEADER_LEN
        && value.bytes().all(|b| (0x20..=0x7E).contains(&b))
}

pub fn validate_config(
    client_info: &str,
    user_agent: &str,
    force_custom_headers: bool,
) -> Result<AnisetteConfig, AppError> {
    let client_info = client_info.trim();
    let user_agent = user_agent.trim();
    if client_info.is_empty() && user_agent.is_empty() {
        return Ok(AnisetteConfig::default());
    }
    if client_info.is_empty() || user_agent.is_empty() {
        return Err(AppError::new(
            "anisette_config",
            i18n::pick(
                "Укажите одновременно и X-MMe-Client-Info, и User-Agent, либо оставьте оба поля пустыми для значений по умолчанию.",
                "Вкажіть одночасно і X-MMe-Client-Info, і User-Agent, або залиште обидва поля порожніми для значень за замовчуванням.",
                "Provide both X-MMe-Client-Info and User-Agent, or leave both blank for defaults.",
            ),
        ));
    }
    if !valid_header_value(client_info)
        || !valid_header_value(user_agent)
        || !client_info.contains('<')
        || !client_info.contains('>')
    {
        return Err(AppError::new(
            "anisette_config",
            i18n::pick(
                "Некорректный формат X-MMe-Client-Info или User-Agent (допустим только ASCII без переносов строк, до 512 символов).",
                "Некоректний формат X-MMe-Client-Info або User-Agent (допускається лише ASCII без переносів рядків, до 512 символів).",
                "Invalid X-MMe-Client-Info or User-Agent format (single-line printable ASCII up to 512 chars).",
            ),
        ));
    }
    Ok(AnisetteConfig {
        client_info: Some(client_info.to_string()),
        user_agent: Some(user_agent.to_string()),
        force_custom_headers,
    })
}

fn config_save_error() -> AppError {
    AppError::new(
        "anisette_config",
        i18n::pick(
            "Не удалось сохранить настройки Anisette.",
            "Не вдалося зберегти налаштування Anisette.",
            "Could not save Anisette settings.",
        ),
    )
}

pub fn load_config_from(directory: &Path) -> AnisetteConfig {
    let path = directory.join(CONFIG_FILE);
    let Ok(metadata) = std::fs::symlink_metadata(&path) else {
        return AnisetteConfig::default();
    };
    if !metadata.is_file()
        || metadata.file_type().is_symlink()
        || metadata.len() > MAX_CONFIG_BYTES as u64
    {
        return AnisetteConfig::default();
    }
    let Ok(text) = std::fs::read_to_string(&path) else {
        return AnisetteConfig::default();
    };
    let Ok(raw) = serde_json::from_str::<AnisetteConfig>(&text) else {
        return AnisetteConfig::default();
    };
    validate_config(
        raw.client_info.as_deref().unwrap_or(""),
        raw.user_agent.as_deref().unwrap_or(""),
        raw.force_custom_headers,
    )
    .unwrap_or_default()
}

pub fn save_config_to(directory: &Path, config: &AnisetteConfig) -> Result<(), AppError> {
    let normalized = validate_config(
        config.client_info.as_deref().unwrap_or(""),
        config.user_agent.as_deref().unwrap_or(""),
        config.force_custom_headers,
    )?;
    let target = directory.join(CONFIG_FILE);
    if normalized.client_info.is_none() {
        match std::fs::symlink_metadata(&target) {
            Ok(metadata) => {
                if !metadata.is_file() || metadata.file_type().is_symlink() {
                    return Err(config_save_error());
                }
                match std::fs::remove_file(&target) {
                    Ok(()) => Ok(()),
                    Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
                    Err(_) => Err(config_save_error()),
                }
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(_) => Err(config_save_error()),
        }?;
        return Ok(());
    }
    std::fs::create_dir_all(directory).map_err(|_| config_save_error())?;
    let dir_meta = std::fs::symlink_metadata(directory).map_err(|_| config_save_error())?;
    if !dir_meta.is_dir() || dir_meta.file_type().is_symlink() {
        return Err(config_save_error());
    }
    match std::fs::symlink_metadata(&target) {
        Ok(metadata) => {
            if !metadata.is_file() || metadata.file_type().is_symlink() {
                return Err(config_save_error());
            }
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
        Err(_) => return Err(config_save_error()),
    }
    let bytes = serde_json::to_vec_pretty(&normalized).map_err(|_| config_save_error())?;
    if bytes.is_empty() || bytes.len() > MAX_CONFIG_BYTES {
        return Err(config_save_error());
    }
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|value| value.as_nanos())
        .unwrap_or(0);
    let temporary = directory.join(format!(
        ".anisette-config-{}-{stamp}.tmp",
        std::process::id()
    ));
    let result = (|| {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)
            .map_err(|_| config_save_error())?;
        file.write_all(&bytes).map_err(|_| config_save_error())?;
        file.sync_all().map_err(|_| config_save_error())?;
        drop(file);
        std::fs::rename(&temporary, &target).map_err(|_| config_save_error())
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    result
}

pub fn settings_view_from(directory: &Path) -> AnisetteSettingsView {
    let config = load_config_from(directory);
    let is_custom = config.client_info.is_some() && config.user_agent.is_some();
    AnisetteSettingsView {
        client_info: config.client_info.unwrap_or_default(),
        user_agent: config.user_agent.unwrap_or_default(),
        force_custom_headers: config.force_custom_headers && is_custom,
        default_client_info: DEFAULT_DEVELOPER_CLIENT_INFO.to_string(),
        default_user_agent: DEFAULT_DEVELOPER_USER_AGENT.to_string(),
        is_custom,
    }
}

fn load_config() -> AnisetteConfig {
    crate::local_data_directory()
        .map(|directory| load_config_from(&directory))
        .unwrap_or_default()
}

pub fn effective_developer_client_info(config: &AnisetteConfig) -> AnisetteClientInfo {
    match (&config.client_info, &config.user_agent) {
        (Some(client_info), Some(user_agent)) => AnisetteClientInfo {
            client_info: client_info.clone(),
            user_agent: user_agent.clone(),
        },
        _ => AnisetteClientInfo {
            client_info: DEFAULT_DEVELOPER_CLIENT_INFO.to_string(),
            user_agent: DEFAULT_DEVELOPER_USER_AGENT.to_string(),
        },
    }
}

pub fn normalize_remote_client_info_with(
    info: AnisetteClientInfo,
    config: &AnisetteConfig,
) -> AnisetteClientInfo {
    let should_override = (config.force_custom_headers
        && config.client_info.is_some()
        && config.user_agent.is_some())
        || info.client_info.contains("<macOS;")
        || info.client_info.contains(";10.12.6;");
    if should_override {
        effective_developer_client_info(config)
    } else {
        info
    }
}

pub fn normalize_remote_client_info(info: AnisetteClientInfo) -> AnisetteClientInfo {
    normalize_remote_client_info_with(info, &load_config())
}

/// Identity used by the built-in emulated macOS CoreADI provider.
/// Since 2026-11-19 Apple rejects `<macOS;` and requires `Mac OS X` with a
/// matching User-Agent on both sign-in and developer token requests.
fn builtin_client_info() -> AnisetteClientInfo {
    developer_client_info()
}

/// Identity Apple requires on the developer token request and the developer-
/// service requests that follow it. Sign-in keeps its own identity so it passes
/// the platform-match check (error -80045); Apple then issues the Xcode token
/// (`com.apple.gs.xcode.auth`) only to a client that presents as a Mac, and
/// refuses it otherwise with -80046.
///
/// Since 2026-11-19 `gsa.apple.com` answers HTTP 503 to any `X-MMe-Client-Info`
/// that contains `<macOS;`; Apple's own frameworks spell it `Mac OS X` (iloader
/// #1203, AltStore #1875). A mismatched User-Agent is rejected the same way, so
/// the pair below is kept together. The current Mac identity is used instead of
/// the temporary 10.12.6 one because older identities are refused later with
/// -22410/-23782 (iloader #1205, #1243).
fn developer_client_info() -> AnisetteClientInfo {
    effective_developer_client_info(&load_config())
}

/// Switches the GrandSlam client to the Mac developer identity after sign-in has
/// completed with its own identity, so the Xcode token request and the signing
/// requests present as a Mac. The URL bag keeps the identity it was fetched with.
///
/// The built-in Anisette provider keeps only a weak handle on the client, so the
/// client is normally owned by the account alone and can be edited in place. If
/// another owner still exists, a client with the Mac identity is built instead of
/// silently keeping the sign-in identity: Apple answers such a token request with
/// `-80046`.
pub async fn claim_developer_identity(account: &mut AppleAccount) -> Result<(), Report> {
    if let Some(client) = Arc::get_mut(&mut account.grandslam_client) {
        client.client_info = developer_client_info();
        return Ok(());
    }
    let client = GrandSlam::new(developer_client_info(), false, None).await?;
    account.grandslam_client = Arc::new(client);
    Ok(())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) || !text.is_ascii() {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|index| u8::from_str_radix(&text[index..index + 2], 16).ok())
        .collect()
}

fn sha256_hex(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

/// What ties isideload's stored Anisette state to the local CoreADI
/// provisioning: the device identifier Apple saw during provisioning, a random
/// marker that stands in for the provisioning blob, and a digest of the
/// machine ID that provisioning produced.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Identity {
    identifier: String,
    marker: String,
    machine: String,
}

impl Identity {
    fn identifier_bytes(&self) -> Option<[u8; 16]> {
        unhex(&self.identifier)?.try_into().ok()
    }

    fn valid(&self) -> bool {
        self.identifier_bytes().is_some()
            && unhex(&self.marker).is_some_and(|marker| marker.len() == 32)
            && self.machine.len() == 64
    }
}

fn load_identity(storage: &dyn SideloadingStorage) -> Option<Identity> {
    let text = storage.retrieve(IDENTITY_KEY).ok()??;
    serde_json::from_str::<Identity>(&text)
        .ok()
        .filter(Identity::valid)
}

struct Local {
    machine: Mutex<Box<dyn Machine>>,
    base_url: String,
    identity: Mutex<Option<Identity>>,
    provisioning: tokio::sync::Mutex<()>,
}

fn unpoisoned<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Local {
    /// Binds the loopback endpoint and starts serving it on the current runtime.
    async fn start(machine: Box<dyn Machine>) -> Result<Arc<Self>, Report> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
        let port = listener.local_addr()?.port();
        let secret = hex(&rand::random::<[u8; 16]>());
        let local = Arc::new(Self {
            machine: Mutex::new(machine),
            base_url: format!("http://127.0.0.1:{port}/{secret}"),
            identity: Mutex::new(None),
            provisioning: tokio::sync::Mutex::new(()),
        });
        tokio::spawn(serve(
            listener,
            local.clone(),
            format!("/{secret}/v3/get_headers"),
        ));
        Ok(local)
    }

    fn machine(&self) -> MutexGuard<'_, Box<dyn Machine>> {
        unpoisoned(&self.machine)
    }

    fn identity(&self) -> Option<Identity> {
        unpoisoned(&self.identity).clone()
    }

    /// One-time password for `identity`, or `NOT_PROVISIONED` when CoreADI no
    /// longer holds the provisioning this identity was created with (erased or
    /// replaced by another Apple program).
    fn one_time_password(&self, identity: &Identity) -> Result<(Vec<u8>, Vec<u8>, u64), AdiError> {
        let machine = self.machine();
        if !machine.is_provisioned()? {
            return Err(AdiError(NOT_PROVISIONED));
        }
        let (machine_id, password) = machine.request_otp()?;
        if sha256_hex(&machine_id) != identity.machine {
            return Err(AdiError(NOT_PROVISIONED));
        }
        Ok((machine_id, password, machine.routing()?))
    }

    fn headers_reply(&self, body: &[u8]) -> serde_json::Value {
        let failure =
            |message: String| serde_json::json!({"result": "GetHeadersError", "message": message});
        let Ok(request) = serde_json::from_slice::<serde_json::Value>(body) else {
            return failure("invalid request".into());
        };
        let field = |name: &str| {
            request
                .get(name)
                .and_then(serde_json::Value::as_str)
                .and_then(|value| BASE64_STANDARD.decode(value).ok())
                .map(|bytes| hex(&bytes))
        };
        let Some(identity) = self.identity() else {
            return failure(NOT_PROVISIONED.to_string());
        };
        if field("identifier").as_deref() != Some(identity.identifier.as_str())
            || field("adi_pb").as_deref() != Some(identity.marker.as_str())
        {
            return failure(NOT_PROVISIONED.to_string());
        }
        match self.one_time_password(&identity) {
            Ok((machine_id, password, routing)) => serde_json::json!({
                "result": "Headers",
                "X-Apple-I-MD": BASE64_STANDARD.encode(password),
                "X-Apple-I-MD-M": BASE64_STANDARD.encode(machine_id),
                "X-Apple-I-MD-RINFO": routing.to_string(),
            }),
            // isideload reprovisions when the message carries this code.
            Err(AdiError(code)) => failure(code.to_string()),
        }
    }
}

async fn serve(listener: TcpListener, local: Arc<Local>, path: String) {
    loop {
        let Ok((stream, peer)) = listener.accept().await else {
            tokio::time::sleep(Duration::from_millis(200)).await;
            continue;
        };
        if !peer.ip().is_loopback() {
            continue;
        }
        let local = local.clone();
        let path = path.clone();
        tokio::spawn(async move {
            let _ =
                tokio::time::timeout(Duration::from_secs(10), respond(stream, &local, &path)).await;
        });
    }
}

/// Minimal HTTP/1.1: one request per connection, JSON in and out.
async fn respond(mut stream: TcpStream, local: &Local, path: &str) -> std::io::Result<()> {
    let mut buffer = Vec::new();
    let mut chunk = [0u8; 4096];
    let head_end = loop {
        if let Some(position) = buffer.windows(4).position(|window| window == b"\r\n\r\n") {
            break position;
        }
        let read = stream.read(&mut chunk).await?;
        if read == 0 || buffer.len() + read > MAX_REQUEST {
            return Ok(());
        }
        buffer.extend_from_slice(&chunk[..read]);
    };
    let head = String::from_utf8_lossy(&buffer[..head_end]).into_owned();
    let mut lines = head.split("\r\n");
    let request_line = lines.next().unwrap_or_default().to_string();
    let length = lines
        .filter_map(|line| line.split_once(':'))
        .find(|(name, _)| name.eq_ignore_ascii_case("content-length"))
        .and_then(|(_, value)| value.trim().parse::<usize>().ok())
        .unwrap_or(0);
    let body_start = head_end + 4;
    if length > MAX_REQUEST {
        return Ok(());
    }
    while buffer.len() < body_start + length {
        let read = stream.read(&mut chunk).await?;
        if read == 0 {
            return Ok(());
        }
        buffer.extend_from_slice(&chunk[..read]);
    }
    let mut parts = request_line.split(' ');
    let (status, reply) = if parts.next() == Some("POST") && parts.next() == Some(path) {
        (
            "200 OK",
            local.headers_reply(&buffer[body_start..body_start + length]),
        )
    } else {
        ("404 Not Found", serde_json::json!({}))
    };
    let reply = reply.to_string();
    let response = format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}",
        reply.len()
    );
    stream.write_all(response.as_bytes()).await?;
    stream.shutdown().await
}

static LOCAL: tokio::sync::OnceCell<Arc<Local>> = tokio::sync::OnceCell::const_new();

/// The process-wide CoreADI instance. CoreADI must be initialized only once.
async fn local() -> Result<Arc<Local>, Report> {
    LOCAL
        .get_or_try_init(|| async {
            let cache_root = crate::local_data_directory()
                .ok_or_else(|| report!("Application data directory is unavailable"))?;
            let storage = storage::protected_storage()
                .map_err(|_| report!("Protected storage is unavailable"))?;
            let machine = crate::macadi::MacAdiMachine::open_async(cache_root, storage).await?;
            Local::start(Box::new(machine)).await
        })
        .await
        .cloned()
}

/// Whether built-in Anisette (emulated Mac CoreADI) is available on this system.
pub fn builtin_available() -> bool {
    crate::local_data_directory().is_some()
}

struct Builtin {
    local: Arc<Local>,
    storage: Box<dyn SideloadingStorage>,
    grandslam: Option<Weak<GrandSlam>>,
}

pub struct Anisette {
    inner: RemoteV3AnisetteProvider,
    builtin: Option<Builtin>,
}

fn unavailable() -> AppError {
    AppError::new(
        "anisette_check",
        i18n::pick(
            "Anisette-сервис недоступен или не завершил провижининг.",
            "Anisette-сервіс недоступний або не завершив провіжинінг.",
            "The Anisette service is unavailable or failed to finish provisioning.",
        ),
    )
}

fn builtin_missing() -> AppError {
    AppError::new(
        "anisette_builtin",
        i18n::pick(
            "Встроенный Anisette недоступен: не удалось открыть папку данных приложения.",
            "Вбудований Anisette недоступний: не вдалося відкрити папку даних додатка.",
            "Built-in Anisette is unavailable: could not open the application data directory.",
        ),
    )
}

/// Creates the provider for a validated Anisette field value.
pub async fn provider(url: &str) -> Result<Anisette, AppError> {
    if url != BUILTIN {
        let inner = RemoteV3AnisetteProvider::new(url, storage::protected_storage()?, "0".into())
            .map_err(|_| unavailable())?;
        return Ok(Anisette {
            inner,
            builtin: None,
        });
    }
    if !builtin_available() {
        return Err(builtin_missing());
    }
    let storage = storage::protected_storage()?;
    let local = local().await.map_err(|_| unavailable())?;
    Anisette::builtin(local, storage).map_err(|_| unavailable())
}

impl Anisette {
    fn builtin(local: Arc<Local>, storage: Box<dyn SideloadingStorage>) -> Result<Self, Report> {
        // The inner provider only fetches headers from the loopback endpoint.
        // Its own state storage is never used: `provision` below owns state.
        let inner = RemoteV3AnisetteProvider::new(
            &local.base_url,
            Box::new(InMemoryStorage::new()),
            "0".into(),
        )?
        .set_client_info_override(Some(builtin_client_info()));
        Ok(Self {
            inner,
            builtin: Some(Builtin {
                local,
                storage,
                grandslam: None,
            }),
        })
    }

    /// Points isideload's state at `identity`. The state type is private to
    /// isideload, so it is produced through its own plist deserializer.
    fn adopt(&mut self, identity: &Identity) -> Result<(), Report> {
        let identifier = identity
            .identifier_bytes()
            .ok_or_else(|| report!("Invalid Anisette identity"))?;
        let marker = unhex(&identity.marker).ok_or_else(|| report!("Invalid Anisette identity"))?;
        let mut state = Dictionary::new();
        state.insert(
            "keychain_identifier".into(),
            Value::Data(identifier.to_vec()),
        );
        state.insert("adi_pb".into(), Value::Data(marker));
        let mut bytes = Vec::new();
        plist::to_writer_xml(&mut bytes, &Value::Dictionary(state))?;
        self.inner.state = Some(plist::from_bytes(&bytes)?);
        Ok(())
    }
}

fn request(body: Dictionary) -> Dictionary {
    let mut request = Dictionary::new();
    request.insert("Header".into(), Value::Dictionary(Dictionary::new()));
    request.insert("Request".into(), Value::Dictionary(body));
    request
}

fn data(response: &Dictionary, key: &str) -> Result<Vec<u8>, Report> {
    let text = response
        .get(key)
        .and_then(Value::as_string)
        .ok_or_else(|| report!("Apple provisioning response is incomplete"))?;
    Ok(BASE64_STANDARD.decode(text)?)
}

fn routing(response: &Dictionary) -> Option<u64> {
    let value = response.get("X-Apple-I-MD-RINFO")?;
    value
        .as_unsigned_integer()
        .or_else(|| value.as_string()?.parse().ok())
}

/// Device headers in the exact form isideload derives them from its state, so
/// provisioning, resync and sign-in all present the same device to Apple.
fn device_headers(identifier: &[u8; 16]) -> Result<http::HeaderMap, Report> {
    let h = hex(identifier);
    let device = format!(
        "{}-{}-{}-{}-{}",
        &h[..8],
        &h[8..12],
        &h[12..16],
        &h[16..20],
        &h[20..]
    );
    let mut headers = http::HeaderMap::new();
    headers.insert(
        "X-Apple-I-MD-LU",
        http::HeaderValue::from_str(&sha256_hex(identifier))?,
    );
    headers.insert("X-Mme-Device-Id", http::HeaderValue::from_str(&device)?);
    Ok(headers)
}

/// Provisions CoreADI with Apple under a fresh device identifier.
async fn provision_machine(local: &Local, grandslam: &GrandSlam) -> Result<Identity, Report> {
    let start = grandslam.get_url("midStartProvisioning")?;
    let finish = grandslam.get_url("midFinishProvisioning")?;
    let identifier: [u8; 16] = rand::random();
    let headers = device_headers(&identifier)?;
    let response = grandslam
        .plist_request(
            &start,
            &request(Dictionary::new()),
            Some(headers.clone()),
            None,
        )
        .await
        .context("Failed to start machine provisioning")?;
    let spim = data(&response, "spim")?;
    let (cpim, session) = {
        let machine = local.machine();
        // Nothing local is replaced until Apple has answered the first request.
        if machine.is_provisioned()? {
            machine.erase()?;
        }
        machine.set_host_uuid(identifier);
        machine.start_provisioning(&spim)?
    };
    let mut body = Dictionary::new();
    body.insert("cpim".into(), Value::String(BASE64_STANDARD.encode(cpim)));
    let finished = async {
        let response = grandslam
            .plist_request(&finish, &request(body), Some(headers), None)
            .await
            .context("Failed to finish machine provisioning")?;
        Ok::<_, Report>((
            data(&response, "ptm")?,
            data(&response, "tk")?,
            routing(&response),
        ))
    }
    .await;
    let machine = local.machine();
    let (ptm, tk, routing) = match finished {
        Ok(values) => values,
        Err(error) => {
            let _ = machine.destroy_session(session);
            return Err(error);
        }
    };
    machine.end_provisioning(session, &ptm, &tk)?;
    if let Some(routing) = routing {
        machine.set_routing(routing)?;
    }
    let (machine_id, _) = machine.request_otp()?;
    Ok(Identity {
        identifier: hex(&identifier),
        marker: hex(&rand::random::<[u8; 32]>()),
        machine: sha256_hex(&machine_id),
    })
}

/// Answers Apple's resync demand (`hsc 434`): CoreADI turns the server message
/// into a reply, Apple confirms it, and the next one-time password is in step.
async fn synchronize_machine(
    local: &Local,
    grandslam: &GrandSlam,
    identity: &Identity,
    sim: &str,
) -> Result<(), Report> {
    let identifier = identity
        .identifier_bytes()
        .ok_or_else(|| report!("Invalid Anisette identity"))?;
    let sim = BASE64_STANDARD.decode(sim)?;
    let (machine_id, reply) = local.machine().synchronize(&sim)?;
    let mut body = Dictionary::new();
    body.insert(
        "X-Apple-I-MD-M".into(),
        Value::String(BASE64_STANDARD.encode(machine_id)),
    );
    body.insert("srm".into(), Value::String(BASE64_STANDARD.encode(reply)));
    let response = grandslam
        .plist_request(
            &grandslam.get_url("midSyncMachine")?,
            &request(body),
            Some(device_headers(&identifier)?),
            None,
        )
        .await
        .context("Failed to synchronize the machine")?;
    let code = response
        .get("Status")
        .and_then(Value::as_dictionary)
        .and_then(|status| status.get("ec"))
        .and_then(Value::as_signed_integer)
        .unwrap_or(0);
    if code != 0 {
        bail!("Apple rejected the machine synchronization");
    }
    if let Some(routing) = routing(&response) {
        local.machine().set_routing(routing)?;
    }
    Ok(())
}

#[async_trait::async_trait]
impl AnisetteProvider for Anisette {
    async fn get_anisette_data(&self) -> Result<AnisetteDataResponse, Report> {
        self.inner.get_anisette_data().await
    }

    async fn resync(&self, sim: &str) -> Result<AnisetteDataResponse, Report> {
        let Some(builtin) = &self.builtin else {
            return self.inner.resync(sim).await;
        };
        let grandslam = builtin
            .grandslam
            .as_ref()
            .and_then(Weak::upgrade)
            .ok_or_else(|| report!("Anisette provider is not provisioned"))?;
        let identity = builtin
            .local
            .identity()
            .ok_or_else(|| report!("Anisette provider is not provisioned"))?;
        synchronize_machine(&builtin.local, &grandslam, &identity, sim).await?;
        self.inner.get_anisette_data().await
    }

    async fn get_client_info(&self) -> Result<AnisetteClientInfo, Report> {
        let info = self.inner.get_client_info().await?;
        if self.builtin.is_some() {
            Ok(info)
        } else {
            Ok(normalize_remote_client_info(info))
        }
    }

    async fn provision(
        &mut self,
        grandslam: &Arc<GrandSlam>,
        force_reset: bool,
    ) -> Result<(), Report> {
        let Some(builtin) = self.builtin.as_mut() else {
            return AnisetteProvider::provision(&mut self.inner, grandslam, force_reset).await;
        };
        builtin.grandslam = Some(Arc::downgrade(grandslam));
        let local = builtin.local.clone();
        let _provisioning = local.provisioning.lock().await;
        let held = self
            .inner
            .state
            .as_ref()
            .map(|state| hex(&state.keychain_identifier));
        let mut identity = local
            .identity()
            .or_else(|| load_identity(builtin.storage.as_ref()));
        if let Some(candidate) = &identity {
            // A forced reset rejects the identity this provider was using. An
            // identity another provider instance has provisioned since is kept.
            let rejected = force_reset && held.as_deref() == Some(candidate.identifier.as_str());
            if rejected || local.one_time_password(candidate).is_err() {
                identity = None;
            }
        }
        let identity = match identity {
            Some(identity) => identity,
            None => {
                let identity = provision_machine(&local, grandslam).await?;
                builtin
                    .storage
                    .store(IDENTITY_KEY, &serde_json::to_string(&identity)?)?;
                identity
            }
        };
        *unpoisoned(&local.identity) = Some(identity.clone());
        self.adopt(&identity)
    }
}

pub async fn reset_state_with(
    mode: &str,
    storage: &dyn SideloadingStorage,
) -> Result<(), AppError> {
    match mode {
        "builtin" | "custom" | "all" => {}
        _ => {
            return Err(AppError::new(
                "anisette_reset",
                i18n::pick(
                    "Неизвестный режим сброса Anisette.",
                    "Невідомий режим скидання Anisette.",
                    "Unknown Anisette reset mode.",
                ),
            ));
        }
    }
    if mode == "builtin" || mode == "all" {
        storage
            .delete(IDENTITY_KEY)
            .map_err(|_| AppError::storage())?;
        storage
            .delete(crate::macadi::MAC_ADI_STATE_KEY)
            .map_err(|_| AppError::storage())?;
        if let Some(local) = LOCAL.get() {
            let _provisioning = local.provisioning.lock().await;
            *unpoisoned(&local.identity) = None;
            let _ = local.machine().erase();
        }
    }
    if mode == "custom" || mode == "all" {
        storage
            .delete(isideload::anisette::remote_v3::ANISETTE_STATE_KEY)
            .map_err(|_| AppError::storage())?;
    }
    Ok(())
}

pub async fn reset_state(mode: &str) -> Result<(), AppError> {
    let storage = storage::protected_storage()?;
    reset_state_with(mode, storage.as_ref()).await
}

#[cfg(test)]
mod tests {
    use super::*;

    const MACHINE_ID: &[u8] = b"fixture-machine-id";

    struct FakeMachine {
        provisioned: bool,
    }

    impl Machine for FakeMachine {
        fn is_provisioned(&self) -> Result<bool, AdiError> {
            Ok(self.provisioned)
        }
        fn erase(&self) -> Result<(), AdiError> {
            Ok(())
        }
        fn start_provisioning(&self, _spim: &[u8]) -> Result<(Vec<u8>, u32), AdiError> {
            Err(AdiError(-45001))
        }
        fn end_provisioning(&self, _session: u32, _ptm: &[u8], _tk: &[u8]) -> Result<(), AdiError> {
            Err(AdiError(-45001))
        }
        fn destroy_session(&self, _session: u32) -> Result<(), AdiError> {
            Ok(())
        }
        fn set_routing(&self, _routing: u64) -> Result<(), AdiError> {
            Ok(())
        }
        fn routing(&self) -> Result<u64, AdiError> {
            Ok(33883392)
        }
        fn request_otp(&self) -> Result<(Vec<u8>, Vec<u8>), AdiError> {
            Ok((MACHINE_ID.to_vec(), b"fixture-password".to_vec()))
        }
        fn synchronize(&self, _sim: &[u8]) -> Result<(Vec<u8>, Vec<u8>), AdiError> {
            Err(AdiError(-45001))
        }
    }

    fn identity(machine_id: &[u8]) -> Identity {
        Identity {
            identifier: hex(&[7u8; 16]),
            marker: hex(&[9u8; 32]),
            machine: sha256_hex(machine_id),
        }
    }

    async fn provider_with(provisioned: bool, identity: Identity) -> Anisette {
        let local = Local::start(Box::new(FakeMachine { provisioned }))
            .await
            .unwrap();
        *unpoisoned(&local.identity) = Some(identity.clone());
        let mut provider = Anisette::builtin(local, Box::new(InMemoryStorage::new())).unwrap();
        provider.adopt(&identity).unwrap();
        provider
    }

    #[tokio::test]
    async fn isideload_reads_headers_from_the_loopback_endpoint() {
        let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
        let provider = provider_with(true, identity(MACHINE_ID)).await;
        let AnisetteDataResponse::Data(data) = provider.get_anisette_data().await.unwrap() else {
            panic!("expected Anisette data");
        };
        let headers = data.get_headers();
        assert_eq!(
            headers["X-Apple-I-MD"],
            BASE64_STANDARD.encode("fixture-password")
        );
        assert_eq!(
            headers["X-Apple-I-MD-M"],
            BASE64_STANDARD.encode(MACHINE_ID)
        );
        assert_eq!(
            headers["X-Mme-Device-Id"],
            "07070707-0707-0707-0707-070707070707"
        );
        assert_eq!(data.routing_info, "33883392");
    }

    #[tokio::test]
    async fn replaced_or_missing_provisioning_requests_reprovisioning() {
        let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
        for provider in [
            provider_with(false, identity(MACHINE_ID)).await,
            provider_with(true, identity(b"machine-id-of-another-program")).await,
        ] {
            assert!(matches!(
                provider.get_anisette_data().await.unwrap(),
                AnisetteDataResponse::IncorrectlyProvisioned
            ));
        }
    }

    #[tokio::test]
    async fn endpoint_requires_the_secret_path_and_the_current_identity() {
        let current = identity(MACHINE_ID);
        let local = Local::start(Box::new(FakeMachine { provisioned: true }))
            .await
            .unwrap();
        *unpoisoned(&local.identity) = Some(current.clone());
        let body = |identifier: &[u8], marker: &[u8]| {
            serde_json::json!({
                "identifier": BASE64_STANDARD.encode(identifier),
                "adi_pb": BASE64_STANDARD.encode(marker),
            })
            .to_string()
        };
        let accepted = local.headers_reply(body(&[7u8; 16], &[9u8; 32]).as_bytes());
        assert_eq!(accepted["result"], "Headers");
        for rejected in [body(&[8u8; 16], &[9u8; 32]), body(&[7u8; 16], &[0u8; 32])] {
            let reply = local.headers_reply(rejected.as_bytes());
            assert_eq!(reply["result"], "GetHeadersError");
            assert_eq!(reply["message"], NOT_PROVISIONED.to_string());
        }

        let port: u16 = local.base_url["http://127.0.0.1:".len()..]
            .split('/')
            .next()
            .unwrap()
            .parse()
            .unwrap();
        let payload = body(&[7u8; 16], &[9u8; 32]);
        let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port))
            .await
            .unwrap();
        stream
            .write_all(
                format!(
                    "POST /v3/get_headers HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Length: {}\r\n\r\n{payload}",
                    payload.len()
                )
                .as_bytes(),
            )
            .await
            .unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).await.unwrap();
        assert!(response.starts_with("HTTP/1.1 404"));
        assert!(!response.contains("X-Apple-I-MD"));
    }

    #[test]
    fn device_headers_match_isideload_state_derivation() {
        let headers = device_headers(&[0xab; 16]).unwrap();
        assert_eq!(
            headers["X-Mme-Device-Id"],
            "abababab-abab-abab-abab-abababababab"
        );
        assert_eq!(headers["X-Apple-I-MD-LU"], sha256_hex(&[0xab; 16]).as_str());
    }

    #[test]
    fn stored_identity_must_be_well_formed() {
        let storage = InMemoryStorage::new();
        assert!(load_identity(&storage).is_none());
        storage
            .store(IDENTITY_KEY, "{\"identifier\":\"zz\"}")
            .unwrap();
        assert!(load_identity(&storage).is_none());
        let value = identity(MACHINE_ID);
        storage
            .store(IDENTITY_KEY, &serde_json::to_string(&value).unwrap())
            .unwrap();
        assert_eq!(load_identity(&storage), Some(value));
    }

    #[test]
    fn normalize_remote_client_info_replaces_stale_strings_and_keeps_valid_ones() {
        let default_config = AnisetteConfig::default();
        let valid = AnisetteClientInfo {
            client_info: "<MacBookPro18,1> <Mac OS X;27.3;26C5035r> <com.apple.AuthKit/1 (com.apple.akd/1.0)>".into(),
            user_agent: "akd/1.0 CFNetwork/3896.300.31 Darwin/27.3.0".into(),
        };
        let kept = normalize_remote_client_info_with(valid.clone(), &default_config);
        assert_eq!(kept.client_info, valid.client_info);
        assert_eq!(kept.user_agent, valid.user_agent);

        let blocked_macos_tag = AnisetteClientInfo {
            client_info: "<MacBookAir10,1> <macOS;15.0;24A335> <com.apple.AuthKit/1>".into(),
            user_agent: "old".into(),
        };
        let normalized = normalize_remote_client_info_with(blocked_macos_tag, &default_config);
        assert_eq!(normalized.client_info, DEFAULT_DEVELOPER_CLIENT_INFO);

        let legacy_10_12 = AnisetteClientInfo {
            client_info: "<MacBookPro13,2> <Mac OS X;10.12.6;16G29> <com.apple.AuthKit/1>".into(),
            user_agent: "old".into(),
        };
        let normalized = normalize_remote_client_info_with(legacy_10_12, &default_config);
        assert_eq!(normalized.client_info, DEFAULT_DEVELOPER_CLIENT_INFO);
    }

    #[test]
    fn config_roundtrip_validation_and_reset_to_default() {
        let dir = std::env::temp_dir().join(format!("iresign-anisette-cfg-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        assert!(
            validate_config(
                "<Mac15,7> <Mac OS X;27.3;26C5035r> <com.apple.AuthKit/1>",
                "",
                false
            )
            .is_err()
        );
        assert!(validate_config("no-brackets", "akd/1.0", false).is_err());
        assert!(validate_config("<Mac>\n<line2>", "akd/1.0", false).is_err());

        let custom = validate_config(
            "  <Mac15,7> <Mac OS X;27.4;26D10> <com.apple.AuthKit/1>  ",
            "  akd/1.0 CFNetwork/3900 Darwin/27.4.0  ",
            true,
        )
        .unwrap();
        save_config_to(&dir, &custom).unwrap();
        let loaded = load_config_from(&dir);
        assert_eq!(loaded, custom);
        let view = settings_view_from(&dir);
        assert!(view.is_custom);
        assert!(view.force_custom_headers);
        assert_eq!(view.client_info, custom.client_info.unwrap());
        assert_eq!(view.user_agent, custom.user_agent.unwrap());

        let defaults = validate_config("", "", true).unwrap();
        save_config_to(&dir, &defaults).unwrap();
        assert!(!dir.join(CONFIG_FILE).exists());
        assert_eq!(load_config_from(&dir), AnisetteConfig::default());
        assert!(!settings_view_from(&dir).is_custom);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn normalize_remote_client_info_honors_custom_and_force_flags() {
        let server_info = AnisetteClientInfo {
            client_info: "<MacBookPro18,1> <Mac OS X;27.3;26C5035r> <com.apple.AuthKit/1>".into(),
            user_agent: "akd/1.0 server".into(),
        };
        let non_forced = AnisetteConfig {
            client_info: Some("<Mac15,7> <Mac OS X;27.4;26D10> <com.apple.AuthKit/1>".into()),
            user_agent: Some("akd/1.0 custom".into()),
            force_custom_headers: false,
        };
        assert_eq!(
            normalize_remote_client_info_with(server_info.clone(), &non_forced).client_info,
            server_info.client_info
        );

        let stale = AnisetteClientInfo {
            client_info: "<MacBookAir10,1> <macOS;15.0;24A335> <com.apple.AuthKit/1>".into(),
            user_agent: "old".into(),
        };
        assert_eq!(
            normalize_remote_client_info_with(stale, &non_forced).client_info,
            "<Mac15,7> <Mac OS X;27.4;26D10> <com.apple.AuthKit/1>"
        );

        let forced = AnisetteConfig {
            force_custom_headers: true,
            ..non_forced
        };
        let result = normalize_remote_client_info_with(server_info, &forced);
        assert_eq!(
            result.client_info,
            "<Mac15,7> <Mac OS X;27.4;26D10> <com.apple.AuthKit/1>"
        );
        assert_eq!(result.user_agent, "akd/1.0 custom");
    }

    #[tokio::test]
    async fn reset_state_clears_selected_storage_keys_without_touching_others() {
        let storage = InMemoryStorage::new();
        storage.store(IDENTITY_KEY, "builtin-id").unwrap();
        storage
            .store(crate::macadi::MAC_ADI_STATE_KEY, "mac-adi-state")
            .unwrap();
        storage
            .store(
                isideload::anisette::remote_v3::ANISETTE_STATE_KEY,
                "custom-state",
            )
            .unwrap();
        storage.store("session_meta", "keep-me").unwrap();

        assert!(reset_state_with("invalid", &storage).await.is_err());

        reset_state_with("builtin", &storage).await.unwrap();
        assert_eq!(storage.retrieve(IDENTITY_KEY).unwrap(), None);
        assert_eq!(
            storage.retrieve(crate::macadi::MAC_ADI_STATE_KEY).unwrap(),
            None
        );
        assert_eq!(
            storage
                .retrieve(isideload::anisette::remote_v3::ANISETTE_STATE_KEY)
                .unwrap()
                .as_deref(),
            Some("custom-state")
        );
        assert_eq!(
            storage.retrieve("session_meta").unwrap().as_deref(),
            Some("keep-me")
        );

        storage.store(IDENTITY_KEY, "builtin-id-2").unwrap();
        storage
            .store(crate::macadi::MAC_ADI_STATE_KEY, "mac-adi-state-2")
            .unwrap();
        reset_state_with("all", &storage).await.unwrap();
        assert_eq!(storage.retrieve(IDENTITY_KEY).unwrap(), None);
        assert_eq!(
            storage.retrieve(crate::macadi::MAC_ADI_STATE_KEY).unwrap(),
            None
        );
        assert_eq!(
            storage
                .retrieve(isideload::anisette::remote_v3::ANISETTE_STATE_KEY)
                .unwrap(),
            None
        );
        assert_eq!(
            storage.retrieve("session_meta").unwrap().as_deref(),
            Some("keep-me")
        );
    }
}
