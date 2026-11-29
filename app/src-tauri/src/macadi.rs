//! Emulated macOS CoreADI backend for built-in Anisette without external servers
//! or a Windows iCloud installation.
//!
//! Fetches the pinned x86_64 slice of Apple's CoreADI 4.19 library directly from
//! Apple's CDN via a single 3.47 MB HTTPS range request (verified with two SHA-256
//! hashes and never redistributed) and executes it inside a pure-Rust `icicle-vm`
//! x86_64 sandbox with a minimal synthetic macOS userland (MIT-derived from
//! `sacca97/os-findmy-e@374d838` and `parawanderer/OpenTagViewer`).
//!
//! `icicle_vm::Vm` is `!Send` (`Rc` snapshots), so a single dedicated worker
//! thread owns the VM for the process lifetime while [`MacAdiMachine`] implements
//! `coreadi::Machine: Send` safely via message passing.

use std::{
    collections::BTreeMap,
    fs::File,
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
    sync::{Mutex, mpsc},
    time::Duration,
};

use flate2::read::GzDecoder;
use isideload::util::storage::SideloadingStorage;
use rootcause::prelude::*;
use sha2::{Digest, Sha256};

use crate::coreadi::{AdiError, Machine, NOT_PROVISIONED};

pub const MAC_ADI_STATE_KEY: &str = "mac-adi-state-v1";

const ITUNES_DMG_URL: &str = "https://secure-appldnld.apple.com/itunes12/041-56365-20210413-79A5AC6D-6B0A-46EC-B399-5A381183E3BE/iTunes12.8.3.dmg";
const PAYLOAD_OFFSET: u64 = 184_678_769;
const PAYLOAD_LENGTH: usize = 3_471_595;
const PAYLOAD_SHA256: &str = "8a6c068c95036326eb2d2885fa60912ed0f7229d0939ae92934a70a3bb6cf025";
const FRAMEWORK_PATH: &str =
    "System/Library/PrivateFrameworks/CoreADI.framework/Versions/A/CoreADI";
const BUILD_SHA256: &str = "2eafc3c79c7f41a8afbfbeaaf23ee5dab5ad5bda55ec8e54dbc0ddf1d20ce630";
const DISPATCH_OFFSET: u64 = 0x979A0;
const CPU_TYPE_X86_64: u32 = 0x0100_0007;

const SLEIGH_ZIP: &[u8] = include_bytes!("../assets/x86-sleigh.zip");
const SLEIGH_ZIP_SHA256: &str = "57dcd3ced19d24cfe403fdec0ec16709f5dc3728a34a28183df03a24db51e6bc";

const DSID: i64 = -2;
const STORE_DIR: &str = "/Users/Shared/adi";
const STORE_MAGIC: &[u8; 4] = b"MAD1";
const MAX_UNPACKED_BYTES: usize = 64 * 1024 * 1024;

/// Thread-safe handle to the emulated macOS CoreADI engine running on its own OS thread.
pub struct MacAdiMachine {
    tx: Mutex<mpsc::Sender<Command>>,
}

type PairReply = mpsc::Sender<Result<(Vec<u8>, Vec<u8>), AdiError>>;

enum Command {
    SetHostUuid([u8; 16], mpsc::Sender<()>),
    IsProvisioned(mpsc::Sender<Result<bool, AdiError>>),
    Erase(mpsc::Sender<Result<(), AdiError>>),
    StartProvisioning(Vec<u8>, mpsc::Sender<Result<(Vec<u8>, u32), AdiError>>),
    EndProvisioning(u32, Vec<u8>, Vec<u8>, mpsc::Sender<Result<(), AdiError>>),
    DestroySession(u32, mpsc::Sender<Result<(), AdiError>>),
    SetRouting(u64, mpsc::Sender<Result<(), AdiError>>),
    Routing(mpsc::Sender<Result<u64, AdiError>>),
    RequestOtp(PairReply),
    Synchronize(Vec<u8>, PairReply),
}

impl MacAdiMachine {
    /// Downloads (if missing/corrupt) and verifies Apple's CoreADI 4.19 x86_64 binary,
    /// prepares the embedded x86-64 SLEIGH specs, and starts the VM worker thread.
    pub async fn open_async(
        cache_root: PathBuf,
        storage: Box<dyn SideloadingStorage>,
    ) -> Result<Self, Report> {
        let library = ensure_library(&cache_root).await?;
        tokio::task::spawn_blocking(move || Self::start_worker(&cache_root, library, storage))
            .await
            .map_err(|_| report!("CoreADI worker initialization failed"))?
    }

    fn start_worker(
        cache_root: &Path,
        library: Vec<u8>,
        storage: Box<dyn SideloadingStorage>,
    ) -> Result<Self, Report> {
        let sleigh_root = ensure_sleigh(cache_root)?;
        let (tx, rx) = mpsc::channel::<Command>();
        let (ready_tx, ready_rx) = mpsc::channel::<Result<(), String>>();

        std::thread::Builder::new()
            .name("iresign-macadi".into())
            .stack_size(8 * 1024 * 1024)
            .spawn(move || {
                let mut runtime = match AdiRuntime::new(&library, &sleigh_root, storage) {
                    Ok(rt) => {
                        let _ = ready_tx.send(Ok(()));
                        rt
                    }
                    Err(err) => {
                        let _ = ready_tx.send(Err(err));
                        return;
                    }
                };
                for cmd in rx {
                    match cmd {
                        Command::SetHostUuid(uuid, rep) => {
                            runtime.set_host_uuid(uuid);
                            let _ = rep.send(());
                        }
                        Command::IsProvisioned(rep) => {
                            let _ = rep.send(runtime.is_provisioned());
                        }
                        Command::Erase(rep) => {
                            let _ = rep.send(runtime.erase());
                        }
                        Command::StartProvisioning(spim, rep) => {
                            let _ = rep.send(runtime.start_provisioning(&spim));
                        }
                        Command::EndProvisioning(session, ptm, tk, rep) => {
                            let _ = rep.send(runtime.end_provisioning(session, &ptm, &tk));
                        }
                        Command::DestroySession(session, rep) => {
                            let _ = rep.send(runtime.destroy_session(session));
                        }
                        Command::SetRouting(routing, rep) => {
                            let _ = rep.send(runtime.set_routing(routing));
                        }
                        Command::Routing(rep) => {
                            let _ = rep.send(runtime.routing());
                        }
                        Command::RequestOtp(rep) => {
                            let _ = rep.send(runtime.request_otp());
                        }
                        Command::Synchronize(sim, rep) => {
                            let _ = rep.send(runtime.synchronize(&sim));
                        }
                    }
                }
            })
            .map_err(|_| report!("Could not spawn CoreADI worker thread"))?;

        match ready_rx.recv() {
            Ok(Ok(())) => Ok(Self { tx: Mutex::new(tx) }),
            Ok(Err(err)) => Err(report!("Failed to initialize Mac CoreADI: {err}")),
            Err(_) => Err(report!("CoreADI worker terminated during startup")),
        }
    }

    fn ask<R>(&self, build: impl FnOnce(mpsc::Sender<R>) -> Command) -> Result<R, AdiError> {
        let (rep_tx, rep_rx) = mpsc::channel();
        let tx = self.tx.lock().map_err(|_| AdiError(-45001))?;
        tx.send(build(rep_tx)).map_err(|_| AdiError(-45001))?;
        drop(tx);
        rep_rx.recv().map_err(|_| AdiError(-45001))
    }
}

impl Machine for MacAdiMachine {
    fn set_host_uuid(&self, uuid: [u8; 16]) {
        let _ = self.ask(|rep| Command::SetHostUuid(uuid, rep));
    }

    fn is_provisioned(&self) -> Result<bool, AdiError> {
        self.ask(Command::IsProvisioned)?
    }

    fn erase(&self) -> Result<(), AdiError> {
        self.ask(Command::Erase)?
    }

    fn start_provisioning(&self, spim: &[u8]) -> Result<(Vec<u8>, u32), AdiError> {
        self.ask(|rep| Command::StartProvisioning(spim.to_vec(), rep))?
    }

    fn end_provisioning(&self, session: u32, ptm: &[u8], tk: &[u8]) -> Result<(), AdiError> {
        self.ask(|rep| Command::EndProvisioning(session, ptm.to_vec(), tk.to_vec(), rep))?
    }

    fn destroy_session(&self, session: u32) -> Result<(), AdiError> {
        self.ask(|rep| Command::DestroySession(session, rep))?
    }

    fn set_routing(&self, routing: u64) -> Result<(), AdiError> {
        self.ask(|rep| Command::SetRouting(routing, rep))?
    }

    fn routing(&self) -> Result<u64, AdiError> {
        self.ask(Command::Routing)?
    }

    fn request_otp(&self) -> Result<(Vec<u8>, Vec<u8>), AdiError> {
        self.ask(Command::RequestOtp)?
    }

    fn synchronize(&self, sim: &[u8]) -> Result<(Vec<u8>, Vec<u8>), AdiError> {
        self.ask(|rep| Command::Synchronize(sim.to_vec(), rep))?
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Ensures Apple's Mac CoreADI library is cached locally and verified against pinned hashes.
async fn ensure_library(cache_root: &Path) -> Result<Vec<u8>, Report> {
    let dir = cache_root.join("mac-coreadi");
    let target = dir.join("CoreADI.x86_64");
    if let Ok(existing) = std::fs::read(&target)
        && sha256_hex(&existing) == BUILD_SHA256
    {
        return Ok(existing);
    }

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(60))
        .build()
        .context("Failed to initialize downloader for Apple CoreADI")?;
    let range = format!(
        "bytes={}-{}",
        PAYLOAD_OFFSET,
        PAYLOAD_OFFSET + PAYLOAD_LENGTH as u64 - 1
    );
    let resp = client
        .get(ITUNES_DMG_URL)
        .header(reqwest::header::RANGE, range)
        .send()
        .await
        .context("Failed to fetch CoreADI payload from Apple")?;
    if resp.status() != reqwest::StatusCode::PARTIAL_CONTENT {
        bail!("Apple returned unexpected HTTP status for CoreADI range request");
    }
    let payload = resp
        .bytes()
        .await
        .context("Failed to read CoreADI payload from Apple")?;
    if payload.len() != PAYLOAD_LENGTH {
        bail!("CoreADI payload size mismatch");
    }
    let library = extract_x86_64_coreadi(&payload, PAYLOAD_SHA256, BUILD_SHA256)?;

    std::fs::create_dir_all(&dir)?;
    let partial = target.with_extension("partial");
    let _ = std::fs::remove_file(&partial);
    {
        let mut f = File::create(&partial)?;
        f.write_all(&library)?;
        f.sync_all()?;
    }
    std::fs::rename(&partial, &target)?;
    Ok(library)
}

fn extract_x86_64_coreadi(
    payload_gz: &[u8],
    expected_payload_sha256: &str,
    expected_build_sha256: &str,
) -> Result<Vec<u8>, Report> {
    if sha256_hex(payload_gz) != expected_payload_sha256 {
        bail!("CoreADI payload SHA-256 verification failed");
    }
    let mut decoder = GzDecoder::new(Cursor::new(payload_gz)).take(MAX_UNPACKED_BYTES as u64 + 1);
    let mut cpio = Vec::new();
    decoder.read_to_end(&mut cpio)?;
    if cpio.len() > MAX_UNPACKED_BYTES {
        bail!("CoreADI cpio archive exceeded size limit");
    }
    let fat = extract_cpio_entry(&cpio, FRAMEWORK_PATH)?;
    let thin = extract_fat_slice(&fat, CPU_TYPE_X86_64)?;
    if sha256_hex(&thin) != expected_build_sha256 {
        bail!("Extracted CoreADI x86_64 binary SHA-256 verification failed");
    }
    Ok(thin)
}

fn extract_cpio_entry(cpio: &[u8], wanted: &str) -> Result<Vec<u8>, Report> {
    let mut pos = 0usize;
    while pos + 76 <= cpio.len() {
        if &cpio[pos..pos + 6] != b"070707" {
            bail!("Invalid cpio header in CoreADI payload");
        }
        let name_size = usize::from_str_radix(std::str::from_utf8(&cpio[pos + 59..pos + 65])?, 8)?;
        let file_size = usize::from_str_radix(std::str::from_utf8(&cpio[pos + 65..pos + 76])?, 8)?;
        let name_start = pos + 76;
        let data_start = name_start + name_size;
        if name_size == 0 || data_start + file_size > cpio.len() {
            bail!("Truncated entry in CoreADI cpio archive");
        }
        let raw_name = &cpio[name_start..data_start - 1];
        let name = std::str::from_utf8(raw_name)?;
        let clean = name.strip_prefix("./").unwrap_or(name);
        if clean == "TRAILER!!!" {
            break;
        }
        if clean == wanted && file_size > 0 {
            return Ok(cpio[data_start..data_start + file_size].to_vec());
        }
        pos = data_start + file_size;
    }
    bail!("CoreADI framework slice not found in cpio payload")
}

fn extract_fat_slice(fat: &[u8], cpu_type: u32) -> Result<Vec<u8>, Report> {
    if fat.len() < 8 || u32::from_be_bytes(fat[0..4].try_into().unwrap()) != 0xCAFE_BABE {
        bail!("CoreADI binary is not a Mach-O universal file");
    }
    let count = u32::from_be_bytes(fat[4..8].try_into().unwrap()) as usize;
    for i in 0..count.min(16) {
        let off = 8 + i * 20;
        if off + 20 > fat.len() {
            break;
        }
        let found_cpu = u32::from_be_bytes(fat[off..off + 4].try_into().unwrap());
        if found_cpu == cpu_type {
            let slice_off = u32::from_be_bytes(fat[off + 8..off + 12].try_into().unwrap()) as usize;
            let slice_len =
                u32::from_be_bytes(fat[off + 12..off + 16].try_into().unwrap()) as usize;
            if slice_off
                .checked_add(slice_len)
                .is_none_or(|end| end > fat.len())
            {
                bail!("CoreADI x86_64 slice lies outside file");
            }
            return Ok(fat[slice_off..slice_off + slice_len].to_vec());
        }
    }
    bail!("CoreADI universal binary contains no x86_64 slice")
}

/// Unpacks the embedded Apache-2.0 Ghidra x86-64 SLEIGH definition files into a verified cache folder.
fn ensure_sleigh(cache_root: &Path) -> Result<PathBuf, Report> {
    if sha256_hex(SLEIGH_ZIP) != SLEIGH_ZIP_SHA256 {
        bail!("Embedded x86 SLEIGH archive failed hash check");
    }
    let root = cache_root.join("sleigh-x86");
    let stamp = root.join(".stamp");
    let probe = root.join("x86/data/languages/x86-64.slaspec");
    if let Ok(existing) = std::fs::read_to_string(&stamp)
        && existing.trim() == SLEIGH_ZIP_SHA256
        && probe.is_file()
    {
        return Ok(root);
    }

    let staging = cache_root.join("sleigh-x86.partial");
    let _ = std::fs::remove_dir_all(&staging);
    std::fs::create_dir_all(&staging)?;

    let mut archive = zip::ZipArchive::new(Cursor::new(SLEIGH_ZIP))?;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        if entry.is_dir() {
            continue;
        }
        let rel = entry
            .enclosed_name()
            .ok_or_else(|| report!("Unsafe path in SLEIGH zip"))?
            .to_path_buf();
        if !rel.starts_with("x86/data/languages") {
            bail!("Unexpected entry in SLEIGH zip");
        }
        let out_path = staging.join(&rel);
        if let Some(parent) = out_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut out_file = File::create(&out_path)?;
        std::io::copy(&mut entry, &mut out_file)?;
    }
    std::fs::write(staging.join(".stamp"), format!("{SLEIGH_ZIP_SHA256}\n"))?;
    let _ = std::fs::remove_dir_all(&root);
    std::fs::rename(&staging, &root)?;
    Ok(root)
}

// ============================================================================
// ADI protocol framing & store persistence
// ============================================================================

struct AdiRuntime {
    vm: vm::Vm,
    storage: Box<dyn SideloadingStorage>,
    host_uuid: [u8; 16],
}

impl AdiRuntime {
    fn new(
        image: &[u8],
        sleigh_root: &Path,
        storage: Box<dyn SideloadingStorage>,
    ) -> Result<Self, String> {
        if sha256_hex(image) != BUILD_SHA256 {
            return Err("CoreADI build SHA-256 mismatch".into());
        }
        let mut vm = vm::Vm::new(image, sleigh_root)?;
        let mut host_uuid = [0u8; 16];
        if let Ok(Some(raw)) = storage.retrieve_data(MAC_ADI_STATE_KEY)
            && let Some(decoded) = decode_store(&raw)
        {
            host_uuid = decoded.host_uuid;
            vm.set_host_uuid(host_uuid);
            for (name, bytes) in decoded.files {
                vm.files_mut().insert(format!("{STORE_DIR}/{name}"), bytes);
            }
        }
        Ok(Self {
            vm,
            storage,
            host_uuid,
        })
    }

    fn set_host_uuid(&mut self, uuid: [u8; 16]) {
        self.host_uuid = uuid;
        self.vm.set_host_uuid(uuid);
    }

    fn save_store(&self) -> Result<(), AdiError> {
        let bytes = encode_store(self.host_uuid, self.vm.files()).ok_or(AdiError(-45001))?;
        self.storage
            .store_data(MAC_ADI_STATE_KEY, &bytes)
            .map_err(|_| AdiError(-45001))
    }

    fn begin_session(&mut self) -> Result<(), AdiError> {
        self.vm.files_mut().remove(&format!("{STORE_DIR}/adi.pb"));
        self.vm.reset_session().map_err(|_| AdiError(-45001))?;
        self.call_status("Initialize", &[]).map(|_| ())
    }

    fn call_status(&mut self, op: &str, message: &[u8]) -> Result<i32, AdiError> {
        let (status, _) = self.call_raw(op, message)?;
        Ok(status)
    }

    fn call_raw(&mut self, op: &str, message: &[u8]) -> Result<(i32, u64), AdiError> {
        self.vm.scratch_reset();
        let mut buf = vec![0u8; 0x800.max(8 + message.len())];
        buf[3] = 1;
        buf[7] = 1;
        buf[8..8 + message.len()].copy_from_slice(message);
        let buf_addr = self.vm.scratch(buf.len());
        self.vm
            .write(buf_addr, &buf)
            .map_err(|_| AdiError(-45001))?;

        let params = self.vm.scratch(0x20);
        self.vm
            .write(params, &[0u8; 0x20])
            .map_err(|_| AdiError(-45001))?;
        self.vm
            .write_u64(params, buf_addr)
            .map_err(|_| AdiError(-45001))?;
        self.vm
            .write_u32(params + 0x08, (8 + message.len()) as u32)
            .map_err(|_| AdiError(-45001))?;
        self.vm
            .write_u32(params + 0x0C, 4)
            .map_err(|_| AdiError(-45001))?;
        self.vm
            .write_u32(params + 0x10, 0)
            .map_err(|_| AdiError(-45001))?;

        let rc = self
            .vm
            .invoke(DISPATCH_OFFSET, &[u64::from(adi_code(op)), params])
            .map_err(|_| AdiError(-45001))? as u32 as i32;
        if rc < 0 {
            return Err(AdiError(rc));
        }
        let ret_bytes = self.vm.read(buf_addr, 4).map_err(|_| AdiError(-45001))?;
        let ret = i32::from_be_bytes(ret_bytes.try_into().unwrap());
        self.vm
            .write(buf_addr + 4, &[0u8; 4])
            .map_err(|_| AdiError(-45001))?;
        if ret < 0 {
            return Err(AdiError(ret));
        }
        Ok((ret, buf_addr))
    }

    fn cell(&mut self, v: u64) -> Result<u64, AdiError> {
        let a = self.vm.scratch(8);
        self.vm.write_u64(a, v).map_err(|_| AdiError(-45001))?;
        Ok(a)
    }

    fn input(&mut self, data: &[u8]) -> Result<u64, AdiError> {
        let a = self.vm.scratch(data.len().max(16));
        if !data.is_empty() {
            self.vm.write(a, data).map_err(|_| AdiError(-45001))?;
        }
        Ok(a)
    }

    fn slice(&mut self, ptr: u64, len: u64) -> Result<Vec<u8>, AdiError> {
        let p = self.vm.read_u64(ptr).map_err(|_| AdiError(-45001))?;
        let n = self.vm.read_u32(len).map_err(|_| AdiError(-45001))?;
        if p == 0 || n == 0 || n > 64 * 1024 {
            return Ok(Vec::new());
        }
        self.vm.read(p, n as usize).map_err(|_| AdiError(-45001))
    }

    fn is_provisioned(&mut self) -> Result<bool, AdiError> {
        self.begin_session()?;
        match self.call_status("IsMachineProvisioned", &DSID.to_be_bytes()) {
            Ok(_) => Ok(true),
            Err(AdiError(NOT_PROVISIONED)) => Ok(false),
            Err(err) => Err(err),
        }
    }

    fn erase(&mut self) -> Result<(), AdiError> {
        let _ = self.begin_session();
        let _ = self.call_status("Erase", &DSID.to_be_bytes());
        self.vm.files_mut().clear();
        let _ = self.storage.delete(MAC_ADI_STATE_KEY);
        Ok(())
    }

    fn start_provisioning(&mut self, spim: &[u8]) -> Result<(Vec<u8>, u32), AdiError> {
        self.begin_session()?;
        let spim_buf = self.input(spim)?;
        let (cpim_p, cpim_l, session_p) = (self.cell(0)?, self.cell(0)?, self.cell(0)?);
        let mut msg = DSID.to_be_bytes().to_vec();
        msg.extend(spim_buf.to_be_bytes());
        msg.extend((spim.len() as u32).to_be_bytes());
        for v in [cpim_p, cpim_l, session_p] {
            msg.extend(v.to_be_bytes());
        }
        self.call_status("ProvisioningStart", &msg)?;
        let cpim = self.slice(cpim_p, cpim_l)?;
        let session = self.vm.read_u32(session_p).map_err(|_| AdiError(-45001))?;
        if cpim.is_empty() {
            let _ = self.destroy_session(session);
            return Err(AdiError(-45001));
        }
        Ok((cpim, session))
    }

    fn end_provisioning(&mut self, session: u32, ptm: &[u8], tk: &[u8]) -> Result<(), AdiError> {
        let (ptm_buf, tk_buf) = (self.input(ptm)?, self.input(tk)?);
        let mut msg = session.to_be_bytes().to_vec();
        msg.extend(ptm_buf.to_be_bytes());
        msg.extend((ptm.len() as u32).to_be_bytes());
        msg.extend(tk_buf.to_be_bytes());
        msg.extend((tk.len() as u32).to_be_bytes());
        self.call_status("ProvisioningEnd", &msg)?;
        self.vm.files_mut().remove(&format!("{STORE_DIR}/adi.pb"));
        self.save_store()
    }

    fn destroy_session(&mut self, session: u32) -> Result<(), AdiError> {
        self.call_status("ProvisioningSessionDestroy", &session.to_be_bytes())?;
        Ok(())
    }

    fn set_routing(&mut self, routing: u64) -> Result<(), AdiError> {
        let mut msg = DSID.to_be_bytes().to_vec();
        msg.extend(routing.to_be_bytes());
        self.call_status("SetIDMSRouting", &msg)?;
        self.save_store()
    }

    fn routing(&mut self) -> Result<u64, AdiError> {
        let cell = self.cell(0)?;
        let mut msg = DSID.to_be_bytes().to_vec();
        msg.extend(cell.to_be_bytes());
        self.call_status("GetIDMSRouting", &msg)?;
        self.vm.read_u64(cell).map_err(|_| AdiError(-45001))
    }

    fn request_otp(&mut self) -> Result<(Vec<u8>, Vec<u8>), AdiError> {
        self.begin_session()?;
        let (mid_p, mid_l, otp_p, otp_l) =
            (self.cell(0)?, self.cell(0)?, self.cell(0)?, self.cell(0)?);
        let mut msg = DSID.to_be_bytes().to_vec();
        for v in [mid_p, mid_l, otp_p, otp_l] {
            msg.extend(v.to_be_bytes());
        }
        self.call_status("RequestOTP", &msg)?;
        let mid = self.slice(mid_p, mid_l)?;
        let otp = self.slice(otp_p, otp_l)?;
        if !mid.is_empty()
            && let Ok(ptr) = self.vm.read_u64(mid_p)
        {
            let _ = self.call_status("StorageDispose", &ptr.to_be_bytes());
        }
        if mid.is_empty() || otp.is_empty() {
            return Err(AdiError(-45001));
        }
        self.save_store()?;
        Ok((mid, otp))
    }

    fn synchronize(&mut self, sim: &[u8]) -> Result<(Vec<u8>, Vec<u8>), AdiError> {
        self.begin_session()?;
        let sim_buf = self.input(sim)?;
        let (mid_p, mid_l, srm_p, srm_l) =
            (self.cell(0)?, self.cell(0)?, self.cell(0)?, self.cell(0)?);
        let mut msg = DSID.to_be_bytes().to_vec();
        msg.extend(sim_buf.to_be_bytes());
        msg.extend((sim.len() as u32).to_be_bytes());
        for v in [mid_p, mid_l, srm_p, srm_l] {
            msg.extend(v.to_be_bytes());
        }
        self.call_status("Synchronize", &msg)?;
        let mid = self.slice(mid_p, mid_l)?;
        let srm = self.slice(srm_p, srm_l)?;
        self.save_store()?;
        Ok((mid, srm))
    }
}

fn adi_code(name: &str) -> u32 {
    match name {
        "Initialize" => 0x12DB_31C5,
        "IsMachineProvisioned" => 0xB0ED_A7AF,
        "ProvisioningStart" => 0x716B_D86C,
        "ProvisioningEnd" => 0x0B2B_3196,
        "ProvisioningSessionDestroy" => 0x55A6_37C0,
        "SetIDMSRouting" => 0x632B_8D6E,
        "GetIDMSRouting" => 0x85FE_63B0,
        "Synchronize" => 0xA549_51EC,
        "Erase" => 0x7715_488C,
        "RequestOTP" => 0xCFE0_B46A,
        "StorageDispose" => 0x3E58_E7F9,
        _ => unreachable!("unknown ADI op"),
    }
}

fn encode_store(host_uuid: [u8; 16], files: &BTreeMap<String, Vec<u8>>) -> Option<Vec<u8>> {
    let prefix = format!("{STORE_DIR}/");
    let mut out = Vec::with_capacity(20 + files.len() * 680);
    out.extend_from_slice(STORE_MAGIC);
    out.extend_from_slice(&host_uuid);
    for (path, data) in files {
        let Some(name) = path.strip_prefix(&prefix) else {
            continue;
        };
        // Never persist legacy whole-machine `adi.pb`: when present, CoreADI skips `adi-*.pb`.
        if name == "adi.pb" || name.ends_with(".lck") || data.is_empty() {
            continue;
        }
        let name_len = u16::try_from(name.len()).ok()?;
        let data_len = u32::try_from(data.len()).ok()?;
        out.extend_from_slice(&name_len.to_le_bytes());
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(&data_len.to_le_bytes());
        out.extend_from_slice(data);
    }
    Some(out)
}

struct DecodedStore {
    host_uuid: [u8; 16],
    files: BTreeMap<String, Vec<u8>>,
}

fn decode_store(raw: &[u8]) -> Option<DecodedStore> {
    if raw.len() < 20 || &raw[..4] != STORE_MAGIC {
        return None;
    }
    let host_uuid: [u8; 16] = raw[4..20].try_into().ok()?;
    let mut files = BTreeMap::new();
    let mut pos = 20usize;
    while pos < raw.len() {
        let name_len = usize::from(u16::from_le_bytes(raw.get(pos..pos + 2)?.try_into().ok()?));
        pos += 2;
        let name_end = pos.checked_add(name_len)?;
        let name = std::str::from_utf8(raw.get(pos..name_end)?).ok()?;
        pos = name_end;
        let data_len = u32::from_le_bytes(raw.get(pos..pos + 4)?.try_into().ok()?) as usize;
        pos += 4;
        let data_end = pos.checked_add(data_len)?;
        let data = raw.get(pos..data_end)?;
        pos = data_end;
        if name != "adi.pb" && !name.ends_with(".lck") && !data.is_empty() {
            files.insert(name.to_string(), data.to_vec());
        }
    }
    Some(DecodedStore { host_uuid, files })
}

// ============================================================================
// Minimal thin x86_64 Mach-O loader (from sacca97/os-findmy-e@374d838, MIT)
// ============================================================================

mod macho {
    const MH_MAGIC_64: u32 = 0xFEED_FACF;
    const LC_SEGMENT_64: u32 = 0x19;
    const LC_DYLD_INFO: u32 = 0x22;
    const LC_DYLD_INFO_ONLY: u32 = 0x8000_0022;

    pub struct Segment {
        pub vmaddr: u64,
        pub vmsize: u64,
        pub fileoff: u64,
        pub filesize: u64,
        pub writable: bool,
    }

    pub struct Bind {
        pub address: u64,
        pub symbol: String,
        pub addend: i64,
    }

    pub struct MachO {
        pub segments: Vec<Segment>,
        binds: Vec<Bind>,
    }

    fn u32_at(d: &[u8], o: usize) -> Result<u32, String> {
        d.get(o..o + 4)
            .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
            .ok_or_else(|| "Mach-O truncated".to_string())
    }

    fn u64_at(d: &[u8], o: usize) -> Result<u64, String> {
        d.get(o..o + 8)
            .map(|b| u64::from_le_bytes(b.try_into().unwrap()))
            .ok_or_else(|| "Mach-O truncated".to_string())
    }

    fn uleb(d: &[u8], mut o: usize) -> Result<(u64, usize), String> {
        let (mut v, mut shift) = (0u64, 0u32);
        loop {
            let b = *d
                .get(o)
                .ok_or_else(|| "Mach-O truncated uleb".to_string())?;
            o += 1;
            if shift < 64 {
                v |= u64::from(b & 0x7F) << shift;
            }
            shift += 7;
            if b & 0x80 == 0 {
                return Ok((v, o));
            }
        }
    }

    fn sleb(d: &[u8], mut o: usize) -> Result<(i64, usize), String> {
        let (mut v, mut shift) = (0i64, 0u32);
        loop {
            let b = *d
                .get(o)
                .ok_or_else(|| "Mach-O truncated sleb".to_string())?;
            o += 1;
            if shift < 64 {
                v |= i64::from(b & 0x7F) << shift;
            }
            shift += 7;
            if b & 0x80 == 0 {
                if shift < 64 && (b & 0x40) != 0 {
                    v |= !0i64 << shift;
                }
                return Ok((v, o));
            }
        }
    }

    impl MachO {
        pub fn parse(data: &[u8]) -> Result<Self, String> {
            if u32_at(data, 0)? != MH_MAGIC_64 {
                return Err("not thin 64-bit Mach-O".into());
            }
            let ncmds = u32_at(data, 16)? as usize;
            let (mut off, mut segments) = (32usize, Vec::new());
            let (mut bind, mut lazy) = ((0usize, 0usize), (0usize, 0usize));
            for _ in 0..ncmds {
                let (cmd, cmdsize) = (u32_at(data, off)?, u32_at(data, off + 4)? as usize);
                if cmd == LC_SEGMENT_64 {
                    let seg = Segment {
                        vmaddr: u64_at(data, off + 24)?,
                        vmsize: u64_at(data, off + 32)?,
                        fileoff: u64_at(data, off + 40)?,
                        filesize: u64_at(data, off + 48)?,
                        writable: (u32_at(data, off + 60)? & 2) != 0,
                    };
                    segments.push(seg);
                } else if cmd == LC_DYLD_INFO || cmd == LC_DYLD_INFO_ONLY {
                    bind = (
                        u32_at(data, off + 16)? as usize,
                        u32_at(data, off + 20)? as usize,
                    );
                    lazy = (
                        u32_at(data, off + 32)? as usize,
                        u32_at(data, off + 36)? as usize,
                    );
                }
                off += cmdsize;
            }
            let mut binds = Vec::new();
            for (o, s) in [bind, lazy] {
                if s != 0 {
                    let end = o + s;
                    if end > data.len() {
                        return Err("dyld bind stream outside image".into());
                    }
                    decode_binds(&data[o..end], &segments, &mut binds)?;
                }
            }
            Ok(MachO { segments, binds })
        }

        pub fn bind_symbols(&self) -> Vec<&str> {
            let mut seen = Vec::new();
            for b in &self.binds {
                if !seen.contains(&b.symbol.as_str()) {
                    seen.push(b.symbol.as_str());
                }
            }
            seen
        }

        pub fn binds(&self) -> &[Bind] {
            &self.binds
        }
    }

    pub fn decode_binds(
        ops: &[u8],
        segments: &[Segment],
        out: &mut Vec<Bind>,
    ) -> Result<(), String> {
        let (mut p, mut seg_idx, mut seg_off, mut addend, mut sym) =
            (0usize, 0usize, 0u64, 0i64, String::new());
        let mut emit = |si: usize, so: u64, sym: &str, addend: i64| -> Result<(), String> {
            let seg = segments
                .get(si)
                .ok_or_else(|| "bind segment index invalid".to_string())?;
            out.push(Bind {
                address: seg.vmaddr.wrapping_add(so),
                symbol: sym.to_string(),
                addend,
            });
            Ok(())
        };
        while p < ops.len() {
            let op = ops[p];
            let (kind, imm) = (op & 0xF0, op & 0x0F);
            p += 1;
            match kind {
                0x00 | 0x10 | 0x30 | 0x50 => {}
                0x20 => {
                    let (_, next) = uleb(ops, p)?;
                    p = next;
                }
                0x40 => {
                    let end = ops[p..]
                        .iter()
                        .position(|&b| b == 0)
                        .ok_or_else(|| "unterminated bind symbol".to_string())?;
                    sym = String::from_utf8_lossy(&ops[p..p + end]).into_owned();
                    p += end + 1;
                }
                0x60 => {
                    let (a, next) = sleb(ops, p)?;
                    addend = a;
                    p = next;
                }
                0x70 => {
                    seg_idx = imm as usize;
                    let (o, next) = uleb(ops, p)?;
                    seg_off = o;
                    p = next;
                }
                0x80 => {
                    let (step, next) = uleb(ops, p)?;
                    seg_off = seg_off.wrapping_add(step);
                    p = next;
                }
                0x90 => {
                    emit(seg_idx, seg_off, &sym, addend)?;
                    seg_off = seg_off.wrapping_add(8);
                }
                0xA0 => {
                    emit(seg_idx, seg_off, &sym, addend)?;
                    let (step, next) = uleb(ops, p)?;
                    seg_off = seg_off.wrapping_add(8).wrapping_add(step);
                    p = next;
                }
                0xB0 => {
                    emit(seg_idx, seg_off, &sym, addend)?;
                    seg_off = seg_off.wrapping_add(8 + u64::from(imm) * 8);
                }
                0xC0 => {
                    let (count, next) = uleb(ops, p)?;
                    let (skip, next) = uleb(ops, next)?;
                    p = next;
                    for _ in 0..count {
                        emit(seg_idx, seg_off, &sym, addend)?;
                        seg_off = seg_off.wrapping_add(8).wrapping_add(skip);
                    }
                }
                _ => return Err(format!("unsupported dyld bind opcode {op:#x}")),
            }
        }
        Ok(())
    }
}

// ============================================================================
// Icicle x86_64 VM & synthetic macOS userland (MIT/Apache-2.0)
// ============================================================================

mod vm {
    use super::macho::MachO;
    use icicle_vm::{
        VmExit,
        cpu::{Config, ValueSource, exec::helpers::PcodeOpHelper, mem::perm},
    };
    use pcode::{Value, VarNode};
    use std::{
        collections::{BTreeMap, HashMap, HashSet},
        path::Path,
        time::{SystemTime, UNIX_EPOCH},
    };

    const PAGE: u64 = 0x1000;
    const RETURN_ADDRESS: u64 = 0x4000_0000;
    const HEAP_ADDRESS: u64 = 0x4001_0000;
    const HEAP_SIZE: u64 = 0x0100_0000;
    const STACK_ADDRESS: u64 = 0x5000_0000;
    const STACK_SIZE: u64 = 0x0020_0000;
    const STUB_ADDRESS: u64 = 0x6000_0000;
    const STUB_SIZE: u64 = 0x2_0000;
    const DATA_ADDRESS: u64 = 0x6002_0000;
    const DATA_SIZE: u64 = 0x2_0000;
    const SCRATCH_ADDRESS: u64 = 0x6004_0000;
    const SCRATCH_SIZE: u64 = 0x4_0000;
    const OBJECT_ADDRESS: u64 = 0x6008_0000;
    const OBJECT_SIZE: u64 = 0x4_0000;
    const SLOT: u64 = 0x10;
    const STORE_DIR: &str = super::STORE_DIR;

    const STAT_SIZE: usize = 144;
    const STATFS_SIZE: usize = 2168;
    const S_IFDIR: u16 = 0o040000;
    const S_IFREG: u16 = 0o100000;
    const O_CREAT: u64 = 0x0200;
    const O_TRUNC: u64 = 0x0400;
    const ENOENT: u64 = 2;
    const EBADF: u64 = 9;
    const EEXIST: u64 = 17;
    const EISDIR: u64 = 21;

    const DATA_SYMBOLS: [&str; 10] = [
        "stack_chk_guard",
        "kCFAllocatorDefault",
        "kCFBooleanFalse",
        "kCFBooleanTrue",
        "kCFErrorDomainOSStatus",
        "kCFURLFileSecurityKey",
        "kCFURLIsDirectoryKey",
        "kCFURLIsHiddenKey",
        "kCFURLTypeIdentifierKey",
        "kUTTypePlainText",
    ];

    fn norm(s: &str) -> &str {
        s.trim_start_matches('_')
    }

    #[derive(Clone, Copy)]
    enum H {
        Abort,
        Ret(u64),
        Random32,
        Arc4Buf,
        HostUuid,
        TimeOfDay,
        Errno,
        ObjcMsgSend,
        Malloc,
        Open,
        Close,
        Read,
        Write,
        Lstat,
        Fstat,
        Statfs,
        Mkdir,
        Unlink,
        Chmod,
        Ftruncate,
        Getenv,
        CfurlCreate,
        CfurlCopyProp,
    }

    fn handler_for(name: &str) -> Option<H> {
        Some(match name {
            "stack_chk_fail" => H::Abort,
            "pthread_rwlock_init"
            | "pthread_rwlock_rdlock"
            | "pthread_rwlock_wrlock"
            | "pthread_rwlock_unlock"
            | "pthread_rwlock_destroy" => H::Ret(0),
            "getuid" => H::Ret(501),
            "umask" => H::Ret(0o022),
            "arc4random" => H::Random32,
            "arc4random_buf" => H::Arc4Buf,
            "gethostuuid" => H::HostUuid,
            "gettimeofday" => H::TimeOfDay,
            "error" => H::Errno,
            "objc_msgSend" => H::ObjcMsgSend,
            "NSVersionOfRunTimeLibrary" => H::Ret(0x1_0000_0000),
            "CFErrorGetCode"
            | "CFErrorGetDomain"
            | "CFRelease"
            | "CSBackupIsItemExcluded"
            | "notify_post" => H::Ret(0),
            "CSBackupSetItemExcluded"
            | "CFFileSecuritySetMode"
            | "CFURLSetResourcePropertyForKey" => H::Ret(1),
            "malloc" => H::Malloc,
            "free" | "fchmod" | "fcntl" | "lockf" => H::Ret(0),
            "open" => H::Open,
            "close" => H::Close,
            "read" => H::Read,
            "write" => H::Write,
            "lstat$INODE64" | "stat$INODE64" => H::Lstat,
            "fstat$INODE64" => H::Fstat,
            "statfs$INODE64" => H::Statfs,
            "mkdir" => H::Mkdir,
            "unlink" => H::Unlink,
            "chmod" => H::Chmod,
            "ftruncate" => H::Ftruncate,
            "getenv" => H::Getenv,
            "CFURLCreateFromFileSystemRepresentation" => H::CfurlCreate,
            "CFURLCopyResourcePropertyForKey" => H::CfurlCopyProp,
            _ => return None,
        })
    }

    #[derive(Clone, Copy)]
    #[allow(clippy::upper_case_acronyms)]
    enum Reg {
        RAX = 0,
        RBP = 1,
        RSP = 2,
        RIP = 3,
        RDI = 4,
        RSI = 5,
        RDX = 6,
        RCX = 7,
        R8 = 8,
        R9 = 9,
    }

    struct Cpu {
        vm: icicle_vm::Vm,
        regs: [VarNode; 10],
    }

    impl Cpu {
        fn new(sleigh_root: &Path) -> Result<Self, String> {
            let config = Config {
                enable_jit: true,
                enable_shadow_stack: false,
                ..Config::from_target_triple("x86_64-none")
            };
            let mut vm = icicle_vm::build_with_path(&config, sleigh_root)
                .map_err(|e| format!("icicle build: {e:?}"))?;
            for &(name, func) in extra_x86_helpers() {
                if let Some(id) = vm.cpu.arch.sleigh.get_userop(name) {
                    vm.cpu.set_helper(id, func);
                }
            }
            let names = [
                "RAX", "RBP", "RSP", "RIP", "RDI", "RSI", "RDX", "RCX", "R8", "R9",
            ];
            let regs = names.map(|n| vm.cpu.arch.sleigh.get_varnode(n).expect(n));
            Ok(Self { vm, regs })
        }

        fn reg_read(&mut self, r: Reg) -> u64 {
            if let Reg::RIP = r {
                return self.vm.cpu.read_pc();
            }
            self.vm.cpu.read_reg(self.regs[r as usize])
        }

        fn reg_write(&mut self, r: Reg, v: u64) {
            if let Reg::RIP = r {
                self.vm.cpu.write_pc(v);
            } else {
                self.vm.cpu.write_reg(self.regs[r as usize], v);
            }
        }

        fn mem_write(&mut self, addr: u64, data: &[u8]) -> Result<(), String> {
            self.vm
                .cpu
                .mem
                .write_bytes(addr, data, perm::NONE)
                .map_err(|e| format!("write {addr:#x}: {e:?}"))
        }

        fn mem_read(&mut self, addr: u64, len: usize) -> Result<Vec<u8>, String> {
            let mut buf = vec![0u8; len];
            self.vm
                .cpu
                .mem
                .read_bytes(addr, &mut buf, perm::NONE)
                .map_err(|e| format!("read {addr:#x}: {e:?}"))?;
            Ok(buf)
        }

        fn mem_map(&mut self, addr: u64, len: u64) -> Result<(), String> {
            let mapping = icicle_vm::cpu::mem::Mapping {
                perm: perm::READ | perm::WRITE | perm::EXEC,
                value: 0,
            };
            if self.vm.cpu.mem.map_memory_len(addr, len, mapping) {
                Ok(())
            } else {
                Err(format!("map {addr:#x}"))
            }
        }

        fn mem_unmap(&mut self, addr: u64, len: u64) -> Result<(), String> {
            if self.vm.cpu.mem.unmap_memory_len(addr, len) {
                Ok(())
            } else {
                Err(format!("unmap {addr:#x}"))
            }
        }
    }

    struct Fd {
        path: String,
        off: usize,
    }

    #[derive(Default)]
    struct Env {
        handlers: HashMap<u64, H>,
        object_of: HashMap<String, u64>,
        key_by_object: HashMap<u64, String>,
        heap_cur: u64,
        scratch_cur: u64,
        scratch_base: u64,
        obj_cur: u64,
        next_url: u64,
        errno_addr: u64,
        getenv_addr: HashMap<&'static str, u64>,
        files: BTreeMap<String, Vec<u8>>,
        dirs: HashSet<String>,
        fds: HashMap<u64, Fd>,
        next_fd: u64,
        urls: HashMap<u64, String>,
        host_uuid: [u8; 16],
        fault: Option<String>,
    }

    fn arg(cpu: &mut Cpu, i: usize) -> u64 {
        let r = [Reg::RDI, Reg::RSI, Reg::RDX, Reg::RCX, Reg::R8, Reg::R9][i];
        cpu.reg_read(r)
    }

    fn cstr(cpu: &mut Cpu, addr: u64) -> String {
        let mut out = Vec::new();
        while out.len() < 4096 {
            match cpu.mem_read(addr + out.len() as u64, 1) {
                Ok(b) if b[0] != 0 => out.push(b[0]),
                _ => break,
            }
        }
        String::from_utf8_lossy(&out).into_owned()
    }

    fn r64(cpu: &mut Cpu, addr: u64) -> u64 {
        cpu.mem_read(addr, 8)
            .map(|b| u64::from_le_bytes(b.try_into().unwrap()))
            .unwrap_or(0)
    }

    fn inode(path: &str) -> u64 {
        let mut crc = !0u32;
        for &b in path.as_bytes() {
            crc ^= u32::from(b);
            for _ in 0..8 {
                crc = (crc >> 1) ^ (0xEDB8_8320 & (!(crc & 1)).wrapping_add(1));
            }
        }
        0x10000 + u64::from(!crc & 0xF_FFFF)
    }

    impl Env {
        fn bump_scratch(&mut self, size: u64) -> u64 {
            let addr = self.scratch_cur;
            self.scratch_cur += (size + 0xF) & !0xF;
            addr
        }

        fn fail(&self, cpu: &mut Cpu, err: u64) -> u64 {
            let _ = cpu.mem_write(self.errno_addr, &(err as u32).to_le_bytes());
            u64::MAX
        }

        fn fill_stat(&self, cpu: &mut Cpu, addr: u64, path: &str, is_dir: bool, size: i64) {
            let mut b = [0u8; STAT_SIZE];
            b[0..4].copy_from_slice(&0x100_0003u32.to_le_bytes());
            b[4..6]
                .copy_from_slice(&((if is_dir { S_IFDIR } else { S_IFREG }) | 0o755).to_le_bytes());
            b[6..8].copy_from_slice(&(if is_dir { 2u16 } else { 1 }).to_le_bytes());
            b[8..16].copy_from_slice(&inode(path).to_le_bytes());
            b[16..20].copy_from_slice(&501u32.to_le_bytes());
            b[20..24].copy_from_slice(&20u32.to_le_bytes());
            b[96..104].copy_from_slice(&size.to_le_bytes());
            b[104..112].copy_from_slice(&((size + 511) / 512).to_le_bytes());
            b[112..116].copy_from_slice(&4096i32.to_le_bytes());
            let _ = cpu.mem_write(addr, &b);
        }

        fn call(&mut self, cpu: &mut Cpu, h: H) -> Option<u64> {
            Some(match h {
                H::Abort => {
                    self.fault = Some("stack check failed".into());
                    return None;
                }
                H::Ret(v) => v,
                H::Random32 => u64::from(rand::random::<u32>()),
                H::Arc4Buf => {
                    let (buf, n) = (arg(cpu, 0), arg(cpu, 1) as usize);
                    let mut bytes = vec![0u8; n.min(64 * 1024)];
                    rand::RngCore::fill_bytes(&mut rand::thread_rng(), &mut bytes);
                    let _ = cpu.mem_write(buf, &bytes);
                    0
                }
                H::HostUuid => {
                    let buf = arg(cpu, 0);
                    let _ = cpu.mem_write(buf, &self.host_uuid);
                    0
                }
                H::TimeOfDay => {
                    let tv = arg(cpu, 0);
                    if tv != 0 {
                        let d = SystemTime::now()
                            .duration_since(UNIX_EPOCH)
                            .unwrap_or_default();
                        let _ = cpu.mem_write(tv, &d.as_secs().to_le_bytes());
                        let _ = cpu.mem_write(tv + 8, &u64::from(d.subsec_micros()).to_le_bytes());
                    }
                    0
                }
                H::Errno => self.errno_addr,
                H::ObjcMsgSend => {
                    let sel_ptr = arg(cpu, 1);
                    let sel = cstr(cpu, sel_ptr);
                    match sel.as_str() {
                        "processInfo" => {
                            let a = self.obj_cur;
                            self.obj_cur += 0x100;
                            a
                        }
                        "operatingSystem" => 0x0D,
                        "isOperatingSystemAtLeastVersion:" => 1,
                        _ => 0,
                    }
                }
                H::Malloc => {
                    let size = (arg(cpu, 0).max(0x20) + 0xF) & !0xF;
                    let addr = self.heap_cur;
                    if addr + size > HEAP_ADDRESS + HEAP_SIZE {
                        self.fault = Some("emulated heap exhausted".into());
                        return None;
                    }
                    self.heap_cur = addr + size;
                    addr
                }
                H::Open => {
                    let path_ptr = arg(cpu, 0);
                    let path = cstr(cpu, path_ptr);
                    let flags = arg(cpu, 1);
                    if let Some(f) = self.files.get_mut(&path) {
                        if flags & O_TRUNC != 0 {
                            f.clear();
                        }
                    } else if flags & O_CREAT != 0 {
                        self.files.insert(path.clone(), Vec::new());
                    } else if self.dirs.contains(&path) {
                        return Some(self.fail(cpu, EISDIR));
                    } else {
                        return Some(self.fail(cpu, ENOENT));
                    }
                    let fd = self.next_fd;
                    self.next_fd += 1;
                    self.fds.insert(fd, Fd { path, off: 0 });
                    fd
                }
                H::Close => {
                    self.fds.remove(&arg(cpu, 0));
                    0
                }
                H::Read => {
                    let (fd, buf, n) = (arg(cpu, 0), arg(cpu, 1), arg(cpu, 2) as usize);
                    let Some(info) = self.fds.get_mut(&fd) else {
                        return Some(self.fail(cpu, EBADF));
                    };
                    let data = self.files.get(&info.path).map(Vec::as_slice).unwrap_or(&[]);
                    let start = info.off.min(data.len());
                    let chunk = &data[start..(start + n).min(data.len())];
                    let _ = cpu.mem_write(buf, chunk);
                    info.off += chunk.len();
                    chunk.len() as u64
                }
                H::Write => {
                    let (fd, buf, n) = (arg(cpu, 0), arg(cpu, 1), arg(cpu, 2) as usize);
                    let Some(info) = self.fds.get_mut(&fd) else {
                        return Some(self.fail(cpu, EBADF));
                    };
                    let payload = cpu.mem_read(buf, n).unwrap_or_default();
                    let data = self.files.entry(info.path.clone()).or_default();
                    if info.off > data.len() {
                        data.resize(info.off, 0);
                    }
                    let end = info.off + payload.len();
                    if end > data.len() {
                        data.resize(end, 0);
                    }
                    data[info.off..end].copy_from_slice(&payload);
                    info.off = end;
                    n as u64
                }
                H::Lstat => {
                    let path_ptr = arg(cpu, 0);
                    let path = cstr(cpu, path_ptr);
                    let buf = arg(cpu, 1);
                    if let Some(f) = self.files.get(&path) {
                        self.fill_stat(cpu, buf, &path, false, f.len() as i64);
                        0
                    } else if self.dirs.contains(&path) {
                        self.fill_stat(cpu, buf, &path, true, 0);
                        0
                    } else {
                        self.fail(cpu, ENOENT)
                    }
                }
                H::Fstat => {
                    let (fd, buf) = (arg(cpu, 0), arg(cpu, 1));
                    let Some(info) = self.fds.get(&fd) else {
                        return Some(self.fail(cpu, EBADF));
                    };
                    let size = self.files.get(&info.path).map_or(0, Vec::len) as i64;
                    let path = info.path.clone();
                    self.fill_stat(cpu, buf, &path, false, size);
                    0
                }
                H::Statfs => {
                    let mut raw = vec![0u8; STATFS_SIZE];
                    raw[0..4].copy_from_slice(&0x100_0003u32.to_le_bytes());
                    let buf = arg(cpu, 1);
                    let _ = cpu.mem_write(buf, &raw);
                    0
                }
                H::Mkdir => {
                    let path_ptr = arg(cpu, 0);
                    let path = cstr(cpu, path_ptr);
                    if self.files.contains_key(&path) || self.dirs.contains(&path) {
                        return Some(self.fail(cpu, EEXIST));
                    }
                    self.dirs.insert(path);
                    0
                }
                H::Unlink => {
                    let path_ptr = arg(cpu, 0);
                    let path = cstr(cpu, path_ptr);
                    if self.files.remove(&path).is_some() {
                        0
                    } else {
                        self.fail(cpu, ENOENT)
                    }
                }
                H::Chmod => {
                    let path_ptr = arg(cpu, 0);
                    let path = cstr(cpu, path_ptr);
                    if self.files.contains_key(&path) || self.dirs.contains(&path) {
                        0
                    } else {
                        self.fail(cpu, ENOENT)
                    }
                }
                H::Ftruncate => {
                    let (fd, len) = (arg(cpu, 0), arg(cpu, 1) as usize);
                    let Some(info) = self.fds.get(&fd) else {
                        return Some(self.fail(cpu, EBADF));
                    };
                    self.files
                        .entry(info.path.clone())
                        .or_default()
                        .resize(len, 0);
                    0
                }
                H::Getenv => {
                    let name_ptr = arg(cpu, 0);
                    let name = cstr(cpu, name_ptr);
                    self.getenv_addr.get(name.as_str()).copied().unwrap_or(0)
                }
                H::CfurlCreate => {
                    let (buf, len) = (arg(cpu, 1), arg(cpu, 2) as usize);
                    let path = String::from_utf8_lossy(&cpu.mem_read(buf, len).unwrap_or_default())
                        .into_owned();
                    self.next_url += 0x10;
                    self.urls.insert(self.next_url, path);
                    self.next_url
                }
                H::CfurlCopyProp => {
                    let (url, key, out) = (arg(cpu, 0), arg(cpu, 1), arg(cpu, 2));
                    let path = self
                        .urls
                        .get(&url)
                        .cloned()
                        .unwrap_or_else(|| format!("<{url:#x}>"));
                    let name = self.key_by_object.get(&key).map(|s| norm(s).to_string());
                    let obj = |n: &str| self.object_of.get(n).copied().unwrap_or(0);
                    match name.as_deref() {
                        Some("kCFURLIsDirectoryKey") => {
                            let v = if self.dirs.contains(&path) {
                                obj("kCFBooleanTrue")
                            } else {
                                obj("kCFBooleanFalse")
                            };
                            let _ = cpu.mem_write(out, &v.to_le_bytes());
                            1
                        }
                        Some("kCFURLIsHiddenKey") => {
                            let _ = cpu.mem_write(out, &obj("kCFBooleanFalse").to_le_bytes());
                            1
                        }
                        Some("kCFURLFileSecurityKey") | Some("kCFURLTypeIdentifierKey") => {
                            let _ = cpu.mem_write(out, &OBJECT_ADDRESS.to_le_bytes());
                            1
                        }
                        _ => 0,
                    }
                }
            })
        }
    }

    struct Snapshot {
        segments: Vec<(u64, Vec<u8>)>,
        cells: Vec<u8>,
        heap_cur: u64,
        obj_cur: u64,
        next_url: u64,
        next_fd: u64,
    }

    pub struct Vm {
        cpu: Cpu,
        env: Env,
        snapshot: Snapshot,
        zeros: Vec<u8>,
    }

    impl Vm {
        pub fn new(image: &[u8], sleigh_root: &Path) -> Result<Self, String> {
            let macho = MachO::parse(image)?;
            let mut cpu = Cpu::new(sleigh_root)?;
            let mut env = Env::default();

            for (a, s) in [
                (RETURN_ADDRESS, PAGE),
                (HEAP_ADDRESS, HEAP_SIZE),
                (STACK_ADDRESS, STACK_SIZE),
                (STUB_ADDRESS, STUB_SIZE),
                (DATA_ADDRESS, DATA_SIZE),
                (SCRATCH_ADDRESS, SCRATCH_SIZE),
                (OBJECT_ADDRESS, OBJECT_SIZE),
            ] {
                cpu.mem_map(a, s)?;
            }
            for seg in &macho.segments {
                let size = seg.vmsize.next_multiple_of(PAGE);
                if size == 0 {
                    continue;
                }
                cpu.mem_map(seg.vmaddr, size)?;
                if seg.filesize != 0 {
                    let blob = image
                        .get(seg.fileoff as usize..(seg.fileoff + seg.filesize) as usize)
                        .ok_or_else(|| "segment outside file".to_string())?;
                    cpu.mem_write(seg.vmaddr, blob)?;
                }
            }
            cpu.mem_write(STUB_ADDRESS, &vec![0xC3u8; STUB_SIZE as usize])?;

            let mut stub_addr: HashMap<&str, u64> = HashMap::new();
            let mut data_cell: HashMap<&str, u64> = HashMap::new();
            let mut handlers = HashMap::new();
            let (mut object_of, mut key_by_object) = (HashMap::new(), HashMap::new());
            for (i, sym) in macho.bind_symbols().into_iter().enumerate() {
                let i = i as u64;
                if DATA_SYMBOLS.contains(&norm(sym)) {
                    let (cell, obj) = (DATA_ADDRESS + i * SLOT, OBJECT_ADDRESS + i * SLOT);
                    cpu.mem_write(cell, &obj.to_le_bytes())?;
                    data_cell.insert(sym, cell);
                    object_of.insert(norm(sym).to_string(), obj);
                    key_by_object.insert(obj, sym.to_string());
                } else {
                    let addr = STUB_ADDRESS + i * SLOT;
                    stub_addr.insert(sym, addr);
                    if let Some(h) = handler_for(norm(sym)) {
                        handlers.insert(addr, h);
                    }
                }
            }
            for b in macho.binds() {
                let target = data_cell
                    .get(b.symbol.as_str())
                    .or_else(|| stub_addr.get(b.symbol.as_str()))
                    .ok_or_else(|| format!("unbound symbol {}", b.symbol))?;
                cpu.mem_write(
                    b.address,
                    &target.wrapping_add(b.addend as u64).to_le_bytes(),
                )?;
            }

            for addr in handlers.keys() {
                cpu.vm.add_breakpoint(*addr);
            }
            cpu.vm.add_breakpoint(RETURN_ADDRESS);

            env.handlers = handlers;
            env.object_of = object_of;
            env.key_by_object = key_by_object;
            env.heap_cur = HEAP_ADDRESS;
            env.scratch_cur = SCRATCH_ADDRESS;
            env.obj_cur = OBJECT_ADDRESS;
            env.next_url = OBJECT_ADDRESS;
            env.next_fd = 3;
            env.dirs = ["/", "/Users", "/Users/Shared", STORE_DIR]
                .iter()
                .map(|s| s.to_string())
                .collect();

            env.errno_addr = env.bump_scratch(8);
            let mut cells = Vec::new();
            for (k, v) in [
                ("HOME", "/Users/aditest"),
                ("USER", "aditest"),
                ("TMPDIR", "/tmp/"),
            ] {
                let a = env.bump_scratch(v.len() as u64 + 1);
                env.getenv_addr.insert(k, a);
                cells.push((a, v));
            }
            env.scratch_base = env.scratch_cur;
            for (a, v) in cells {
                cpu.mem_write(a, format!("{v}\0").as_bytes())?;
            }

            let mut segments = Vec::new();
            for seg in macho
                .segments
                .iter()
                .filter(|s| s.writable && s.vmsize != 0)
            {
                segments.push((seg.vmaddr, cpu.mem_read(seg.vmaddr, seg.vmsize as usize)?));
            }
            let cells = cpu.mem_read(DATA_ADDRESS, PAGE as usize)?;
            let snapshot = Snapshot {
                segments,
                cells,
                heap_cur: env.heap_cur,
                obj_cur: env.obj_cur,
                next_url: env.next_url,
                next_fd: env.next_fd,
            };
            Ok(Self {
                cpu,
                env,
                snapshot,
                zeros: vec![0u8; STACK_SIZE as usize],
            })
        }

        pub fn invoke(&mut self, address: u64, args: &[u64]) -> Result<u64, String> {
            let regs = [Reg::RDI, Reg::RSI, Reg::RDX, Reg::RCX, Reg::R8, Reg::R9];
            for (i, v) in args.iter().enumerate().take(6) {
                self.cpu.reg_write(regs[i], *v);
            }
            let rsp = STACK_ADDRESS + STACK_SIZE - 0x1000;
            self.cpu.mem_write(rsp, &RETURN_ADDRESS.to_le_bytes())?;
            self.cpu.reg_write(Reg::RSP, rsp);
            self.cpu.reg_write(Reg::RBP, 0);
            self.cpu.reg_write(Reg::RIP, address);
            self.env.fault = None;

            loop {
                let exit = self.cpu.vm.run();
                if let Some(msg) = self.env.fault.take() {
                    return Err(msg);
                }
                let pc = self.cpu.reg_read(Reg::RIP);
                match exit {
                    VmExit::Breakpoint if pc == RETURN_ADDRESS => {
                        return Ok(self.cpu.reg_read(Reg::RAX));
                    }
                    VmExit::Breakpoint => {
                        let Some(h) = self.env.handlers.get(&pc).copied() else {
                            return Err(format!("breakpoint at {pc:#x} without handler"));
                        };
                        let r = self.env.call(&mut self.cpu, h);
                        if let Some(msg) = self.env.fault.take() {
                            return Err(msg);
                        }
                        if let Some(v) = r {
                            self.cpu.reg_write(Reg::RAX, v);
                        }
                        let sp = self.cpu.reg_read(Reg::RSP);
                        let ret = r64(&mut self.cpu, sp);
                        self.cpu.reg_write(Reg::RSP, sp + 8);
                        self.cpu.reg_write(Reg::RIP, ret);
                    }
                    other => return Err(format!("emulation failed at rip={pc:#x}: {other:?}")),
                }
            }
        }

        pub fn reset_session(&mut self) -> Result<(), String> {
            for (addr, bytes) in &self.snapshot.segments {
                self.cpu.mem_write(*addr, bytes)?;
            }
            self.cpu.mem_write(DATA_ADDRESS, &self.snapshot.cells)?;
            self.cpu.mem_unmap(HEAP_ADDRESS, HEAP_SIZE)?;
            self.cpu.mem_map(HEAP_ADDRESS, HEAP_SIZE)?;
            self.cpu.mem_write(STACK_ADDRESS, &self.zeros)?;
            let dirty = (self.env.scratch_cur - self.env.scratch_base) as usize;
            self.env.heap_cur = self.snapshot.heap_cur;
            self.env.obj_cur = self.snapshot.obj_cur;
            self.env.next_url = self.snapshot.next_url;
            self.env.next_fd = self.snapshot.next_fd;
            self.env.scratch_cur = self.env.scratch_base;
            self.env.fds.clear();
            self.env.urls.clear();
            self.env.fault = None;
            let errno = self.env.errno_addr;
            self.cpu.mem_write(errno, &[0u8; 8])?;
            self.cpu.mem_write(
                self.env.scratch_base,
                &self.zeros[..dirty.min(self.zeros.len())],
            )?;
            Ok(())
        }

        pub fn scratch(&mut self, size: usize) -> u64 {
            self.env.bump_scratch(size as u64)
        }

        pub fn scratch_reset(&mut self) {
            self.env.scratch_cur = self.env.scratch_base;
        }

        pub fn write(&mut self, addr: u64, data: &[u8]) -> Result<(), String> {
            self.cpu.mem_write(addr, data)
        }

        pub fn read(&mut self, addr: u64, len: usize) -> Result<Vec<u8>, String> {
            self.cpu.mem_read(addr, len)
        }

        pub fn read_u32(&mut self, addr: u64) -> Result<u32, String> {
            Ok(u32::from_le_bytes(self.read(addr, 4)?.try_into().unwrap()))
        }

        pub fn read_u64(&mut self, addr: u64) -> Result<u64, String> {
            Ok(r64(&mut self.cpu, addr))
        }

        pub fn write_u64(&mut self, addr: u64, v: u64) -> Result<(), String> {
            self.write(addr, &v.to_le_bytes())
        }

        pub fn write_u32(&mut self, addr: u64, v: u32) -> Result<(), String> {
            self.write(addr, &v.to_le_bytes())
        }

        pub fn files(&self) -> &BTreeMap<String, Vec<u8>> {
            &self.env.files
        }

        pub fn files_mut(&mut self) -> &mut BTreeMap<String, Vec<u8>> {
            &mut self.env.files
        }

        pub fn set_host_uuid(&mut self, uuid: [u8; 16]) {
            self.env.host_uuid = uuid;
        }
    }

    fn extra_x86_helpers() -> &'static [(&'static str, PcodeOpHelper)] {
        &[
            ("pshufb", h_pshufb),
            ("pmulld", h_pmulld),
            ("psadbw", h_psadbw),
            ("pmaddubsw", h_pmaddubsw),
            ("rdtscp", h_rdtscp),
            ("aesenc", h_aesenc),
            ("aesenclast", h_aesenclast),
            ("aesdec", h_aesdec),
            ("aesdeclast", h_aesdeclast),
            ("aesimc", h_aesimc),
            ("aeskeygenassist", h_aeskeygenassist),
        ]
    }

    fn h_rdtscp(cpu: &mut icicle_vm::cpu::Cpu, dst: VarNode, _: [Value; 2]) {
        cpu.write_var(dst, 0_u64);
    }

    fn h_pshufb(cpu: &mut icicle_vm::cpu::Cpu, dst: VarNode, args: [Value; 2]) {
        if dst.size == 8 {
            let a = cpu.read::<u64>(args[0]).to_le_bytes();
            let b = cpu.read::<u64>(args[1]).to_le_bytes();
            let mut out = [0u8; 8];
            for i in 0..8 {
                out[i] = if b[i] & 0x80 != 0 {
                    0
                } else {
                    a[(b[i] & 0x07) as usize]
                };
            }
            cpu.write_var(dst, u64::from_le_bytes(out));
        } else {
            let a = cpu.read::<u128>(args[0]).to_le_bytes();
            let b = cpu.read::<u128>(args[1]).to_le_bytes();
            let mut out = [0u8; 16];
            for i in 0..16 {
                out[i] = if b[i] & 0x80 != 0 {
                    0
                } else {
                    a[(b[i] & 0x0f) as usize]
                };
            }
            cpu.write_var(dst, u128::from_le_bytes(out));
        }
    }

    fn h_pmulld(cpu: &mut icicle_vm::cpu::Cpu, dst: VarNode, args: [Value; 2]) {
        let a = cpu.read::<u128>(args[0]).to_le_bytes();
        let b = cpu.read::<u128>(args[1]).to_le_bytes();
        let mut out = [0u8; 16];
        for i in (0..16).step_by(4) {
            let x = i32::from_le_bytes(a[i..i + 4].try_into().unwrap());
            let y = i32::from_le_bytes(b[i..i + 4].try_into().unwrap());
            out[i..i + 4].copy_from_slice(&x.wrapping_mul(y).to_le_bytes());
        }
        cpu.write_var(dst, u128::from_le_bytes(out));
    }

    fn h_psadbw(cpu: &mut icicle_vm::cpu::Cpu, dst: VarNode, args: [Value; 2]) {
        let size = dst.size as usize;
        let a = if size == 8 {
            cpu.read::<u64>(args[0]) as u128
        } else {
            cpu.read::<u128>(args[0])
        }
        .to_le_bytes();
        let b = if size == 8 {
            cpu.read::<u64>(args[1]) as u128
        } else {
            cpu.read::<u128>(args[1])
        }
        .to_le_bytes();
        let mut out = [0u8; 16];
        for lane in 0..(size / 8) {
            let base = lane * 8;
            let sum: u16 = (0..8)
                .map(|i| a[base + i].abs_diff(b[base + i]) as u16)
                .sum();
            out[base..base + 2].copy_from_slice(&sum.to_le_bytes());
        }
        if size == 8 {
            cpu.write_var(dst, u64::from_le_bytes(out[..8].try_into().unwrap()));
        } else {
            cpu.write_var(dst, u128::from_le_bytes(out));
        }
    }

    fn h_pmaddubsw(cpu: &mut icicle_vm::cpu::Cpu, dst: VarNode, args: [Value; 2]) {
        let size = dst.size as usize;
        let a = if size == 8 {
            cpu.read::<u64>(args[0]) as u128
        } else {
            cpu.read::<u128>(args[0])
        }
        .to_le_bytes();
        let b = if size == 8 {
            cpu.read::<u64>(args[1]) as u128
        } else {
            cpu.read::<u128>(args[1])
        }
        .to_le_bytes();
        let mut out = [0u8; 16];
        for i in (0..size).step_by(2) {
            let sum =
                (a[i] as i32) * (b[i] as i8 as i32) + (a[i + 1] as i32) * (b[i + 1] as i8 as i32);
            let sat = sum.clamp(i16::MIN as i32, i16::MAX as i32) as i16;
            out[i..i + 2].copy_from_slice(&sat.to_le_bytes());
        }
        if size == 8 {
            cpu.write_var(dst, u64::from_le_bytes(out[..8].try_into().unwrap()));
        } else {
            cpu.write_var(dst, u128::from_le_bytes(out));
        }
    }

    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "aes")]
    unsafe fn aes_enc_hw(s: u128, k: u128, last: bool) -> u128 {
        use std::arch::x86_64::*;
        unsafe {
            let vs = _mm_loadu_si128(s.to_le_bytes().as_ptr().cast());
            let vk = _mm_loadu_si128(k.to_le_bytes().as_ptr().cast());
            let r = if last {
                _mm_aesenclast_si128(vs, vk)
            } else {
                _mm_aesenc_si128(vs, vk)
            };
            let mut out = [0u8; 16];
            _mm_storeu_si128(out.as_mut_ptr().cast(), r);
            u128::from_le_bytes(out)
        }
    }

    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "aes")]
    unsafe fn aes_dec_hw(s: u128, k: u128, last: bool) -> u128 {
        use std::arch::x86_64::*;
        unsafe {
            let vs = _mm_loadu_si128(s.to_le_bytes().as_ptr().cast());
            let vk = _mm_loadu_si128(k.to_le_bytes().as_ptr().cast());
            let r = if last {
                _mm_aesdeclast_si128(vs, vk)
            } else {
                _mm_aesdec_si128(vs, vk)
            };
            let mut out = [0u8; 16];
            _mm_storeu_si128(out.as_mut_ptr().cast(), r);
            u128::from_le_bytes(out)
        }
    }

    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "aes")]
    unsafe fn aes_imc_hw(s: u128) -> u128 {
        use std::arch::x86_64::*;
        unsafe {
            let vs = _mm_loadu_si128(s.to_le_bytes().as_ptr().cast());
            let r = _mm_aesimc_si128(vs);
            let mut out = [0u8; 16];
            _mm_storeu_si128(out.as_mut_ptr().cast(), r);
            u128::from_le_bytes(out)
        }
    }

    fn h_aesenc(cpu: &mut icicle_vm::cpu::Cpu, dst: VarNode, args: [Value; 2]) {
        #[cfg(target_arch = "x86_64")]
        if std::arch::is_x86_feature_detected!("aes") {
            let out =
                unsafe { aes_enc_hw(cpu.read::<u128>(args[0]), cpu.read::<u128>(args[1]), false) };
            cpu.write_var(dst, out);
            return;
        }
        cpu.exception.code = icicle_vm::cpu::ExceptionCode::UnimplementedOp as u32;
    }

    fn h_aesenclast(cpu: &mut icicle_vm::cpu::Cpu, dst: VarNode, args: [Value; 2]) {
        #[cfg(target_arch = "x86_64")]
        if std::arch::is_x86_feature_detected!("aes") {
            let out =
                unsafe { aes_enc_hw(cpu.read::<u128>(args[0]), cpu.read::<u128>(args[1]), true) };
            cpu.write_var(dst, out);
            return;
        }
        cpu.exception.code = icicle_vm::cpu::ExceptionCode::UnimplementedOp as u32;
    }

    fn h_aesdec(cpu: &mut icicle_vm::cpu::Cpu, dst: VarNode, args: [Value; 2]) {
        #[cfg(target_arch = "x86_64")]
        if std::arch::is_x86_feature_detected!("aes") {
            let out =
                unsafe { aes_dec_hw(cpu.read::<u128>(args[0]), cpu.read::<u128>(args[1]), false) };
            cpu.write_var(dst, out);
            return;
        }
        cpu.exception.code = icicle_vm::cpu::ExceptionCode::UnimplementedOp as u32;
    }

    fn h_aesdeclast(cpu: &mut icicle_vm::cpu::Cpu, dst: VarNode, args: [Value; 2]) {
        #[cfg(target_arch = "x86_64")]
        if std::arch::is_x86_feature_detected!("aes") {
            let out =
                unsafe { aes_dec_hw(cpu.read::<u128>(args[0]), cpu.read::<u128>(args[1]), true) };
            cpu.write_var(dst, out);
            return;
        }
        cpu.exception.code = icicle_vm::cpu::ExceptionCode::UnimplementedOp as u32;
    }

    fn h_aesimc(cpu: &mut icicle_vm::cpu::Cpu, dst: VarNode, args: [Value; 2]) {
        #[cfg(target_arch = "x86_64")]
        if std::arch::is_x86_feature_detected!("aes") {
            let out = unsafe { aes_imc_hw(cpu.read::<u128>(args[0])) };
            cpu.write_var(dst, out);
            return;
        }
        cpu.exception.code = icicle_vm::cpu::ExceptionCode::UnimplementedOp as u32;
    }

    fn h_aeskeygenassist(cpu: &mut icicle_vm::cpu::Cpu, dst: VarNode, args: [Value; 2]) {
        const SBOX: [u8; 256] = [
            0x63, 0x7c, 0x77, 0x7b, 0xf2, 0x6b, 0x6f, 0xc5, 0x30, 0x01, 0x67, 0x2b, 0xfe, 0xd7,
            0xab, 0x76, 0xca, 0x82, 0xc9, 0x7d, 0xfa, 0x59, 0x47, 0xf0, 0xad, 0xd4, 0xa2, 0xaf,
            0x9c, 0xa4, 0x72, 0xc0, 0xb7, 0xfd, 0x93, 0x26, 0x36, 0x3f, 0xf7, 0xcc, 0x34, 0xa5,
            0xe5, 0xf1, 0x71, 0xd8, 0x31, 0x15, 0x04, 0xc7, 0x23, 0xc3, 0x18, 0x96, 0x05, 0x9a,
            0x07, 0x12, 0x80, 0xe2, 0xeb, 0x27, 0xb2, 0x75, 0x09, 0x83, 0x2c, 0x1a, 0x1b, 0x6e,
            0x5a, 0xa0, 0x52, 0x3b, 0xd6, 0xb3, 0x29, 0xe3, 0x2f, 0x84, 0x53, 0xd1, 0x00, 0xed,
            0x20, 0xfc, 0xb1, 0x5b, 0x6a, 0xcb, 0xbe, 0x39, 0x4a, 0x4c, 0x58, 0xcf, 0xd0, 0xef,
            0xaa, 0xfb, 0x43, 0x4d, 0x33, 0x85, 0x45, 0xf9, 0x02, 0x7f, 0x50, 0x3c, 0x9f, 0xa8,
            0x51, 0xa3, 0x40, 0x8f, 0x92, 0x9d, 0x38, 0xf5, 0xbc, 0xb6, 0xda, 0x21, 0x10, 0xff,
            0xf3, 0xd2, 0xcd, 0x0c, 0x13, 0xec, 0x5f, 0x97, 0x44, 0x17, 0xc4, 0xa7, 0x7e, 0x3d,
            0x64, 0x5d, 0x19, 0x73, 0x60, 0x81, 0x4f, 0xdc, 0x22, 0x2a, 0x90, 0x88, 0x46, 0xee,
            0xb8, 0x14, 0xde, 0x5e, 0x0b, 0xdb, 0xe0, 0x32, 0x3a, 0x0a, 0x49, 0x06, 0x24, 0x5c,
            0xc2, 0xd3, 0xac, 0x62, 0x91, 0x95, 0xe4, 0x79, 0xe7, 0xc8, 0x37, 0x6d, 0x8d, 0xd5,
            0x4e, 0xa9, 0x6c, 0x56, 0xf4, 0xea, 0x65, 0x7a, 0xae, 0x08, 0xba, 0x78, 0x25, 0x2e,
            0x1c, 0xa6, 0xb4, 0xc6, 0xe8, 0xdd, 0x74, 0x1f, 0x4b, 0xbd, 0x8b, 0x8a, 0x70, 0x3e,
            0xb5, 0x66, 0x48, 0x03, 0xf6, 0x0e, 0x61, 0x35, 0x57, 0xb9, 0x86, 0xc1, 0x1d, 0x9e,
            0xe1, 0xf8, 0x98, 0x11, 0x69, 0xd9, 0x8e, 0x94, 0x9b, 0x1e, 0x87, 0xe9, 0xce, 0x55,
            0x28, 0xdf, 0x8c, 0xa1, 0x89, 0x0d, 0xbf, 0xe6, 0x42, 0x68, 0x41, 0x99, 0x2d, 0x0f,
            0xb0, 0x54, 0xbb, 0x16,
        ];
        let src = cpu.read::<u128>(args[0]).to_le_bytes();
        let imm = cpu.read::<u8>(args[1]);
        let sub = |w: [u8; 4]| -> u32 {
            u32::from_le_bytes([
                SBOX[w[0] as usize],
                SBOX[w[1] as usize],
                SBOX[w[2] as usize],
                SBOX[w[3] as usize],
            ])
        };
        let x1 = sub(src[4..8].try_into().unwrap());
        let x3 = sub(src[12..16].try_into().unwrap());
        let mut out = [0u8; 16];
        out[0..4].copy_from_slice(&x1.to_le_bytes());
        out[4..8].copy_from_slice(&(x1.rotate_right(8) ^ u32::from(imm)).to_le_bytes());
        out[8..12].copy_from_slice(&x3.to_le_bytes());
        out[12..16].copy_from_slice(&(x3.rotate_right(8) ^ u32::from(imm)).to_le_bytes());
        cpu.write_var(dst, u128::from_le_bytes(out));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::{Compression, write::GzEncoder};

    fn cpio_entry(name: &str, data: &[u8]) -> Vec<u8> {
        let n = name.as_bytes();
        let header = format!(
            "07070700000000000110064400000000000000000100000000000000000{:06o}{:011o}",
            n.len() + 1,
            data.len()
        );
        assert_eq!(header.len(), 76);
        let mut out = header.into_bytes();
        out.extend_from_slice(n);
        out.push(0);
        out.extend_from_slice(data);
        out
    }

    #[test]
    fn extractor_unwraps_cpio_and_fat_x86_64_and_checks_sha256() {
        let thin_x86 = b"fake-x86_64-macho-slice";
        let mut fat = Vec::new();
        fat.extend_from_slice(&0xCAFE_BABEu32.to_be_bytes());
        fat.extend_from_slice(&2u32.to_be_bytes());
        // Entry 0: i386
        fat.extend_from_slice(&7u32.to_be_bytes());
        fat.extend_from_slice(&0u32.to_be_bytes());
        fat.extend_from_slice(&48u32.to_be_bytes());
        fat.extend_from_slice(&4u32.to_be_bytes());
        fat.extend_from_slice(&0u32.to_be_bytes());
        // Entry 1: x86_64
        fat.extend_from_slice(&CPU_TYPE_X86_64.to_be_bytes());
        fat.extend_from_slice(&0u32.to_be_bytes());
        fat.extend_from_slice(&52u32.to_be_bytes());
        fat.extend_from_slice(&(thin_x86.len() as u32).to_be_bytes());
        fat.extend_from_slice(&0u32.to_be_bytes());
        fat.extend_from_slice(b"i386");
        fat.extend_from_slice(thin_x86);

        let mut cpio = Vec::new();
        cpio.extend(cpio_entry(&format!("./{FRAMEWORK_PATH}"), &fat));
        cpio.extend(cpio_entry("TRAILER!!!", &[]));

        let mut gz = GzEncoder::new(Vec::new(), Compression::default());
        gz.write_all(&cpio).unwrap();
        let payload = gz.finish().unwrap();

        let extracted =
            extract_x86_64_coreadi(&payload, &sha256_hex(&payload), &sha256_hex(thin_x86)).unwrap();
        assert_eq!(extracted, thin_x86);

        assert!(extract_x86_64_coreadi(&payload, "deadbeef", &sha256_hex(thin_x86)).is_err());
        assert!(extract_x86_64_coreadi(&payload, &sha256_hex(&payload), "deadbeef").is_err());
    }

    #[test]
    fn embedded_sleigh_unpacks_and_verifies_stamp() {
        let dir = std::env::temp_dir().join(format!("iresign-sleigh-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let root = ensure_sleigh(&dir).unwrap();
        assert!(root.join("x86/data/languages/x86-64.slaspec").is_file());
        assert_eq!(
            std::fs::read_to_string(root.join(".stamp")).unwrap().trim(),
            SLEIGH_ZIP_SHA256
        );
        // Second call hits verified cache cleanly.
        let root2 = ensure_sleigh(&dir).unwrap();
        assert_eq!(root2, root);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn store_codec_roundtrips_and_skips_legacy_adi_pb() {
        let uuid = [7u8; 16];
        let mut files = BTreeMap::new();
        files.insert(format!("{STORE_DIR}/adi-000001F5.pb"), vec![1, 2, 3, 4]);
        files.insert(format!("{STORE_DIR}/adi.pb"), vec![9, 9]);
        files.insert(format!("{STORE_DIR}/adi.pb.lck"), vec![8]);
        files.insert("/tmp/unrelated".into(), vec![5]);

        let encoded = encode_store(uuid, &files).unwrap();
        let decoded = decode_store(&encoded).unwrap();
        assert_eq!(decoded.host_uuid, uuid);
        assert_eq!(decoded.files.len(), 1);
        assert_eq!(
            decoded.files.get("adi-000001F5.pb").map(Vec::as_slice),
            Some([1u8, 2, 3, 4].as_slice())
        );
        assert!(decode_store(b"bad").is_none());
    }

    #[test]
    fn macho_decode_binds_handles_standard_and_scaled_opcodes() {
        let segments = vec![
            macho::Segment {
                vmaddr: 0x0,
                vmsize: 0x1000,
                fileoff: 0,
                filesize: 0x1000,
                writable: false,
            },
            macho::Segment {
                vmaddr: 0x2000,
                vmsize: 0x1000,
                fileoff: 0x1000,
                filesize: 0x1000,
                writable: true,
            },
        ];
        // SET_DYLIB_ORDINAL_IMM(1), SET_DYLIB_ORDINAL_ULEB(2), SET_SYMBOL("_malloc\0"),
        // SET_TYPE_IMM(1), SET_SEGMENT_AND_OFFSET_ULEB(seg=1, off=0x10),
        // DO_BIND_ADD_ADDR_IMM_SCALED(imm=2 -> advance 8 + 16 = 24), DO_BIND, DONE
        let ops: &[u8] = &[
            0x11, 0x20, 0x02, 0x40, b'_', b'm', b'a', b'l', b'l', b'o', b'c', 0, 0x51, 0x71, 0x10,
            0xB2, 0x90, 0x00,
        ];
        let mut out = Vec::new();
        macho::decode_binds(ops, &segments, &mut out).unwrap();
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].address, 0x2010);
        assert_eq!(out[0].symbol, "_malloc");
        assert_eq!(out[1].address, 0x2010 + 8 + 16);
    }

    #[test]
    fn vm_loads_minimal_macho_dispatches_bound_stubs_and_resets_session() {
        let dir = std::env::temp_dir().join(format!("iresign-vm-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let sleigh_root = ensure_sleigh(&dir).unwrap();

        // Build a minimal thin x86_64 Mach-O with:
        // - __TEXT (vmaddr 0x1000, vmsize 0x1000, fileoff 0, filesize 0x1000)
        // - __DATA (vmaddr 0x2000, vmsize 0x1000, fileoff 0x1000, filesize 0x1000, writable)
        // - LC_DYLD_INFO_ONLY binding _getuid at GOT slot 0x2000
        // Entry at 0x1200 calls GOT[0x2000] (_getuid -> 501) and adds 7 -> returns 508:
        //   ff 15 f9 0d 00 00  (call qword ptr [rip + 0xdf9] -> 0x1206 + 0xdf9 = 0x1fff? wait: 0x2000 - 0x1206 = 0xdfa)
        //   83 c0 07           (add eax, 7)
        //   c3                 (ret)
        let mut image = vec![0u8; 0x2000];
        // Mach-O 64 header: magic, cputype, cpusubtype, filetype, ncmds=3, sizeofcmds, flags
        image[0..4].copy_from_slice(&0xFEED_FACFu32.to_le_bytes());
        image[4..8].copy_from_slice(&0x0100_0007u32.to_le_bytes());
        image[12..16].copy_from_slice(&6u32.to_le_bytes()); // MH_DYLIB
        image[16..20].copy_from_slice(&3u32.to_le_bytes()); // ncmds = 3
        let mut off = 32usize;
        // Command 0: LC_SEGMENT_64 __TEXT (cmdsize 72)
        image[off..off + 4].copy_from_slice(&0x19u32.to_le_bytes());
        image[off + 4..off + 8].copy_from_slice(&72u32.to_le_bytes());
        image[off + 24..off + 32].copy_from_slice(&0x1000u64.to_le_bytes()); // vmaddr
        image[off + 32..off + 40].copy_from_slice(&0x1000u64.to_le_bytes()); // vmsize
        image[off + 40..off + 48].copy_from_slice(&0u64.to_le_bytes()); // fileoff
        image[off + 48..off + 56].copy_from_slice(&0x1000u64.to_le_bytes()); // filesize
        image[off + 60..off + 64].copy_from_slice(&5u32.to_le_bytes()); // r-x
        off += 72;
        // Command 1: LC_SEGMENT_64 __DATA (cmdsize 72)
        image[off..off + 4].copy_from_slice(&0x19u32.to_le_bytes());
        image[off + 4..off + 8].copy_from_slice(&72u32.to_le_bytes());
        image[off + 24..off + 32].copy_from_slice(&0x2000u64.to_le_bytes()); // vmaddr
        image[off + 32..off + 40].copy_from_slice(&0x1000u64.to_le_bytes()); // vmsize
        image[off + 40..off + 48].copy_from_slice(&0x1000u64.to_le_bytes()); // fileoff
        image[off + 48..off + 56].copy_from_slice(&0x1000u64.to_le_bytes()); // filesize
        image[off + 60..off + 64].copy_from_slice(&3u32.to_le_bytes()); // rw-
        off += 72;
        // Bind opcodes at fileoff 0x300
        let bind_off = 0x300usize;
        let bind_ops: &[u8] = &[
            0x40, b'_', b'g', b'e', b't', b'u', b'i', b'd', 0, // SET_SYMBOL("_getuid")
            0x71, 0x00, // SET_SEGMENT_AND_OFFSET(seg=1, off=0)
            0x90, // DO_BIND
            0x00, // DONE
        ];
        image[bind_off..bind_off + bind_ops.len()].copy_from_slice(bind_ops);
        // Command 2: LC_DYLD_INFO_ONLY (cmdsize 48)
        image[off..off + 4].copy_from_slice(&0x8000_0022u32.to_le_bytes());
        image[off + 4..off + 8].copy_from_slice(&48u32.to_le_bytes());
        image[off + 16..off + 20].copy_from_slice(&(bind_off as u32).to_le_bytes());
        image[off + 20..off + 24].copy_from_slice(&(bind_ops.len() as u32).to_le_bytes());

        // Code at fileoff 0x200 (vmaddr 0x1200):
        // call [rip + 0xdfa] -> target 0x1206 + 0xdfa = 0x2000 (_getuid GOT slot)
        // add eax, 7
        // ret
        let code: &[u8] = &[0xFF, 0x15, 0xFA, 0x0D, 0x00, 0x00, 0x83, 0xC0, 0x07, 0xC3];
        image[0x200..0x200 + code.len()].copy_from_slice(code);
        // Sentinel writable byte in __DATA at vmaddr 0x2100 (fileoff 0x1100)
        image[0x1100] = 0xAA;

        let mut vm = vm::Vm::new(&image, &sleigh_root).unwrap();
        let res = vm.invoke(0x1200, &[]).unwrap();
        assert_eq!(res, 508);

        // Mutate writable segment + scratch, then verify reset_session restores both.
        vm.write(0x2100, &[0x55]).unwrap();
        let scratch_addr = vm.scratch(16);
        assert!(scratch_addr != 0);
        vm.reset_session().unwrap();
        assert_eq!(vm.read(0x2100, 1).unwrap(), vec![0xAA]);
        assert_eq!(vm.invoke(0x1200, &[]).unwrap(), 508);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
