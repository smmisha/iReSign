import React, { useEffect, useRef, useState } from "react";
import { createRoot } from "react-dom/client";
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import {
  DATE_LOCALES,
  detectBrowserLang,
  isSupportedLang,
  LANG_OPTIONS,
  type Lang,
  type Messages,
  type StatusKey,
  TRANSLATIONS,
} from "./i18n";
import "./style.css";

type Device = { name: string; udid: string; version: string; connectionType: string };
type Ipa = { name: string; bundleId: string; version: string; sha256: string };
type Failure = { code: string; message: string };
type PendingInstall = { effectId: string; artifactSha256: string; targetDevice: string; bundleId: string; phase: string };
type SessionState = { status: "absent" | "restoring" | "active" | "failed"; email: string | null; stored: boolean };
type TwoFactorPhone = { id: number; label: string };
type TwoFactorPrompt = {
  mode: "device" | "sms" | "choose";
  numbers: TwoFactorPhone[];
  selectedNumberId: number | null;
  retry: boolean;
};
type AnisetteSettings = {
  clientInfo: string;
  userAgent: string;
  forceCustomHeaders: boolean;
  defaultClientInfo: string;
  defaultUserAgent: string;
  isCustom: boolean;
};
type TrackedApp = {
  id: string;
  bundleId: string;
  name: string;
  version: string;
  deviceUdid: string;
  profileExpiresAt: number | null;
  lastRenewedAt: number | null;
  lastCheckedAt: number | null;
  lastOutcome: "succeeded" | "failed" | "blocked" | null;
  lastErrorCode: string | null;
  enabled: boolean;
};
type RenewalStatus = {
  enabled: boolean;
  renewBeforeHours: number;
  checkIntervalMinutes: number;
  scheduler: "inactive" | "waiting" | "checking" | "renewing" | "session_required" | "device_unavailable" | "blocked" | "error";
  schedulerMessage: string;
  currentApp: string | null;
  lastCheckAt: number | null;
  nextCheckAt: number | null;
  autostart: boolean;
  apps: TrackedApp[];
};
type StatusBanner =
  | { kind: "key"; key: StatusKey; name?: string }
  | { kind: "raw"; text: string };
type InstalledReceipt = {
  appName: string;
  bundleId: string;
  deviceName: string;
  deviceUdid: string;
};

const native = "__TAURI_INTERNALS__" in window;
const EMPTY_SESSION: SessionState = { status: "absent", email: null, stored: false };
const RESTORING_SESSION: SessionState = { status: "restoring", email: null, stored: false };
const EMPTY_RENEWAL: RenewalStatus = {
  enabled: false,
  renewBeforeHours: 48,
  checkIntervalMinutes: 15,
  scheduler: "inactive",
  schedulerMessage: "",
  currentApp: null,
  lastCheckAt: null,
  nextCheckAt: null,
  autostart: false,
  apps: [],
};

function CheckIcon() {
  return (
    <svg width="13" height="13" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="2.1" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <path d="M3.5 8.5 6.5 11.5 12.5 4.5" />
    </svg>
  );
}

function ShieldIcon() {
  return (
    <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <path d="M12 3 5 6v6c0 4.6 3 8.4 7 9.6 4-1.2 7-5 7-9.6V6l-7-3Z" />
      <path d="m9.5 12.2 1.8 1.8 3.4-3.6" />
    </svg>
  );
}

function EyeIcon({ open }: { open: boolean }) {
  return open ? (
    <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <path d="M17.9 17.9A10.9 10.9 0 0 1 12 19.5c-5.5 0-9.6-4.5-10.5-7.5a12 12 0 0 1 4.2-5.4" />
      <path d="M9.9 4.3A10.6 10.6 0 0 1 12 4.5c5.5 0 9.6 4.5 10.5 7.5a11.7 11.7 0 0 1-2.2 3.8" />
      <path d="M14.1 14.1a3 3 0 0 1-4.2-4.2" />
      <path d="m3 3 18 18" />
    </svg>
  ) : (
    <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <path d="M1.5 12S5.5 4.5 12 4.5 22.5 12 22.5 12 18.5 19.5 12 19.5 1.5 12 1.5 12Z" />
      <circle cx="12" cy="12" r="3" />
    </svg>
  );
}

function InfoIcon() {
  return (
    <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <circle cx="12" cy="12" r="9.5" />
      <path d="M12 16v-4" />
      <path d="M12 8h.01" />
    </svg>
  );
}

function ChevronIcon({ className }: { className?: string }) {
  return (
    <svg className={className} width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <path d="M4 6l4 4 4-4" />
    </svg>
  );
}

function failureStatus(value: unknown): StatusBanner {
  if (value && typeof value === "object" && "code" in value && "message" in value) {
    return { kind: "raw", text: String((value as Failure).message) };
  }
  return { kind: "key", key: "genericFailure" };
}

function failureMessage(value: unknown, messages: Messages): string {
  if (value && typeof value === "object" && "code" in value && "message" in value) {
    return String((value as Failure).message);
  }
  return messages.status.genericFailure;
}

function resolveStatus(banner: StatusBanner, messages: Messages): string {
  if (banner.kind === "raw") return banner.text;
  if (banner.key === "deviceAutoSelected") return messages.status.deviceAutoSelected(banner.name ?? "");
  return messages.status[banner.key];
}

function formatTimestamp(value: number | null, lang: Lang): string | null {
  if (value === null) return null;
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) return null;
  return new Intl.DateTimeFormat(DATE_LOCALES[lang], { dateStyle: "short", timeStyle: "short" }).format(date);
}

function expiryBadgeInfo(
  expiresAt: number | null,
  renewBeforeHours: number,
  messages: Messages,
): { label: string; tone: "ok" | "warn" | "bad" } | null {
  if (expiresAt === null) return null;
  const diffMs = expiresAt - Date.now();
  if (diffMs <= 0) {
    return { label: messages.renewalSection.expiryExpired, tone: "bad" };
  }
  const diffHours = Math.ceil(diffMs / 3_600_000);
  const tone = diffHours <= renewBeforeHours ? "warn" : "ok";
  if (diffMs < 3_600_000) {
    return { label: messages.renewalSection.expiryLessThanHour, tone };
  }
  if (diffHours < 48) {
    return { label: messages.renewalSection.expiryInHours(diffHours), tone };
  }
  const days = Math.floor(diffMs / 86_400_000);
  return { label: messages.renewalSection.expiryInDays(days), tone };
}

function renewalErrorText(code: string | null, messages: Messages): string {
  const text = code !== null && Object.hasOwn(messages.renewalErrors, code) ? messages.renewalErrors[code] : "";
  return text || messages.renewalSection.outcomeFailedFallback;
}

function Outcome({ app, messages }: { app: TrackedApp; messages: Messages }) {
  if (app.lastOutcome === "succeeded") return <p className="outcome ok">{messages.renewalSection.outcomeSucceeded}</p>;
  if (app.lastOutcome === "failed") return <p className="outcome bad">{renewalErrorText(app.lastErrorCode, messages)}</p>;
  if (app.lastOutcome === "blocked") return <p className="outcome warn">{messages.renewalSection.outcomeBlocked}</p>;
  return <p className="outcome">{messages.renewalSection.outcomePending}</p>;
}

function StepNumber({ index, done, doneAria }: { index: number; done: boolean; doneAria: string }) {
  return (
    <span className={done ? "number done" : "number"} aria-label={done ? doneAria : undefined}>
      {done ? <CheckIcon /> : index}
    </span>
  );
}

function App() {
  const [lang, setLang] = useState<Lang>(() => detectBrowserLang());
  const [devices, setDevices] = useState<Device[]>([]);
  const [selected, setSelected] = useState("");
  const [ipa, setIpa] = useState<Ipa | null>(null);
  const [protectedStorage, setProtectedStorage] = useState<boolean | null>(null);
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const [showPassword, setShowPassword] = useState(false);
  const [anisette, setAnisette] = useState("");
  const [builtinAnisette, setBuiltinAnisette] = useState<boolean | null>(native ? null : true);
  const [anisetteMode, setAnisetteMode] = useState<"builtin" | "custom">("builtin");
  const [anisetteSettings, setAnisetteSettings] = useState<AnisetteSettings | null>(null);
  const [clientInfoInput, setClientInfoInput] = useState("");
  const [userAgentInput, setUserAgentInput] = useState("");
  const [forceCustomHeaders, setForceCustomHeaders] = useState(false);
  const [confirmResetAnisette, setConfirmResetAnisette] = useState(false);
  const [confirmResetRenewal, setConfirmResetRenewal] = useState(false);
  const [loginCooldown, setLoginCooldown] = useState(0);
  const [persistSession, setPersistSession] = useState(false);
  const [busy, setBusy] = useState(false);
  const [challenge, setChallenge] = useState<TwoFactorPrompt | null>(null);
  const [code, setCode] = useState("");
  const [smsNumberId, setSmsNumberId] = useState<number | null>(null);
  const [tfaBusy, setTfaBusy] = useState(false);
  const [tfaError, setTfaError] = useState("");
  const [status, setStatus] = useState<StatusBanner>({ kind: "key", key: "initial" });
  const [error, setError] = useState(false);
  const [eventsReady, setEventsReady] = useState(false);
  const [pendingInstalls, setPendingInstalls] = useState<PendingInstall[]>([]);
  const [session, setSession] = useState<SessionState>(() => (native ? RESTORING_SESSION : EMPTY_SESSION));
  const [renewal, setRenewal] = useState<RenewalStatus>(() => ({ ...EMPTY_RENEWAL }));
  const [justInstalled, setJustInstalled] = useState<InstalledReceipt | null>(null);
  const running = useRef(false);
  const langRef = useRef(lang);
  langRef.current = lang;
  const t = TRANSLATIONS[lang];

  useEffect(() => {
    document.documentElement.lang = lang;
  }, [lang]);

  function applySession(state: SessionState) {
    setSession(state);
  }

  async function refreshPending() {
    try {
      setPendingInstalls(await invoke<PendingInstall[]>("pending_installs"));
    } catch {
      /* Preserve existing pending items if the journal query temporarily fails. */
    }
  }

  useEffect(() => {
    if (!native) return;
    let disposed = false;
    const unlisteners: UnlistenFn[] = [];
    const keep = (unlisten: UnlistenFn) => { if (disposed) unlisten(); else unlisteners.push(unlisten); };
    void (async () => {
      try {
        keep(await listen<TwoFactorPrompt>("two-factor-required", event => {
          if (disposed) return;
          const payload = event.payload;
          setChallenge(payload);
          setCode("");
          setTfaError("");
          setTfaBusy(false);
          setSmsNumberId(payload.selectedNumberId ?? payload.numbers[0]?.id ?? null);
        }));
        keep(await listen("two-factor-closed", () => {
          if (disposed) return;
          setChallenge(null);
          setCode("");
          setTfaError("");
          setTfaBusy(false);
        }));
        keep(await listen<SessionState>("session-state", event => { if (!disposed) applySession(event.payload); }));
        keep(await listen<RenewalStatus>("renewal-status", event => { if (!disposed) setRenewal(event.payload); }));
        keep(await listen<number>("login-cooldown", event => { if (!disposed) setLoginCooldown(Math.max(0, Number(event.payload) || 0)); }));
        keep(await listen<string>("language-changed", event => {
          if (!disposed && isSupportedLang(event.payload)) setLang(event.payload);
        }));
        if (disposed) return;
        setEventsReady(true);
        const [storage, builtinResult, deviceResult, sessionResult, renewalResult, pendingResult, settingsResult, cooldownResult, langResult] = await Promise.allSettled([
          invoke<boolean>("protected_storage_available"),
          invoke<boolean>("builtin_anisette_available"),
          invoke<Device[]>("list_devices"),
          invoke<SessionState>("session_state"),
          invoke<RenewalStatus>("renewal_status"),
          invoke<PendingInstall[]>("pending_installs"),
          invoke<AnisetteSettings>("anisette_settings"),
          invoke<number>("login_cooldown_remaining"),
          invoke<string>("get_language"),
        ]);
        if (disposed) return;
        if (langResult.status === "fulfilled" && isSupportedLang(langResult.value)) {
          setLang(langResult.value);
        }
        setProtectedStorage(storage.status === "fulfilled" ? storage.value : false);
        if (builtinResult.status === "fulfilled" && builtinResult.value) {
          setBuiltinAnisette(true);
          setAnisetteMode("builtin");
        } else {
          setBuiltinAnisette(false);
          setAnisetteMode("custom");
        }
        if (sessionResult.status === "fulfilled") applySession(sessionResult.value);
        else setSession(EMPTY_SESSION);
        if (renewalResult.status === "fulfilled") setRenewal(renewalResult.value);
        if (pendingResult.status === "fulfilled") setPendingInstalls(pendingResult.value);
        if (settingsResult.status === "fulfilled") {
          const settings = settingsResult.value;
          setAnisetteSettings(settings);
          setClientInfoInput(settings.clientInfo);
          setUserAgentInput(settings.userAgent);
          setForceCustomHeaders(settings.forceCustomHeaders);
        }
        if (cooldownResult.status === "fulfilled") {
          setLoginCooldown(Math.max(0, Number(cooldownResult.value) || 0));
        }
        if (deviceResult.status === "fulfilled") {
          const found = deviceResult.value;
          setDevices(found);
          if (found.length === 1) {
            try {
              await invoke("select_device", { udid: found[0].udid });
              if (!disposed) {
                setSelected(found[0].udid);
                setStatus({ kind: "key", key: "deviceAutoSelected", name: found[0].name });
              }
            } catch {
              if (!disposed) setStatus({ kind: "key", key: "deviceDetectedSelect" });
            }
          } else {
            setStatus({ kind: "key", key: found.length ? "deviceDetectedSelect" : "deviceConnectPrompt" });
          }
        } else {
          setError(true);
          setStatus(failureStatus(deviceResult.reason));
        }
      } catch {
        if (!disposed) {
          setSession(EMPTY_SESSION);
          setError(true);
          setStatus({ kind: "key", key: "initFailed" });
        }
      }
    })();
    return () => { disposed = true; unlisteners.forEach(fn => fn()); };
  }, []);

  async function run(statusKey: StatusKey, action: () => Promise<void>) {
    if (running.current) return;
    running.current = true;
    setBusy(true); setError(false); setStatus({ kind: "key", key: statusKey });
    try { await action(); }
    catch (value) { setError(true); setStatus(failureStatus(value)); }
    finally { running.current = false; setBusy(false); }
  }

  async function changeLanguage(next: string) {
    if (!isSupportedLang(next) || next === lang) return;
    const previous = lang;
    setLang(next);
    if (!native) return;
    try {
      const saved = await invoke<string>("set_language", { lang: next });
      if (isSupportedLang(saved)) setLang(saved);
    } catch (value) {
      setLang(previous);
      setError(true);
      setStatus(failureStatus(value));
    }
  }

  async function refreshSessionAndRenewal() {
    const [sessionResult, renewalResult] = await Promise.allSettled([
      invoke<SessionState>("session_state"),
      invoke<RenewalStatus>("renewal_status"),
    ]);
    if (sessionResult.status === "fulfilled") applySession(sessionResult.value);
    if (renewalResult.status === "fulfilled") setRenewal(renewalResult.value);
  }

  async function refreshRenewal() {
    try { setRenewal(await invoke<RenewalStatus>("renewal_status")); }
    catch { /* The renewal panel keeps its last known state. */ }
  }

  async function retryStorageCheck() {
    await run("checkingStorage", async () => {
      const ok = await invoke<boolean>("protected_storage_available");
      setProtectedStorage(ok);
      setStatus({ kind: "key", key: ok ? "storageAvailable" : "storageUnavailable" });
      if (!ok) setError(true);
    });
  }

  async function refresh() {
    await run("searchingDevices", async () => {
      const found = await invoke<Device[]>("list_devices");
      setDevices(found);
      if (found.length === 1 && (!selected || !found.some(d => d.udid === selected))) {
        await invoke("select_device", { udid: found[0].udid });
        setSelected(found[0].udid);
        await refreshPending();
        setStatus({ kind: "key", key: "deviceAutoSelected", name: found[0].name });
        return;
      }
      if (!found.some(d => d.udid === selected)) { setSelected(""); }
      await refreshPending();
      setStatus({ kind: "key", key: found.length ? "deviceChooseFromList" : "deviceConnectPrompt" });
    });
  }

  async function chooseDevice(udid: string) {
    await run("checkingDevice", async () => {
      await invoke("select_device", { udid });
      setSelected(udid);
      await refreshPending();
      setStatus({ kind: "key", key: "deviceSelected" });
    });
  }

  async function chooseIpa() {
    await run("choosingIpa", async () => {
      const info = await invoke<Ipa | null>("choose_ipa");
      if (info) {
        setIpa(info);
        setJustInstalled(null);
        setStatus({ kind: "key", key: "ipaVerified" });
      } else {
        setStatus({ kind: "key", key: "ipaCanceled" });
      }
    });
  }

  async function login(event: React.FormEvent) {
    event.preventDefault();
    const cleanEmail = email.trim();
    const value = password;
    if (!cleanEmail || !value) {
      setError(true);
      setStatus({ kind: "key", key: "credentialsRequired" });
      return;
    }
    setEmail(cleanEmail);
    setPassword("");
    setShowPassword(false);
    await run("loggingIn", async () => {
      await invoke("login_new", {
        email: cleanEmail,
        password: value,
        anisetteServer: anisetteMode === "builtin" ? "builtin:coreadi" : anisette.trim(),
        persistSession,
      });
      setSession({ status: "active", email: cleanEmail, stored: persistSession });
      await refreshSessionAndRenewal();
      setStatus({ kind: "key", key: "loggedIn" });
    });
  }

  async function logout() {
    await run("loggingOut", async () => {
      await invoke("logout");
      setSession(EMPTY_SESSION);
      await refreshSessionAndRenewal();
      setStatus({ kind: "key", key: "loggedOut" });
    });
  }

  async function forgetSession() {
    await run("forgettingSession", async () => {
      applySession(await invoke<SessionState>("forget_stored_session"));
      await refreshRenewal();
      setStatus({ kind: "key", key: "sessionForgotten" });
    });
  }

  async function retryRestoreSession() {
    await run("restoringSession", async () => {
      applySession(await invoke<SessionState>("retry_restore_session"));
      await refreshRenewal();
      setStatus({ kind: "key", key: "sessionRestored" });
    });
  }

  useEffect(() => {
    if (loginCooldown <= 0) return;
    const timer = window.setInterval(() => {
      setLoginCooldown(prev => (prev > 1 ? prev - 1 : 0));
    }, 1000);
    return () => window.clearInterval(timer);
  }, [loginCooldown]);

  async function saveAnisetteSettings(resetDefaults = false) {
    await run(resetDefaults ? "resettingHeaders" : "savingHeaders", async () => {
      const settings = await invoke<AnisetteSettings>("save_anisette_settings", {
        clientInfo: resetDefaults ? "" : clientInfoInput,
        userAgent: resetDefaults ? "" : userAgentInput,
        forceCustomHeaders: resetDefaults ? false : forceCustomHeaders,
      });
      setAnisetteSettings(settings);
      setClientInfoInput(settings.clientInfo);
      setUserAgentInput(settings.userAgent);
      setForceCustomHeaders(settings.forceCustomHeaders);
      setStatus({ kind: "key", key: settings.isCustom ? "headersSaved" : "headersReset" });
    });
  }

  async function resetAnisetteState(mode: "builtin" | "custom" | "all") {
    await run("resettingAnisette", async () => {
      await invoke("reset_anisette_state", { mode });
      setConfirmResetAnisette(false);
      setStatus({ kind: "key", key: "anisetteReset" });
    });
  }

  async function sendTwoFactor(actionPayload: Record<string, unknown>) {
    if (tfaBusy) return;
    setTfaBusy(true);
    setTfaError("");
    try {
      await invoke("submit_two_factor", { action: actionPayload });
      setCode("");
    } catch (value) {
      setTfaError(failureMessage(value, TRANSLATIONS[langRef.current]));
    } finally {
      setTfaBusy(false);
    }
  }

  async function submitCode(event: React.FormEvent) {
    event.preventDefault();
    await sendTwoFactor({ action: "submit_code", code });
  }

  async function install() {
    const installedApp = ipa;
    const targetDevice = devices.find(d => d.udid === selected) ?? null;
    setJustInstalled(null);
    await run("installing", async () => {
      try {
        await invoke("install_ipa");
        await refreshPending();
        await refreshRenewal();
        if (installedApp && targetDevice) {
          setJustInstalled({
            appName: installedApp.name || installedApp.bundleId,
            bundleId: installedApp.bundleId,
            deviceName: targetDevice.name,
            deviceUdid: targetDevice.udid,
          });
        }
        setStatus({ kind: "key", key: "installed" });
      } catch (value) {
        await refreshPending();
        await refreshSessionAndRenewal();
        throw value;
      }
    });
  }

  async function resolveInstall(item: PendingInstall) {
    await run("resolvingInstall", async () => {
      await invoke("resolve_install_effect", { udid: item.targetDevice, effectId: item.effectId });
      await Promise.allSettled([refreshPending(), refreshRenewal()]);
      setStatus({ kind: "key", key: "installResolved" });
    });
  }

  async function saveRenewalSettings(
    patch: Partial<Pick<RenewalStatus, "enabled" | "renewBeforeHours" | "checkIntervalMinutes">>,
    statusKey: StatusKey,
  ) {
    const next = {
      enabled: renewal.enabled,
      renewBeforeHours: renewal.renewBeforeHours,
      checkIntervalMinutes: renewal.checkIntervalMinutes,
      ...patch,
    };
    await run(statusKey, async () => {
      setRenewal(await invoke<RenewalStatus>("set_renewal_settings", next));
      setStatus({ kind: "key", key: "renewalSaved" });
    });
  }

  async function setRenewalEnabled(enabled: boolean) {
    await saveRenewalSettings({ enabled }, "savingRenewal");
  }

  async function setRenewBefore(hours: number) {
    await saveRenewalSettings({ renewBeforeHours: hours }, "savingRenewal");
  }

  async function setCheckInterval(minutes: number) {
    await saveRenewalSettings({ checkIntervalMinutes: minutes }, "savingRenewal");
  }

  async function toggleAutostart(enabled: boolean) {
    await run(enabled ? "enablingAutostart" : "disablingAutostart", async () => {
      setRenewal(await invoke<RenewalStatus>("set_autostart", { enabled }));
      setStatus({ kind: "key", key: enabled ? "autostartEnabled" : "autostartDisabled" });
    });
  }

  async function trackApp() {
    await run("trackingApp", async () => {
      setRenewal(await invoke<RenewalStatus>("track_current_app"));
      setStatus({ kind: "key", key: "appTracked" });
    });
  }

  async function untrackApp(id: string) {
    await run("untrackingApp", async () => {
      setRenewal(await invoke<RenewalStatus>("untrack_app", { id }));
      setStatus({ kind: "key", key: "appUntracked" });
    });
  }

  async function setTrackedEnabled(id: string, enabled: boolean) {
    await run("savingAppSetting", async () => {
      setRenewal(await invoke<RenewalStatus>("set_tracked_app_enabled", { id, enabled }));
      setStatus({ kind: "key", key: enabled ? "appEnabled" : "appDisabled" });
    });
  }

  async function renewApp(id: string) {
    await run("renewingApp", async () => {
      try {
        setRenewal(await invoke<RenewalStatus>("renew_now", { id }));
        await refreshPending();
        setStatus({ kind: "key", key: "appRenewed" });
      } catch (value) {
        await Promise.allSettled([refreshRenewal(), refreshPending(), refreshSessionAndRenewal()]);
        throw value;
      }
    });
  }

  async function checkRenewals() {
    await run("checkingRenewals", async () => {
      setRenewal(await invoke<RenewalStatus>("check_renewals_now"));
      setStatus({ kind: "key", key: "renewalsScheduled" });
    });
  }

  async function resetRenewal() {
    await run("resettingRenewal", async () => {
      setRenewal(await invoke<RenewalStatus>("reset_renewal_plan"));
      setConfirmResetRenewal(false);
      setStatus({ kind: "key", key: "renewalReset" });
    });
  }

  function pendingPhaseLabel(phase: string): string {
    if (phase === "unknown") return t.pending.phaseUnknown;
    if (phase === "success_recorded_pending_release") return t.pending.phaseSuccessPending;
    return t.pending.phaseStarted;
  }

  const disabled = !native || busy;
  const sessionActive = session.status === "active";
  const sessionRestoring = session.status === "restoring";
  const sessionFailed = session.status === "failed";
  const showLoginForm = !sessionActive && !sessionRestoring;
  const selectedDevice = devices.find(d => d.udid === selected) ?? null;
  const step1Done = Boolean(selectedDevice);
  const step2Done = Boolean(ipa);
  const step3Done = sessionActive;
  const activeStep = !step1Done ? 1 : !step2Done ? 2 : !step3Done ? 3 : 0;
  const selectedHasPending = Boolean(selected && pendingInstalls.some(item => item.targetDevice === selected));
  const accountEmail = session.email ?? (email.trim() ? email.trim() : null);
  const canInstall = !disabled && step1Done && step2Done && step3Done && !selectedHasPending;

  const schedulerTone = renewal.scheduler === "error" ? "red"
    : renewal.scheduler === "inactive" ? ""
    : ["session_required", "device_unavailable", "blocked"].includes(renewal.scheduler) ? "amber"
    : "green";
  const baseSchedulerMessage = native
    ? (renewal.schedulerMessage || (eventsReady ? t.renewalSection.schedulerInactive : t.renewalSection.schedulerChecking))
    : t.preview.schedulerUnavailable;
  const schedulerText = `${baseSchedulerMessage}${renewal.scheduler === "renewing" && renewal.currentApp ? ` — ${renewal.currentApp}` : ""}`;
  const nextCheck = formatTimestamp(renewal.nextCheckAt, lang);
  const statusText = resolveStatus(status, t);

  const missingSteps: string[] = [];
  if (!step1Done) missingSteps.push(t.readiness.deviceTodo);
  if (!step2Done) missingSteps.push(t.readiness.ipaTodo);
  if (!step3Done) missingSteps.push(t.readiness.accountTodo);

  const installedAlreadyTracked = Boolean(
    justInstalled &&
      renewal.apps.some(app => app.bundleId === justInstalled.bundleId && app.deviceUdid === justInstalled.deviceUdid),
  );
  const canTrackFromSuccessCard = Boolean(
    justInstalled &&
      !installedAlreadyTracked &&
      !disabled &&
      ipa?.bundleId === justInstalled.bundleId &&
      selected === justInstalled.deviceUdid &&
      sessionActive,
  );
  const showCustomServerInMainForm = anisetteMode === "custom";
  const advancedTag = `${anisetteMode === "custom" ? t.accountSection.customModeTag : ""}${anisetteSettings?.isCustom ? t.accountSection.customClientInfoTag : ""}`;

  return <main>
    <header>
      <div className="mark" aria-hidden="true">iR</div>
      <div>
        <h1>iReSign</h1>
        <p>{t.header.subtitle}</p>
      </div>
      <div className="header-controls">
        <select
          className="lang-select"
          aria-label={t.header.languageLabel}
          value={lang}
          disabled={busy}
          onChange={event => void changeLanguage(event.target.value)}
        >
          {LANG_OPTIONS.map(option => <option key={option.value} value={option.value}>{option.label}</option>)}
        </select>
        <span className="badge">v0.1</span>
      </div>
    </header>

    {!native && <div className="notice">{t.preview.notice}</div>}

    <div className={protectedStorage === false ? "storage is-bad" : "storage"}>
      <span className={protectedStorage ? "dot green" : protectedStorage === false ? "dot red" : "dot"} />
      <span>{protectedStorage === null ? t.storage.checking : protectedStorage ? t.storage.available : t.storage.unavailable}</span>
      {protectedStorage === false && <button className="secondary compact" disabled={disabled} onClick={() => void retryStorageCheck()}>{t.storage.retry}</button>}
    </div>

    <details className="guide-banner">
      <summary>
        <InfoIcon />
        <span>{t.guide.summary}</span>
        <ChevronIcon className="guide-chevron" />
      </summary>
      <div className="guide-body">
        <p className="guide-intro">{t.guide.intro}</p>
        <div className="guide-steps">
          <div className="guide-step"><strong>{t.guide.step1Title}</strong><p>{t.guide.step1Body}</p></div>
          <div className="guide-step"><strong>{t.guide.step2Title}</strong><p>{t.guide.step2Body}</p></div>
          <div className="guide-step"><strong>{t.guide.step3Title}</strong><p>{t.guide.step3Body}</p></div>
          <div className="guide-step"><strong>{t.guide.step4Title}</strong><p>{t.guide.step4Body}</p></div>
        </div>
      </div>
    </details>

    <section className={step1Done ? "step-done" : activeStep === 1 ? "step-active" : undefined}>
      <div className="section-heading">
        <div>
          <StepNumber index={1} done={step1Done} doneAria={t.steps.stepCompleteAria} />
          <h2>{t.deviceSection.title}</h2>
          {step1Done && <span className="badge success">{t.steps.readyBadge}</span>}
        </div>
        <button className="secondary" disabled={disabled} onClick={() => void refresh()}>{t.deviceSection.refresh}</button>
      </div>
      <p className="hint">{t.deviceSection.hint}</p>
      <label>{t.deviceSection.label}
        <select value={selected} disabled={disabled || !devices.length} onChange={event => void chooseDevice(event.target.value)}>
          <option value="" disabled>{t.deviceSection.placeholder}</option>
          {devices.map(device => <option key={device.udid} value={device.udid}>{device.name} · iOS {device.version} · {device.connectionType}</option>)}
        </select>
      </label>
      {devices.length === 0 && (
        <div className="empty-help">
          <p className="empty-help-title"><InfoIcon /><span>{t.deviceSection.emptyTitle}</span></p>
          <ol>
            <li>{t.deviceSection.emptyTip1}</li>
            <li>{t.deviceSection.emptyTip2}</li>
            <li>{t.deviceSection.emptyTip3}</li>
          </ol>
        </div>
      )}
    </section>

    <section className={step2Done ? "step-done" : activeStep === 2 ? "step-active" : undefined}>
      <div className="section-heading">
        <div>
          <StepNumber index={2} done={step2Done} doneAria={t.steps.stepCompleteAria} />
          <h2>{t.appSection.title}</h2>
          {step2Done && <span className="badge success">{t.steps.readyBadge}</span>}
        </div>
        <button className="secondary" disabled={disabled} onClick={() => void chooseIpa()}>
          {ipa ? t.appSection.change : t.appSection.choose}
        </button>
      </div>
      {ipa ? (
        <div className="ipa">
          <strong>{ipa.name}</strong>
          <span>{t.appSection.versionPrefix} {ipa.version || t.appSection.versionUnknown}</span>
          <code>{ipa.bundleId}</code>
          <small title={ipa.sha256}>SHA-256: {ipa.sha256.slice(0, 20)}…</small>
        </div>
      ) : (
        <p className="empty">{t.appSection.empty}</p>
      )}
    </section>

    <section className={step3Done ? "step-done" : activeStep === 3 ? "step-active" : undefined}>
      <div className="section-heading">
        <div>
          <StepNumber index={3} done={step3Done} doneAria={t.steps.stepCompleteAria} />
          <h2>{t.accountSection.title}</h2>
        </div>
        {sessionActive && <span className="badge success">{t.accountSection.signedInBadge}</span>}
      </div>
      {sessionRestoring ? (
        <div className="restoring"><span className="spinner" aria-hidden="true" /><span>{t.accountSection.restoring}</span></div>
      ) : sessionActive ? (
        <div className="account">
          {accountEmail && <p className="account-email">{accountEmail}</p>}
          <p>{session.stored ? t.accountSection.storedActive : t.accountSection.sessionOnlyActive}</p>
          {!session.stored && <div className="inline-warn">{t.accountSection.sessionNotSavedWarning}</div>}
          <div className="account-actions"><button className="secondary" disabled={disabled} onClick={() => void logout()}>{t.accountSection.signOut}</button></div>
        </div>
      ) : (
        <>
          {sessionFailed && <div className="alert" role="alert">{t.accountSection.inactiveAlert}</div>}
          {sessionFailed && session.stored && (
            <div className="account-recovery">
              <button className="secondary" disabled={disabled} onClick={() => void retryRestoreSession()}>{t.accountSection.retryRestore}</button>
              <button className="secondary danger" disabled={disabled} onClick={() => void forgetSession()}>{t.accountSection.forgetStored}</button>
            </div>
          )}
          {showLoginForm && (
            <form onSubmit={event => void login(event)} autoComplete="off">
              <div className="trust-note"><ShieldIcon /><span>{t.accountSection.whyNeededNote}</span></div>
              {showCustomServerInMainForm && (
                <label>{t.accountSection.serverUrlLabel}
                  <input type="url" placeholder={t.accountSection.serverUrlPlaceholder} value={anisette} onChange={event => setAnisette(event.target.value)} disabled={disabled} required />
                </label>
              )}
              <div className="fields">
                <label>{t.accountSection.emailLabel}
                  <input type="email" placeholder={t.accountSection.emailPlaceholder} autoComplete="off" value={email} onChange={event => setEmail(event.target.value)} disabled={disabled} required />
                </label>
                <label>{t.accountSection.passwordLabel}
                  <div className="password-wrap">
                    <input type={showPassword ? "text" : "password"} autoComplete="off" value={password} onChange={event => setPassword(event.target.value)} disabled={disabled} required />
                    <button
                      type="button"
                      className="toggle-vis"
                      aria-label={showPassword ? t.accountSection.hidePasswordAria : t.accountSection.showPasswordAria}
                      aria-pressed={showPassword}
                      disabled={disabled}
                      onClick={() => setShowPassword(prev => !prev)}
                    >
                      <EyeIcon open={showPassword} />
                    </button>
                  </div>
                </label>
              </div>
              <label className="check">
                <input type="checkbox" checked={persistSession} disabled={disabled} onChange={event => setPersistSession(event.target.checked)} />
                <span>{t.accountSection.persistSession}</span>
              </label>
              <p className="hint">{anisetteMode === "builtin" ? t.accountSection.builtinHint : t.accountSection.customHint}</p>
              <button className="secondary" type="submit" disabled={disabled || !protectedStorage || !eventsReady || loginCooldown > 0}>
                {loginCooldown > 0 ? t.accountSection.cooldownWait(loginCooldown) : t.accountSection.signIn}
              </button>
            </form>
          )}
        </>
      )}
      <details className="advanced">
        <summary>{t.accountSection.advancedSummary}{advancedTag}</summary>
        <div className="advanced-body">
          <p className="hint">{t.accountSection.advancedHeadersHint}</p>
          <label>{t.accountSection.anisetteLabel}
            <select value={anisetteMode} disabled={disabled} onChange={event => setAnisetteMode(event.target.value === "builtin" ? "builtin" : "custom")}>
              <option value="builtin" disabled={builtinAnisette === false}>{builtinAnisette !== false ? t.accountSection.builtinAvailable : t.accountSection.builtinUnavailable}</option>
              <option value="custom">{t.accountSection.customOption}</option>
            </select>
          </label>
          <label>X-MMe-Client-Info
            <input type="text" placeholder={anisetteSettings?.defaultClientInfo ?? ""} value={clientInfoInput} onChange={event => setClientInfoInput(event.target.value)} disabled={disabled} />
          </label>
          <label>User-Agent
            <input type="text" placeholder={anisetteSettings?.defaultUserAgent ?? ""} value={userAgentInput} onChange={event => setUserAgentInput(event.target.value)} disabled={disabled} />
          </label>
          <label className="check">
            <input type="checkbox" checked={forceCustomHeaders} disabled={disabled} onChange={event => setForceCustomHeaders(event.target.checked)} />
            <span>{t.accountSection.forceCustomHeaders}</span>
          </label>
          <div className="account-actions">
            <button type="button" className="secondary compact" disabled={disabled} onClick={() => void saveAnisetteSettings(false)}>{t.accountSection.saveHeaders}</button>
            <button type="button" className="secondary compact" disabled={disabled} onClick={() => void saveAnisetteSettings(true)}>{t.accountSection.resetDefaults}</button>
          </div>
          <div className="advanced-divider" />
          <p className="hint">{t.accountSection.resetAnisetteHint}</p>
          {!confirmResetAnisette ? (
            <button type="button" className="secondary compact" disabled={disabled} onClick={() => setConfirmResetAnisette(true)}>{t.accountSection.resetAnisetteButton}</button>
          ) : (
            <div className="account-actions">
              <button type="button" className="secondary danger compact" disabled={disabled} onClick={() => void resetAnisetteState(anisetteMode)}>
                {t.accountSection.confirmReset(anisetteMode)}
              </button>
              <button type="button" className="secondary danger compact" disabled={disabled} onClick={() => void resetAnisetteState("all")}>{t.accountSection.resetBothModes}</button>
              <button type="button" className="secondary compact" disabled={disabled} onClick={() => setConfirmResetAnisette(false)}>{t.accountSection.cancel}</button>
            </div>
          )}
        </div>
      </details>
    </section>

    {(busy || error || status.kind !== "key" || status.key !== "initial") && (
      <div className={error ? "status error" : "status"} role={error ? "alert" : "status"}>
        {busy && <span className="spinner" aria-hidden="true" />}
        <span>{statusText}</span>
      </div>
    )}

    {pendingInstalls.map(item => {
      const matchedDevice = devices.find(d => d.udid === item.targetDevice) ?? null;
      const deviceLabel = matchedDevice
        ? `${matchedDevice.name} (${matchedDevice.connectionType})`
        : item.targetDevice;
      return (
        <section key={item.effectId} aria-labelledby={`pending-install-title-${item.effectId}`}>
          <h2 id={`pending-install-title-${item.effectId}`}>{t.pending.title}</h2>
          <p>{pendingPhaseLabel(item.phase)}{t.pending.blockedSuffix}</p>
          <div className="ipa">
            <strong>{item.bundleId}</strong>
            <code title={item.targetDevice}>iPhone: {deviceLabel}</code>
            <small>{t.pending.operation}: {item.effectId}</small>
            <small title={item.artifactSha256}>SHA-256: {item.artifactSha256.slice(0, 20)}…</small>
            {!matchedDevice && <small>{t.pending.deviceDisconnectedHint}</small>}
          </div>
          <p className="hint">{t.pending.hint}</p>
          <button className="secondary" disabled={disabled} onClick={() => void resolveInstall(item)}>{t.pending.resolveButton}</button>
        </section>
      );
    })}

    <div className={missingSteps.length === 0 && !selectedHasPending ? "readiness-box is-ready" : "readiness-box"}>
      <div className="readiness-pills">
        <span className={step1Done ? "readiness-pill ok" : "readiness-pill"}>
          {step1Done && <CheckIcon />}
          <span>{selectedDevice ? t.readiness.deviceDone(selectedDevice.name) : t.readiness.deviceTodo}</span>
        </span>
        <span className={step2Done ? "readiness-pill ok" : "readiness-pill"}>
          {step2Done && <CheckIcon />}
          <span>{ipa ? t.readiness.ipaDone(ipa.name || ipa.bundleId) : t.readiness.ipaTodo}</span>
        </span>
        <span className={step3Done ? "readiness-pill ok" : "readiness-pill"}>
          {step3Done && <CheckIcon />}
          <span>{step3Done ? t.readiness.accountDone(accountEmail) : t.readiness.accountTodo}</span>
        </span>
      </div>
      {(selectedHasPending || (missingSteps.length === 0 && selectedDevice && ipa)) && (
        <p className={missingSteps.length === 0 && !selectedHasPending ? "readiness-summary ok" : "readiness-summary"}>
          {selectedHasPending
            ? t.readiness.blockedByPending
            : t.readiness.allReady(ipa!.name || ipa!.bundleId, selectedDevice!.name)}
        </p>
      )}
      <button className="primary" disabled={!canInstall} onClick={() => void install()}>
        {busy ? t.installButton.busy : t.installButton.ready}
      </button>
    </div>

    {justInstalled && (
      <section className="success-card" aria-live="polite">
        <div className="success-head">
          <h2 className="success-title"><CheckIcon /><span>{t.postInstall.title}</span></h2>
        </div>
        <p>{t.postInstall.subtitle(justInstalled.appName, justInstalled.deviceName)}</p>
        <div className="ios-steps">
          <div className="ios-step"><strong>{t.postInstall.trustTitle}</strong><span>{t.postInstall.trustPath}</span></div>
          <div className="ios-step"><strong>{t.postInstall.devModeTitle}</strong><span>{t.postInstall.devModePath}</span></div>
        </div>
        <div className="success-actions">
          {installedAlreadyTracked ? (
            <span className="success-tracked"><CheckIcon /><span>{t.postInstall.alreadyTracked}</span></span>
          ) : canTrackFromSuccessCard ? (
            <button type="button" className="secondary" disabled={disabled} onClick={() => void trackApp()}>{t.postInstall.trackButton}</button>
          ) : null}
          <button type="button" className="secondary compact" onClick={() => setJustInstalled(null)}>{t.postInstall.dismiss}</button>
        </div>
      </section>
    )}

    <section aria-labelledby="renewal-title">
      <div className="section-heading">
        <div><StepNumber index={4} done={renewal.enabled && renewal.apps.length > 0} doneAria={t.steps.stepCompleteAria} /><h2 id="renewal-title">{t.renewalSection.title}</h2></div>
        <label className="toggle">
          <input type="checkbox" aria-label={t.renewalSection.title} checked={renewal.enabled} disabled={disabled} onChange={event => void setRenewalEnabled(event.target.checked)} />
          <span>{renewal.enabled ? t.renewalSection.enabled : t.renewalSection.disabled}</span>
        </label>
      </div>
      <p className="hint">{t.renewalSection.hint}</p>
      {renewal.enabled && sessionActive && !session.stored && (
        <div className="inline-warn">{t.renewalSection.sessionOnlyRenewalWarn}</div>
      )}
      <div className="settings-grid">
        <label>{t.renewalSection.renewBeforeLabel}
          <select value={renewal.renewBeforeHours} disabled={disabled} onChange={event => void setRenewBefore(Number(event.target.value))}>
            {[24, 48, 72, 120].map(hours => <option key={hours} value={hours}>{t.renewalSection.hoursUnit(hours)}</option>)}
          </select>
        </label>
        <label>{t.renewalSection.checkIntervalLabel}
          <select value={renewal.checkIntervalMinutes} disabled={disabled} onChange={event => void setCheckInterval(Number(event.target.value))}>
            {[5, 15, 30, 60].map(minutes => <option key={minutes} value={minutes}>{t.renewalSection.minutesUnit(minutes)}</option>)}
          </select>
        </label>
      </div>
      <label className="check">
        <input type="checkbox" checked={renewal.autostart} disabled={disabled} onChange={event => void toggleAutostart(event.target.checked)} />
        <span>{t.renewalSection.autostartLabel}</span>
      </label>
      {!renewal.autostart && <p className="field-tip">{t.renewalSection.autostartTip}</p>}
      <div className="renewal-actions">
        <button className="secondary" disabled={disabled || !ipa || !selected || !sessionActive} onClick={() => void trackApp()}>{t.renewalSection.trackCurrent}</button>
      </div>
      <div className="scheduler">
        <div className="scheduler-text"><span className={schedulerTone ? `dot ${schedulerTone}` : "dot"} aria-hidden="true" /><div>
          <p>{schedulerText}</p>
          {nextCheck && <small>{t.renewalSection.nextCheck}: {nextCheck}</small>}
        </div></div>
        <button className="secondary compact" disabled={disabled || renewal.scheduler === "renewing"} onClick={() => void checkRenewals()}>{t.renewalSection.checkNow}</button>
      </div>
      {renewal.scheduler === "error" && (
        <div className="warning">
          <p>{t.renewalSection.schedulerError}</p>
          {!confirmResetRenewal ? (
            <button className="secondary danger compact" disabled={disabled} onClick={() => setConfirmResetRenewal(true)}>{t.renewalSection.resetList}</button>
          ) : (
            <div className="warning-actions">
              <button className="secondary danger compact" disabled={disabled} onClick={() => void resetRenewal()}>{t.renewalSection.confirmResetList}</button>
              <button className="secondary compact" disabled={disabled} onClick={() => setConfirmResetRenewal(false)}>{t.renewalSection.cancelReset}</button>
            </div>
          )}
        </div>
      )}
      <div className="tracked-list">
        {renewal.apps.length === 0 ? (
          <p className="empty">{t.renewalSection.emptyList}</p>
        ) : (
          renewal.apps.map(app => {
            const expires = formatTimestamp(app.profileExpiresAt, lang);
            const delta = expiryBadgeInfo(app.profileExpiresAt, renewal.renewBeforeHours, t);
            const renewed = formatTimestamp(app.lastRenewedAt, lang);
            const matchedDevice = devices.find(d => d.udid === app.deviceUdid) ?? null;
            const deviceLabel = matchedDevice
              ? `${matchedDevice.name} (${matchedDevice.connectionType})`
              : `${app.deviceUdid.slice(0, 8)}…`;
            return (
              <article className="tracked" key={app.id}>
                <div className="tracked-head">
                  <div><strong>{app.name || app.bundleId}</strong><code>{app.bundleId}</code></div>
                  <label className="check">
                    <input type="checkbox" checked={app.enabled} disabled={disabled} onChange={event => void setTrackedEnabled(app.id, event.target.checked)} />
                    <span>{t.renewalSection.enableApp}</span>
                  </label>
                </div>
                <div className="tracked-meta">
                  <span title={app.deviceUdid}>iPhone: {deviceLabel}</span>
                  <span>
                    {t.renewalSection.profileUntil}: {expires ?? t.renewalSection.expiryUnknown}
                    {delta && <span className={`expiry-badge ${delta.tone}`}>{delta.label}</span>}
                  </span>
                  <span>{t.renewalSection.lastRenewed}: {renewed ?? t.renewalSection.neverRenewed}</span>
                </div>
                <Outcome app={app} messages={t} />
                <div className="tracked-actions">
                  <button className="secondary compact" disabled={disabled} onClick={() => void renewApp(app.id)}>{t.renewalSection.renewNow}</button>
                  <button className="secondary danger compact" disabled={disabled} onClick={() => void untrackApp(app.id)}>{t.renewalSection.remove}</button>
                </div>
              </article>
            );
          })
        )}
      </div>
    </section>

    <footer>{t.footer}</footer>

    {challenge && (
      <div className="overlay">
        <div className="modal" role="dialog" aria-modal="true" aria-labelledby="tfa-title">
          <h2 id="tfa-title">{t.tfa.title}</h2>
          <p>{challenge.mode === "choose" ? t.tfa.modeChoose : challenge.mode === "sms" ? t.tfa.modeSms : t.tfa.modeDevice}</p>
          {challenge.mode === "device" && <p className="hint">{t.tfa.deviceWaitHint}</p>}
          {(tfaError || challenge.retry) && <div className="alert" role="alert">{tfaError || t.tfa.retryHint}</div>}
          {challenge.mode !== "choose" && (
            <form onSubmit={event => void submitCode(event)}>
              <label>{t.tfa.codeLabel}
                <input
                  className="modal-code-input"
                  autoFocus
                  inputMode="numeric"
                  pattern="[0-9]{6}"
                  maxLength={6}
                  value={code}
                  disabled={tfaBusy}
                  onChange={event => setCode(event.target.value.replace(/\D/g, ""))}
                  autoComplete="one-time-code"
                  required
                />
              </label>
              <div className="modal-actions">
                <button type="button" className="secondary" disabled={tfaBusy} onClick={() => void sendTwoFactor({ action: "resend_code" })}>{t.tfa.resend}</button>
                <button className="primary" disabled={tfaBusy || code.length !== 6}>{tfaBusy ? t.tfa.verifying : t.tfa.confirm}</button>
              </div>
            </form>
          )}
          {challenge.numbers.length > 0 && (challenge.mode === "choose" || challenge.mode === "device") && (
            <div className="modal-fallback">
              {challenge.numbers.length > 1 && (
                <label>{t.tfa.smsNumberLabel}
                  <select value={smsNumberId ?? challenge.numbers[0].id} disabled={tfaBusy} onChange={event => setSmsNumberId(Number(event.target.value))}>
                    {challenge.numbers.map(phone => <option key={phone.id} value={phone.id}>{phone.label}</option>)}
                  </select>
                </label>
              )}
              <button type="button" className="secondary" disabled={tfaBusy} onClick={() => void sendTwoFactor({ action: "send_sms", numberId: smsNumberId ?? challenge.numbers[0].id })}>
                {t.tfa.getSmsCode}{challenge.numbers.length === 1 ? ` (${challenge.numbers[0].label})` : ""}
              </button>
            </div>
          )}
          {(challenge.mode === "choose" || challenge.mode === "sms") && (
            <div className="modal-fallback">
              <button type="button" className="secondary" disabled={tfaBusy} onClick={() => void sendTwoFactor({ action: "send_to_devices" })}>{t.tfa.sendToDevices}</button>
            </div>
          )}
          <div className="modal-actions">
            <button type="button" className="secondary" disabled={tfaBusy} onClick={() => void sendTwoFactor({ action: "abort" })}>{t.tfa.cancel}</button>
          </div>
        </div>
      </div>
    )}
  </main>;
}

createRoot(document.getElementById("root")!).render(<App />);
