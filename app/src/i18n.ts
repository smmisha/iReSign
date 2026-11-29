export type Lang = "ru" | "uk" | "en";

export const LANG_OPTIONS: ReadonlyArray<{ value: Lang; label: string }> = [
  { value: "ru", label: "Русский" },
  { value: "uk", label: "Українська" },
  { value: "en", label: "English" },
];

export const DATE_LOCALES: Record<Lang, string> = {
  ru: "ru-RU",
  uk: "uk-UA",
  en: "en-US",
};

/**
 * Normalizes a BCP-47 locale tag (`ru-UA` -> `ru`, `uk-UA` -> `uk`, fallback `en`).
 */
export function normalizeLocale(tag: string | null | undefined): Lang | null {
  if (!tag) return null;
  const primary = tag.trim().split(/[-_.@]/)[0]?.toLowerCase() ?? "";
  if (!primary) return null;
  if (primary === "uk" || primary === "ukr") return "uk";
  if (primary === "ru" || primary === "rus") return "ru";
  return "en";
}

/**
 * Detects an initial UI language from browser/WebView locale settings for
 * first paint and preview mode before native Tauri IPC responds.
 */
export function detectBrowserLang(): Lang {
  if (typeof navigator === "undefined") return "en";
  const candidates = navigator.languages?.length ? navigator.languages : [navigator.language];
  for (const tag of candidates) {
    const resolved = normalizeLocale(tag);
    if (resolved) return resolved;
  }
  return "en";
}

export function isSupportedLang(value: unknown): value is Lang {
  return value === "ru" || value === "uk" || value === "en";
}

export type StatusKey =
  | "initial"
  | "genericFailure"
  | "initFailed"
  | "deviceAutoSelected"
  | "deviceDetectedSelect"
  | "deviceConnectPrompt"
  | "checkingStorage"
  | "storageAvailable"
  | "storageUnavailable"
  | "searchingDevices"
  | "deviceChooseFromList"
  | "checkingDevice"
  | "deviceSelected"
  | "choosingIpa"
  | "ipaVerified"
  | "ipaCanceled"
  | "credentialsRequired"
  | "loggingIn"
  | "loggedIn"
  | "loggingOut"
  | "loggedOut"
  | "forgettingSession"
  | "sessionForgotten"
  | "restoringSession"
  | "sessionRestored"
  | "resettingHeaders"
  | "savingHeaders"
  | "headersSaved"
  | "headersReset"
  | "resettingAnisette"
  | "anisetteReset"
  | "installing"
  | "installed"
  | "resolvingInstall"
  | "installResolved"
  | "savingRenewal"
  | "renewalSaved"
  | "enablingAutostart"
  | "disablingAutostart"
  | "autostartEnabled"
  | "autostartDisabled"
  | "trackingApp"
  | "appTracked"
  | "untrackingApp"
  | "appUntracked"
  | "savingAppSetting"
  | "appEnabled"
  | "appDisabled"
  | "renewingApp"
  | "appRenewed"
  | "checkingRenewals"
  | "renewalsScheduled"
  | "resettingRenewal"
  | "renewalReset";

export type Messages = {
  header: {
    subtitle: string;
    languageLabel: string;
  };
  guide: {
    summary: string;
    intro: string;
    step1Title: string;
    step1Body: string;
    step2Title: string;
    step2Body: string;
    step3Title: string;
    step3Body: string;
    step4Title: string;
    step4Body: string;
  };
  preview: {
    notice: string;
    schedulerUnavailable: string;
  };
  storage: {
    checking: string;
    available: string;
    unavailable: string;
    retry: string;
  };
  steps: {
    readyBadge: string;
    stepCompleteAria: string;
  };
  deviceSection: {
    title: string;
    refresh: string;
    hint: string;
    label: string;
    placeholder: string;
    emptyTitle: string;
    emptyTip1: string;
    emptyTip2: string;
    emptyTip3: string;
  };
  appSection: {
    title: string;
    choose: string;
    change: string;
    versionPrefix: string;
    versionUnknown: string;
    empty: string;
  };
  accountSection: {
    title: string;
    signedInBadge: string;
    restoring: string;
    storedActive: string;
    sessionOnlyActive: string;
    sessionNotSavedWarning: string;
    signOut: string;
    inactiveAlert: string;
    retryRestore: string;
    forgetStored: string;
    whyNeededNote: string;
    anisetteLabel: string;
    builtinAvailable: string;
    builtinUnavailable: string;
    customOption: string;
    serverUrlLabel: string;
    serverUrlPlaceholder: string;
    emailLabel: string;
    emailPlaceholder: string;
    passwordLabel: string;
    showPasswordAria: string;
    hidePasswordAria: string;
    persistSession: string;
    builtinHint: string;
    customHint: string;
    signIn: string;
    cooldownWait: (seconds: number) => string;
    advancedSummary: string;
    customModeTag: string;
    customClientInfoTag: string;
    advancedHeadersHint: string;
    forceCustomHeaders: string;
    saveHeaders: string;
    resetDefaults: string;
    resetAnisetteHint: string;
    resetAnisetteButton: string;
    confirmReset: (mode: "builtin" | "custom") => string;
    resetBothModes: string;
    cancel: string;
  };
  pending: {
    title: string;
    blockedSuffix: string;
    operation: string;
    deviceDisconnectedHint: string;
    hint: string;
    resolveButton: string;
    phaseUnknown: string;
    phaseSuccessPending: string;
    phaseStarted: string;
  };
  readiness: {
    deviceDone: (name: string) => string;
    deviceTodo: string;
    ipaDone: (name: string) => string;
    ipaTodo: string;
    accountDone: (email: string | null) => string;
    accountTodo: string;
    missingPrefix: string;
    blockedByPending: string;
    allReady: (appName: string, deviceName: string) => string;
  };
  installButton: {
    busy: string;
    ready: string;
  };
  postInstall: {
    title: string;
    subtitle: (appName: string, deviceName: string) => string;
    trustTitle: string;
    trustPath: string;
    devModeTitle: string;
    devModePath: string;
    trackButton: string;
    alreadyTracked: string;
    dismiss: string;
  };
  renewalSection: {
    title: string;
    enabled: string;
    disabled: string;
    hint: string;
    renewBeforeLabel: string;
    hoursUnit: (hours: number) => string;
    checkIntervalLabel: string;
    minutesUnit: (minutes: number) => string;
    autostartLabel: string;
    autostartTip: string;
    sessionOnlyRenewalWarn: string;
    trackCurrent: string;
    schedulerChecking: string;
    schedulerInactive: string;
    schedulerOff: string;
    nextCheck: string;
    checkNow: string;
    schedulerError: string;
    resetList: string;
    confirmResetList: string;
    cancelReset: string;
    emptyList: string;
    enableApp: string;
    profileUntil: string;
    expiryUnknown: string;
    expiryExpired: string;
    expiryLessThanHour: string;
    expiryInHours: (hours: number) => string;
    expiryInDays: (days: number) => string;
    lastRenewed: string;
    neverRenewed: string;
    renewNow: string;
    remove: string;
    outcomeSucceeded: string;
    outcomeBlocked: string;
    outcomePending: string;
    outcomeFailedFallback: string;
  };
  footer: string;
  tfa: {
    title: string;
    modeChoose: string;
    modeSms: string;
    modeDevice: string;
    deviceWaitHint: string;
    retryHint: string;
    codeLabel: string;
    resend: string;
    verifying: string;
    confirm: string;
    smsNumberLabel: string;
    getSmsCode: string;
    sendToDevices: string;
    cancel: string;
  };
  status: Record<Exclude<StatusKey, "deviceAutoSelected">, string> & {
    deviceAutoSelected: (name: string) => string;
  };
  renewalErrors: Record<string, string>;
};

const ru: Messages = {
  header: {
    subtitle: "Установка и автопродление приложений на iPhone с Windows",
    languageLabel: "Язык интерфейса",
  },
  guide: {
    summary: "Впервые здесь? Пошаговая памятка за 1 минуту",
    intro: "Бесплатный сертификат Apple работает 7 дней (до 3 приложений на бесплатном аккаунте). Автопродление ниже переподписывает приложение само, пока ПК включён.",
    step1Title: "1. Подключите iPhone",
    step1Body: "Нужны кабель USB (или Wi-Fi-синхронизация) и установленный Apple Devices или iTunes на Windows. На iPhone нажмите «Доверять».",
    step2Title: "2. Выберите файл .ipa",
    step2Body: "Укажите файл приложения (например, app.ipa) — перед установкой архив проверяется.",
    step3Title: "3. Войдите в Apple Account",
    step3Body: "Нужен Apple ID для выпуска личного 7-дневного сертификата. Пароль не сохраняется; при желании подойдёт отдельный запасной аккаунт.",
    step4Title: "4. Включите режим разработчика на iPhone",
    step4Body: "После первой установки откройте на iPhone Настройки → Основные → VPN и управление устройством (доверить профилю) и Режим разработчика.",
  },
  preview: {
    notice: "Это просмотр интерфейса. Подключение iPhone и подпись доступны в Windows-приложении.",
    schedulerUnavailable: "Автопродление недоступно в режиме просмотра.",
  },
  storage: {
    checking: "Проверка защищённого хранилища Windows…",
    available: "Защита Windows активна (токены шифруются системой)",
    unavailable: "Защищённое хранилище Windows недоступно — вход отключён",
    retry: "Повторить проверку",
  },
  steps: {
    readyBadge: "Готово",
    stepCompleteAria: "Шаг выполнен",
  },
  deviceSection: {
    title: "iPhone",
    refresh: "Обновить список",
    hint: "Подключите iPhone по USB (или Wi-Fi-синхронизации), разблокируйте экран и подтвердите доверие компьютеру.",
    label: "Устройство",
    placeholder: "Выберите подключённый iPhone",
    emptyTitle: "iPhone не найден. Проверьте перед обновлением:",
    emptyTip1: "Экран iPhone разблокирован, на телефоне нажато «Доверять этому компьютеру».",
    emptyTip2: "На Windows установлено приложение Apple Devices (Microsoft Store) или iTunes — без него драйвер не увидит телефон.",
    emptyTip3: "Кабель передаёт данные (не только зарядку); при необходимости попробуйте другой USB-порт и нажмите «Обновить список».",
  },
  appSection: {
    title: "Файл приложения (.ipa)",
    choose: "Выбрать .ipa",
    change: "Выбрать другой",
    versionPrefix: "Версия",
    versionUnknown: "не указана",
    empty: "Укажите локальный файл .ipa (например, app.ipa). Сначала проверим архив и сведения о приложении.",
  },
  accountSection: {
    title: "Apple Account (для личной подписи)",
    signedInBadge: "Вход выполнен",
    restoring: "Восстановление сохранённой сессии Apple Account…",
    storedActive: "Сессия сохранена в защищённом хранилище Windows и будет восстановлена после перезапуска.",
    sessionOnlyActive: "Сессия действует только до закрытия iReSign.",
    sessionNotSavedWarning: "Чтобы автопродление работало после перезагрузки ПК без ввода пароля, при следующем входе отметьте сохранение сессии.",
    signOut: "Выйти",
    inactiveAlert: "Сессия Apple Account не активна. Войдите снова или повторите восстановление.",
    retryRestore: "Восстановить сессию",
    forgetStored: "Забыть сохранённую сессию",
    whyNeededNote: "Apple выдаёт 7-дневную подпись только по вашему Apple ID. Пароль уходит напрямую на серверы Apple и нигде не сохраняется.",
    anisetteLabel: "Режим Anisette",
    builtinAvailable: "Встроенный — локальный macOS Anisette (рекомендуется)",
    builtinUnavailable: "Встроенный — недоступен (не удалось открыть папку данных)",
    customOption: "Свой Anisette-сервис",
    serverUrlLabel: "Адрес сервиса Anisette",
    serverUrlPlaceholder: "https://ваш-сервис или http://127.0.0.1:6969",
    emailLabel: "Apple Account (почта)",
    emailPlaceholder: "name@icloud.com",
    passwordLabel: "Пароль",
    showPasswordAria: "Показать пароль",
    hidePasswordAria: "Скрыть пароль",
    persistSession: "Запомнить сессию в Windows (для автопродления; пароль не сохраняется)",
    builtinHint: "Используется встроенный локальный модуль Anisette — сторонние серверы не нужны.",
    customHint: "Свой Anisette-сервис без HTTPS разрешён только локально: 127.0.0.1 или localhost.",
    signIn: "Войти в Apple Account",
    cooldownWait: seconds => `Подождите ${seconds} с…`,
    advancedSummary: "Дополнительные настройки Anisette (для опытных)",
    customModeTag: " · свой сервис",
    customClientInfoTag: " · свой Client-Info",
    advancedHeadersHint: "Встроенный режим работает сам для большинства пользователей. Меняйте режим или Mac-заголовки только если знаете, что делаете (или если Apple отклоняет токен разработчика).",
    forceCustomHeaders: "Применять эти заголовки также для своего v3-сервиса",
    saveHeaders: "Сохранить заголовки",
    resetDefaults: "Сбросить по умолчанию",
    resetAnisetteHint: "Сброс технической привязки Anisette помогает, если провижининг рассинхронизировался или Apple отклоняет токен. При следующем входе машина привяжется заново; сохранённые IPA и автопродление не удаляются.",
    resetAnisetteButton: "Сбросить состояние Anisette",
    confirmReset: mode => `Подтвердить сброс (${mode === "builtin" ? "встроенный" : "свой сервис"})`,
    resetBothModes: "Сбросить оба режима",
    cancel: "Отмена",
  },
  pending: {
    title: "Проверьте предыдущую установку",
    blockedSuffix: ". Автоматический повтор для этого iPhone заблокирован.",
    operation: "Операция",
    deviceDisconnectedHint: "Это устройство сейчас не подключено — блокировку можно снять и без него.",
    hint: "Проверьте приложение на этом iPhone. Если установка ещё продолжается, дождитесь её завершения. Кнопка ниже сохраняет ваше решение разрешить отдельную попытку; она не подтверждает успешную установку и не запускает новую.",
    resolveButton: "Проверил приложение на iPhone — разрешить повтор",
    phaseUnknown: "Результат неизвестен",
    phaseSuccessPending: "Отчёт о завершении сохранён; требуется проверка",
    phaseStarted: "Начата ранее; результат не подтверждён",
  },
  readiness: {
    deviceDone: name => `iPhone: ${name}`,
    deviceTodo: "1. Подключите iPhone",
    ipaDone: name => `.ipa: ${name}`,
    ipaTodo: "2. Выберите .ipa",
    accountDone: email => (email ? `Аккаунт: ${email}` : "Аккаунт: вход выполнен"),
    accountTodo: "3. Войдите в Apple ID",
    missingPrefix: "Перед установкой осталось",
    blockedByPending: "Сначала подтвердите результат предыдущей установки в блоке выше.",
    allReady: (appName, deviceName) => `Всё готово: «${appName}» будет подписано и установлено на «${deviceName}».`,
  },
  installButton: {
    busy: "Выполняется… Не отключайте iPhone",
    ready: "Подписать и установить",
  },
  postInstall: {
    title: "Приложение установлено! Последний шаг на iPhone",
    subtitle: (appName, deviceName) => `«${appName}» перенесено на «${deviceName}». Если при запуске iOS просит разрешение, сделайте два действия один раз:`,
    trustTitle: "1. Доверить сертификату разработчика",
    trustPath: "Настройки iPhone → Основные → VPN и управление устройством → ваш Apple ID → Доверять.",
    devModeTitle: "2. Включить режим разработчика (iOS 16+)",
    devModePath: "Настройки iPhone → Конфиденциальность и безопасность → Режим разработчика → Вкл (потребуется перезагрузка iPhone).",
    trackButton: "Добавить в автопродление раз в 7 дней",
    alreadyTracked: "Приложение уже отслеживается для автопродления.",
    dismiss: "Скрыть памятку",
  },
  renewalSection: {
    title: "Автопродление",
    enabled: "Включено",
    disabled: "Выключено",
    hint: "Бесплатный профиль действует 7 дней. iReSign проверяет срок в фоне (в системном трее при закрытии окна) и переподписывает приложение по USB или Wi-Fi-синхронизации.",
    renewBeforeLabel: "Продлевать за",
    hoursUnit: hours => `${hours} ч`,
    checkIntervalLabel: "Проверять каждые",
    minutesUnit: minutes => `${minutes} мин`,
    autostartLabel: "Запускать iReSign в фоне при входе в Windows",
    autostartTip: "Рекомендуется включить, если добавляете приложения в автопродление — программа будет стартовать свёрнутой в трей.",
    sessionOnlyRenewalWarn: "Автопродление включено, но текущая сессия Apple ID не сохранена для перезагрузки Windows. После перезапуска ПК понадобится войти заново.",
    trackCurrent: "Добавить текущее приложение",
    schedulerChecking: "Проверка состояния автопродления…",
    schedulerInactive: "Автопродление неактивно.",
    schedulerOff: "Автопродление выключено.",
    nextCheck: "Следующая проверка",
    checkNow: "Проверить сейчас",
    schedulerError: "Планировщик автопродления сообщает об ошибке. Сбросьте список, чтобы начать заново.",
    resetList: "Сбросить список",
    confirmResetList: "Точно очистить весь список?",
    cancelReset: "Отмена",
    emptyList: "Пока нет приложений. После первой установки нажмите «Добавить текущее приложение», чтобы iReSign сам продлевал его каждые 7 дней.",
    enableApp: "Продлевать",
    profileUntil: "Профиль до",
    expiryUnknown: "срок неизвестен",
    expiryExpired: "истёк",
    expiryLessThanHour: "< 1 ч",
    expiryInHours: hours => `через ${hours} ч`,
    expiryInDays: days => `ещё ${days} дн.`,
    lastRenewed: "Последнее продление",
    neverRenewed: "ещё не выполнялось",
    renewNow: "Продлить сейчас",
    remove: "Убрать",
    outcomeSucceeded: "Успешно",
    outcomeBlocked: "Требуется проверка предыдущей установки на iPhone",
    outcomePending: "Ожидает проверки",
    outcomeFailedFallback: "Ошибка продления",
  },
  footer: "Автопродление работает в фоне, пока iReSign запущен (или свёрнут в системный трей) и iPhone доступен по USB или Wi-Fi. Основа: iloader / isideload, MIT.",
  tfa: {
    title: "Подтверждение Apple",
    modeChoose: "Выберите способ подтверждения входа в Apple Account.",
    modeSms: "Введите шестизначный код из SMS.",
    modeDevice: "Введите шестизначный код, появившийся на вашем iPhone, iPad или Mac.",
    deviceWaitHint: "На экране доверенного устройства Apple нажмите «Разрешить», чтобы увидеть 6 цифр.",
    retryHint: "Предыдущий код или способ не сработал. Попробуйте снова или переключите способ.",
    codeLabel: "Код подтверждения",
    resend: "Отправить повторно",
    verifying: "Проверка…",
    confirm: "Подтвердить",
    smsNumberLabel: "Номер для SMS",
    getSmsCode: "Получить код по SMS",
    sendToDevices: "Отправить код на доверенное устройство",
    cancel: "Отмена",
  },
  status: {
    initial: "Подключите iPhone, выберите файл .ipa и войдите в Apple Account.",
    genericFailure: "Операция не выполнена. Повторите после проверки подключения.",
    initFailed: "Не удалось инициализировать приложение. Перезапустите iReSign.",
    deviceAutoSelected: name => `iPhone «${name}» выбран автоматически.`,
    deviceDetectedSelect: "iPhone обнаружен. Выберите устройство.",
    deviceConnectPrompt: "Подключите iPhone по USB или Wi-Fi и разблокируйте его.",
    checkingStorage: "Проверка защищённого хранилища Windows…",
    storageAvailable: "Защищённое хранилище Windows доступно.",
    storageUnavailable: "Защищённое хранилище Windows по-прежнему недоступно.",
    searchingDevices: "Поиск iPhone…",
    deviceChooseFromList: "Выберите iPhone из списка.",
    checkingDevice: "Проверка iPhone…",
    deviceSelected: "iPhone выбран.",
    choosingIpa: "Выбор и проверка файла .ipa…",
    ipaVerified: "Файл .ipa проверен. Проверьте название приложения перед установкой.",
    ipaCanceled: "Выбор файла отменён.",
    credentialsRequired: "Укажите Apple Account и пароль.",
    loggingIn: "Вход Apple Account…",
    loggedIn: "Вход выполнен. Можно подписать и установить выбранное приложение.",
    loggingOut: "Завершение сессии…",
    loggedOut: "Сессия завершена.",
    forgettingSession: "Удаление сохранённой сессии…",
    sessionForgotten: "Сохранённая сессия удалена.",
    restoringSession: "Восстановление сохранённой сессии…",
    sessionRestored: "Сохранённая сессия восстановлена.",
    resettingHeaders: "Сброс заголовков Anisette…",
    savingHeaders: "Сохранение заголовков Anisette…",
    headersSaved: "Пользовательские заголовки Anisette сохранены.",
    headersReset: "Восстановлены заголовки Anisette по умолчанию.",
    resettingAnisette: "Сброс состояния Anisette…",
    anisetteReset: "Состояние Anisette очищено. При следующем входе машина будет привязана заново.",
    installing: "Подпись и установка… Не отключайте iPhone.",
    installed: "Установка завершена! Если приложение на iPhone не открывается, включите режим разработчика и доверьте профилю.",
    resolvingInstall: "Сохранение решения после ручной проверки…",
    installResolved: "Решение сохранено. Новая установка не запускалась. Для отдельной попытки нажмите «Подписать и установить».",
    savingRenewal: "Сохранение настроек автопродления…",
    renewalSaved: "Настройки автопродления сохранены.",
    enablingAutostart: "Включение автозапуска…",
    disablingAutostart: "Отключение автозапуска…",
    autostartEnabled: "Автозапуск iReSign включён.",
    autostartDisabled: "Автозапуск iReSign выключен.",
    trackingApp: "Добавление приложения в автопродление…",
    appTracked: "Приложение добавлено в автопродление.",
    untrackingApp: "Удаление приложения из автопродления…",
    appUntracked: "Приложение убрано из автопродления.",
    savingAppSetting: "Сохранение настройки приложения…",
    appEnabled: "Автопродление приложения включено.",
    appDisabled: "Автопродление приложения выключено.",
    renewingApp: "Продление выполняется… Не отключайте iPhone.",
    appRenewed: "Продление завершено.",
    checkingRenewals: "Запрос проверки автопродления…",
    renewalsScheduled: "Проверка будет выполнена в ближайшее время.",
    resettingRenewal: "Сброс списка автопродления…",
    renewalReset: "Список автопродления сброшен.",
  },
  renewalErrors: {
    renewal_ipa: "Копия IPA отсутствует или повреждена",
    profile_query: "Не удалось получить срок профиля",
    session_required: "Нужен вход Apple Account",
    not_logged_in: "Нужен вход Apple Account",
    session_expired: "Сессия разработчика Apple истекла",
    session_restore: "Не удалось восстановить сохранённую сессию",
    session_corrupt: "Сохранённая сессия повреждена",
    apple_auth: "Apple отклонила вход (проверьте аккаунт или пароль)",
    account_locked: "Apple заблокировала вход",
    anisette_check: "Локальный или внешний Anisette недоступен",
    anisette_builtin: "Встроенный Anisette недоступен",
    anisette_rejected: "Apple отклонила данные Anisette",
    identity_claim: "Не удалось переключить сессию на Mac-идентичность",
    developer_identity: "Apple отклонила токен разработчика для этой платформы",
    operation: "Сбой операции подписи или сети",
    apple_rate_limit: "Слишком частые попытки входа в Apple Account",
    apple_max_certs: "Достигнут лимит сертификатов Apple (код 7460)",
    apple_app_id_limit: "Достигнут лимит App ID бесплатного аккаунта",
    apple_app_limit: "Достигнут лимит установленных приложений или устройств",
    apple_developer: "Apple отклонила запрос профиля или сертификата",
    developer_timeout: "Apple не ответила на запрос разработчика",
    signing_timeout: "Истекло время ожидания подписи IPA",
    signing: "Не удалось подписать IPA",
    invalid_ipa: "Повреждённый или неподходящий IPA",
    protected_storage: "Защищённое хранилище Windows недоступно",
    device: "iPhone недоступен",
    device_locked: "iPhone заблокирован",
    device_trust: "iPhone не доверяет компьютеру",
    device_absent: "iPhone отключён",
    device_timeout: "iPhone недоступен",
    developer_mode: "Выключен режим разработчика на iPhone",
    app_verification: "iPhone отклонил установку (проверьте лимит 3 приложений)",
    install_unconfirmed: "Нужна проверка установки на iPhone",
    install_timeout_unknown: "Нужна проверка установки на iPhone",
    install_reconciliation_required: "Нужна проверка установки на iPhone",
    install_effect_active: "Установка ещё выполняется",
    operation_journal: "Журнал операции недоступен",
  },
};

const uk: Messages = {
  header: {
    subtitle: "Встановлення й автопродовження додатків на iPhone з Windows",
    languageLabel: "Мова інтерфейсу",
  },
  guide: {
    summary: "Уперше тут? Покрокова памʼятка за 1 хвилину",
    intro: "Безкоштовний сертифікат Apple діє 7 днів (до 3 додатків на безкоштовному акаунті). Автопродовження нижче перепідписує додаток самостійно, поки ПК увімкнений.",
    step1Title: "1. Підключіть iPhone",
    step1Body: "Потрібні кабель USB (або Wi-Fi-синхронізація) та встановлені Apple Devices або iTunes на Windows. На iPhone натисніть «Довіряти».",
    step2Title: "2. Виберіть файл .ipa",
    step2Body: "Вкажіть файл додатка (наприклад, app.ipa) — перед встановленням архів перевіряється.",
    step3Title: "3. Увійдіть в Apple Account",
    step3Body: "Потрібен Apple ID для випуску особистого 7-денного сертифіката. Пароль не зберігається; за бажанням підійде окремий запасний акаунт.",
    step4Title: "4. Увімкніть режим розробника на iPhone",
    step4Body: "Після першого встановлення відкрийте на iPhone Параметри → Основні → VPN і керування пристроєм (довіритися профілю) та Режим розробника.",
  },
  preview: {
    notice: "Це попередній перегляд інтерфейсу. Підключення iPhone і підпис доступні у Windows-додатку.",
    schedulerUnavailable: "Автопродовження недоступне в режимі перегляду.",
  },
  storage: {
    checking: "Перевірка захищеного сховища Windows…",
    available: "Захист Windows активний (токени шифруються системою)",
    unavailable: "Захищене сховище Windows недоступне — вхід вимкнено",
    retry: "Повторити перевірку",
  },
  steps: {
    readyBadge: "Готово",
    stepCompleteAria: "Крок виконано",
  },
  deviceSection: {
    title: "iPhone",
    refresh: "Оновити список",
    hint: "Підключіть iPhone через USB (або Wi-Fi-синхронізацію), розблокуйте екран і підтвердьте довіру компʼютеру.",
    label: "Пристрій",
    placeholder: "Виберіть підключений iPhone",
    emptyTitle: "iPhone не знайдено. Перевірте перед оновленням:",
    emptyTip1: "Екран iPhone розблоковано, на телефоні натиснуто «Довіряти цьому компʼютеру».",
    emptyTip2: "На Windows встановлено додаток Apple Devices (Microsoft Store) або iTunes — без нього драйвер не побачить телефон.",
    emptyTip3: "Кабель передає дані (не лише заряджає); за потреби спробуйте інший USB-порт і натисніть «Оновити список».",
  },
  appSection: {
    title: "Файл додатка (.ipa)",
    choose: "Вибрати .ipa",
    change: "Вибрати інший",
    versionPrefix: "Версія",
    versionUnknown: "не вказано",
    empty: "Вкажіть локальний файл .ipa (наприклад, app.ipa). Спочатку перевіримо архів і відомості про додаток.",
  },
  accountSection: {
    title: "Apple Account (для особистого підпису)",
    signedInBadge: "Вхід виконано",
    restoring: "Відновлення збереженої сесії Apple Account…",
    storedActive: "Сесію збережено в захищеному сховищі Windows; її буде відновлено після перезапуску.",
    sessionOnlyActive: "Сесія діє лише до закриття iReSign.",
    sessionNotSavedWarning: "Щоб автопродовження працювало після перезавантаження ПК без введення пароля, під час наступного входу позначте збереження сесії.",
    signOut: "Вийти",
    inactiveAlert: "Сесія Apple Account не активна. Увійдіть знову або повторіть відновлення.",
    retryRestore: "Відновити сесію",
    forgetStored: "Забути збережену сесію",
    whyNeededNote: "Apple видає 7-денний підпис лише за вашим Apple ID. Пароль надсилається безпосередньо на сервери Apple і ніде не зберігається.",
    anisetteLabel: "Режим Anisette",
    builtinAvailable: "Вбудований — локальний macOS Anisette (рекомендується)",
    builtinUnavailable: "Вбудований — недоступний (не вдалося відкрити папку даних)",
    customOption: "Свій Anisette-сервіс",
    serverUrlLabel: "Адреса сервісу Anisette",
    serverUrlPlaceholder: "https://ваш-сервіс або http://127.0.0.1:6969",
    emailLabel: "Apple Account (пошта)",
    emailPlaceholder: "name@icloud.com",
    passwordLabel: "Пароль",
    showPasswordAria: "Показати пароль",
    hidePasswordAria: "Сховати пароль",
    persistSession: "Запамʼятати сесію у Windows (для автопродовження; пароль не зберігається)",
    builtinHint: "Використовується вбудований локальний модуль Anisette — сторонні сервери не потрібні.",
    customHint: "Свій Anisette-сервіс без HTTPS дозволено лише локально: 127.0.0.1 або localhost.",
    signIn: "Увійти в Apple Account",
    cooldownWait: seconds => `Зачекайте ${seconds} с…`,
    advancedSummary: "Додаткові налаштування Anisette (для досвідчених)",
    customModeTag: " · свій сервіс",
    customClientInfoTag: " · свій Client-Info",
    advancedHeadersHint: "Вбудований режим працює сам для більшості користувачів. Змінюйте режим або Mac-заголовки лише якщо знаєте навіщо (або якщо Apple відхиляє токен розробника).",
    forceCustomHeaders: "Застосовувати ці заголовки також для свого v3-сервісу",
    saveHeaders: "Зберегти заголовки",
    resetDefaults: "Скинути за замовчуванням",
    resetAnisetteHint: "Скидання технічної привʼязки Anisette допомагає, якщо провіжинінг розсинхронізувався або Apple відхиляє токен. Під час наступного входу машину буде привʼязано заново; збережені IPA та автопродовження не видаляються.",
    resetAnisetteButton: "Скинути стан Anisette",
    confirmReset: mode => `Підтвердити скидання (${mode === "builtin" ? "вбудований" : "свій сервіс"})`,
    resetBothModes: "Скинути обидва режими",
    cancel: "Скасувати",
  },
  pending: {
    title: "Перевірте попереднє встановлення",
    blockedSuffix: ". Автоматичний повтор для цього iPhone заблоковано.",
    operation: "Операція",
    deviceDisconnectedHint: "Цей пристрій зараз не підключено — блокування можна зняти й без нього.",
    hint: "Перевірте додаток на цьому iPhone. Якщо встановлення ще триває, дочекайтеся його завершення. Кнопка нижче зберігає ваше рішення дозволити окрему спробу; вона не підтверджує успішне встановлення і не запускає нове.",
    resolveButton: "Перевірив додаток на iPhone — дозволити повтор",
    phaseUnknown: "Результат невідомий",
    phaseSuccessPending: "Звіт про завершення збережено; потрібна перевірка",
    phaseStarted: "Розпочато раніше; результат не підтверджено",
  },
  readiness: {
    deviceDone: name => `iPhone: ${name}`,
    deviceTodo: "1. Підключіть iPhone",
    ipaDone: name => `.ipa: ${name}`,
    ipaTodo: "2. Виберіть .ipa",
    accountDone: email => (email ? `Акаунт: ${email}` : "Акаунт: вхід виконано"),
    accountTodo: "3. Увійдіть в Apple ID",
    missingPrefix: "Перед встановленням залишилося",
    blockedByPending: "Спочатку підтвердьте результат попереднього встановлення в блоці вище.",
    allReady: (appName, deviceName) => `Усе готово: «${appName}» буде підписано та встановлено на «${deviceName}».`,
  },
  installButton: {
    busy: "Виконується… Не відключайте iPhone",
    ready: "Підписати та встановити",
  },
  postInstall: {
    title: "Додаток встановлено! Останній крок на iPhone",
    subtitle: (appName, deviceName) => `«${appName}» перенесено на «${deviceName}». Якщо під час запуску iOS просить дозвіл, виконайте дві дії один раз:`,
    trustTitle: "1. Довіритися сертифікату розробника",
    trustPath: "Параметри iPhone → Основні → VPN і керування пристроєм → ваш Apple ID → Довіряти.",
    devModeTitle: "2. Увімкнути режим розробника (iOS 16+)",
    devModePath: "Параметри iPhone → Конфіденційність і безпека → Режим розробника → Увімк (знадобиться перезавантаження iPhone).",
    trackButton: "Додати в автопродовження раз на 7 днів",
    alreadyTracked: "Додаток уже відстежується для автопродовження.",
    dismiss: "Сховати памʼятку",
  },
  renewalSection: {
    title: "Автопродовження",
    enabled: "Увімкнено",
    disabled: "Вимкнено",
    hint: "Безкоштовний профіль діє 7 днів. iReSign перевіряє термін у фоні (у системному треї після закриття вікна) й перепідписує додаток через USB або Wi-Fi-синхронізацію.",
    renewBeforeLabel: "Продовжувати за",
    hoursUnit: hours => `${hours} год`,
    checkIntervalLabel: "Перевіряти кожні",
    minutesUnit: minutes => `${minutes} хв`,
    autostartLabel: "Запускати iReSign у фоні під час входу у Windows",
    autostartTip: "Рекомендуємо ввімкнути, якщо додаєте додатки до автопродовження — програма запускатиметься згорнутою у трей.",
    sessionOnlyRenewalWarn: "Автопродовження ввімкнено, але поточна сесія Apple ID не збережена для перезавантаження Windows. Після перезапуску ПК знадобиться увійти знову.",
    trackCurrent: "Додати поточний додаток",
    schedulerChecking: "Перевірка стану автопродовження…",
    schedulerInactive: "Автопродовження неактивне.",
    schedulerOff: "Автопродовження вимкнено.",
    nextCheck: "Наступна перевірка",
    checkNow: "Перевірити зараз",
    schedulerError: "Планувальник автопродовження повідомляє про помилку. Скиньте список, щоб почати заново.",
    resetList: "Скинути список",
    confirmResetList: "Точно очистити весь список?",
    cancelReset: "Скасувати",
    emptyList: "Поки що немає додатків. Після першого встановлення натисніть «Додати поточний додаток», щоб iReSign сам продовжував його кожні 7 днів.",
    enableApp: "Продовжувати",
    profileUntil: "Профіль до",
    expiryUnknown: "термін невідомий",
    expiryExpired: "минуло",
    expiryLessThanHour: "< 1 год",
    expiryInHours: hours => `через ${hours} год`,
    expiryInDays: days => `ще ${days} дн.`,
    lastRenewed: "Останнє продовження",
    neverRenewed: "ще не виконувалося",
    renewNow: "Продовжити зараз",
    remove: "Прибрати",
    outcomeSucceeded: "Успішно",
    outcomeBlocked: "Потрібна перевірка попереднього встановлення на iPhone",
    outcomePending: "Очікує перевірки",
    outcomeFailedFallback: "Помилка продовження",
  },
  footer: "Автопродовження працює у фоні, поки iReSign запущено (або згорнуто в системний трей) та iPhone доступний через USB або Wi-Fi. Основа: iloader / isideload, MIT.",
  tfa: {
    title: "Підтвердження Apple",
    modeChoose: "Виберіть спосіб підтвердження входу в Apple Account.",
    modeSms: "Введіть шестизначний код із SMS.",
    modeDevice: "Введіть шестизначний код, що зʼявився на вашому iPhone, iPad або Mac.",
    deviceWaitHint: "На екрані довіреного пристрою Apple натисніть «Дозволити», щоб побачити 6 цифр.",
    retryHint: "Попередній код або спосіб не спрацював. Спробуйте ще раз або змініть спосіб.",
    codeLabel: "Код підтвердження",
    resend: "Надіслати повторно",
    verifying: "Перевірка…",
    confirm: "Підтвердити",
    smsNumberLabel: "Номер для SMS",
    getSmsCode: "Отримати код через SMS",
    sendToDevices: "Надіслати код на довірений пристрій",
    cancel: "Скасувати",
  },
  status: {
    initial: "Підключіть iPhone, виберіть файл .ipa та увійдіть в Apple Account.",
    genericFailure: "Операцію не виконано. Повторіть після перевірки підключення.",
    initFailed: "Не вдалося ініціалізувати додаток. Перезапустіть iReSign.",
    deviceAutoSelected: name => `iPhone «${name}» вибрано автоматично.`,
    deviceDetectedSelect: "iPhone виявлено. Виберіть пристрій.",
    deviceConnectPrompt: "Підключіть iPhone через USB або Wi-Fi та розблокуйте його.",
    checkingStorage: "Перевірка захищеного сховища Windows…",
    storageAvailable: "Захищене сховище Windows доступне.",
    storageUnavailable: "Захищене сховище Windows досі недоступне.",
    searchingDevices: "Пошук iPhone…",
    deviceChooseFromList: "Виберіть iPhone зі списку.",
    checkingDevice: "Перевірка iPhone…",
    deviceSelected: "iPhone вибрано.",
    choosingIpa: "Вибір і перевірка файла .ipa…",
    ipaVerified: "Файл .ipa перевірено. Перевірте назву додатка перед встановленням.",
    ipaCanceled: "Вибір файлу скасовано.",
    credentialsRequired: "Вкажіть Apple Account і пароль.",
    loggingIn: "Вхід Apple Account…",
    loggedIn: "Вхід виконано. Можна підписати й встановити вибраний додаток.",
    loggingOut: "Завершення сесії…",
    loggedOut: "Сесію завершено.",
    forgettingSession: "Видалення збереженої сесії…",
    sessionForgotten: "Збережену сесію видалено.",
    restoringSession: "Відновлення збереженої сесії…",
    sessionRestored: "Збережену сесію відновлено.",
    resettingHeaders: "Скидання заголовків Anisette…",
    savingHeaders: "Збереження заголовків Anisette…",
    headersSaved: "Користувацькі заголовки Anisette збережено.",
    headersReset: "Відновлено заголовки Anisette за замовчуванням.",
    resettingAnisette: "Скидання стану Anisette…",
    anisetteReset: "Стан Anisette очищено. Під час наступного входу машину буде привʼязано заново.",
    installing: "Підпис і встановлення… Не відключайте iPhone.",
    installed: "Встановлення завершено! Якщо додаток на iPhone не відкривається, увімкніть режим розробника й довіртеся профілю.",
    resolvingInstall: "Збереження рішення після ручної перевірки…",
    installResolved: "Рішення збережено. Нове встановлення не запускалося. Для окремої спроби натисніть «Підписати та встановити».",
    savingRenewal: "Збереження налаштувань автопродовження…",
    renewalSaved: "Налаштування автопродовження збережено.",
    enablingAutostart: "Увімкнення автозапуску…",
    disablingAutostart: "Вимкнення автозапуску…",
    autostartEnabled: "Автозапуск iReSign увімкнено.",
    autostartDisabled: "Автозапуск iReSign вимкнено.",
    trackingApp: "Додавання додатка в автопродовження…",
    appTracked: "Додаток додано в автопродовження.",
    untrackingApp: "Видалення додатка з автопродовження…",
    appUntracked: "Додаток прибрано з автопродовження.",
    savingAppSetting: "Збереження налаштування додатка…",
    appEnabled: "Автопродовження додатка увімкнено.",
    appDisabled: "Автопродовження додатка вимкнено.",
    renewingApp: "Виконується продовження… Не відключайте iPhone.",
    appRenewed: "Продовження завершено.",
    checkingRenewals: "Запит перевірки автопродовження…",
    renewalsScheduled: "Перевірку буде виконано найближчим часом.",
    resettingRenewal: "Скидання списку автопродовження…",
    renewalReset: "Список автопродовження скинуто.",
  },
  renewalErrors: {
    renewal_ipa: "Копія IPA відсутня або пошкоджена",
    profile_query: "Не вдалося отримати термін профілю",
    session_required: "Потрібен вхід Apple Account",
    not_logged_in: "Потрібен вхід Apple Account",
    session_expired: "Сесія розробника Apple закінчилася",
    session_restore: "Не вдалося відновити збережену сесію",
    session_corrupt: "Збережена сесія пошкоджена",
    apple_auth: "Apple відхилила вхід (перевірте акаунт або пароль)",
    account_locked: "Apple заблокувала вхід",
    anisette_check: "Локальний або зовнішній Anisette недоступний",
    anisette_builtin: "Вбудований Anisette недоступний",
    anisette_rejected: "Apple відхилила дані Anisette",
    identity_claim: "Не вдалося перемкнути сесію на Mac-ідентичність",
    developer_identity: "Apple відхилила токен розробника для цієї платформи",
    operation: "Збій операції підпису або мережі",
    apple_rate_limit: "Занадто часті спроби входу в Apple Account",
    apple_max_certs: "Досягнуто ліміту сертифікатів Apple (код 7460)",
    apple_app_id_limit: "Досягнуто ліміту App ID безкоштовного акаунта",
    apple_app_limit: "Досягнуто ліміту встановлених додатків або пристроїв",
    apple_developer: "Apple відхилила запит профілю або сертифіката",
    developer_timeout: "Apple не відповіла на запит розробника",
    signing_timeout: "Вичерпано час очікування підпису IPA",
    signing: "Не вдалося підписати IPA",
    invalid_ipa: "Пошкоджений або невідповідний IPA",
    protected_storage: "Захищене сховище Windows недоступне",
    device: "iPhone недоступний",
    device_locked: "iPhone заблоковано",
    device_trust: "iPhone не довіряє компʼютеру",
    device_absent: "iPhone відключено",
    device_timeout: "iPhone недоступний",
    developer_mode: "Вимкнено режим розробника на iPhone",
    app_verification: "iPhone відхилив встановлення (перевірте ліміт 3 додатків)",
    install_unconfirmed: "Потрібна перевірка встановлення на iPhone",
    install_timeout_unknown: "Потрібна перевірка встановлення на iPhone",
    install_reconciliation_required: "Потрібна перевірка встановлення на iPhone",
    install_effect_active: "Встановлення ще триває",
    operation_journal: "Журнал операції недоступний",
  },
};

const en: Messages = {
  header: {
    subtitle: "Sign, install, and auto-renew iPhone apps from Windows",
    languageLabel: "Interface language",
  },
  guide: {
    summary: "First time here? 1-minute quick guide",
    intro: "A free Apple certificate lasts 7 days (up to 3 installed apps on a free account). Auto-renewal below re-signs the app automatically while your PC is on.",
    step1Title: "1. Connect your iPhone",
    step1Body: "Requires a USB cable (or Wi-Fi sync) and Apple Devices or iTunes installed on Windows. Tap Trust on your iPhone.",
    step2Title: "2. Pick an .ipa file",
    step2Body: "Select the local app package (for example, app.ipa) — it is verified before signing.",
    step3Title: "3. Sign in with Apple Account",
    step3Body: "Apple requires an Apple ID to issue a personal 7-day certificate. Your password is never stored; a secondary Apple ID also works.",
    step4Title: "4. Enable Developer Mode on iPhone",
    step4Body: "After your first install, open iPhone Settings → General → VPN & Device Management (Trust) and Developer Mode.",
  },
  preview: {
    notice: "This is a UI preview. iPhone connection and signing require the Windows desktop app.",
    schedulerUnavailable: "Auto-renewal is unavailable in preview mode.",
  },
  storage: {
    checking: "Checking Windows Protected Storage…",
    available: "Windows encryption active (session tokens stay protected)",
    unavailable: "Windows Protected Storage unavailable — sign-in disabled",
    retry: "Retry check",
  },
  steps: {
    readyBadge: "Ready",
    stepCompleteAria: "Step complete",
  },
  deviceSection: {
    title: "iPhone",
    refresh: "Refresh list",
    hint: "Connect via USB (or Wi-Fi sync), unlock your iPhone, and tap Trust This Computer.",
    label: "Device",
    placeholder: "Select a connected iPhone",
    emptyTitle: "No iPhone detected. Check before refreshing:",
    emptyTip1: "Your iPhone is unlocked and you tapped Trust This Computer on its screen.",
    emptyTip2: "Apple Devices (from Microsoft Store) or iTunes is installed on Windows so the Apple USB driver is available.",
    emptyTip3: "The cable supports data (not charge-only); try another USB port and click Refresh list.",
  },
  appSection: {
    title: "App package (.ipa)",
    choose: "Choose .ipa",
    change: "Choose another",
    versionPrefix: "Version",
    versionUnknown: "unspecified",
    empty: "Pick a local .ipa file (for example, app.ipa). Its archive and metadata will be verified first.",
  },
  accountSection: {
    title: "Apple Account (for personal signing)",
    signedInBadge: "Signed in",
    restoring: "Restoring saved Apple Account session…",
    storedActive: "Session is saved in Windows Protected Storage and will restore automatically after restart.",
    sessionOnlyActive: "Session is valid until you close iReSign.",
    sessionNotSavedWarning: "To allow auto-renewal after a Windows reboot without entering your password again, check Save session on your next sign-in.",
    signOut: "Sign out",
    inactiveAlert: "Apple Account session is inactive. Sign in again or retry restoring.",
    retryRestore: "Restore session",
    forgetStored: "Forget saved session",
    whyNeededNote: "Apple issues 7-day personal certificates only via your Apple ID. Your password is sent directly to Apple and never saved.",
    anisetteLabel: "Anisette mode",
    builtinAvailable: "Built-in — local macOS Anisette (recommended)",
    builtinUnavailable: "Built-in — unavailable (failed to open data directory)",
    customOption: "Custom Anisette server",
    serverUrlLabel: "Anisette server URL",
    serverUrlPlaceholder: "https://your-server or http://127.0.0.1:6969",
    emailLabel: "Apple Account (email)",
    emailPlaceholder: "name@icloud.com",
    passwordLabel: "Password",
    showPasswordAria: "Show password",
    hidePasswordAria: "Hide password",
    persistSession: "Save session in Windows (for auto-renewal; password is never stored)",
    builtinHint: "Uses the built-in local Anisette module — no third-party servers required.",
    customHint: "Plain HTTP custom Anisette servers are allowed on loopback only (127.0.0.1 or localhost).",
    signIn: "Sign in to Apple Account",
    cooldownWait: seconds => `Wait ${seconds}s…`,
    advancedSummary: "Advanced Anisette settings",
    customModeTag: " · custom server",
    customClientInfoTag: " · custom Client-Info",
    advancedHeadersHint: "Built-in mode works automatically for most users. Only adjust the server or Mac headers if needed or when Apple rejects the developer token.",
    forceCustomHeaders: "Also apply these headers to custom v3 server",
    saveHeaders: "Save headers",
    resetDefaults: "Reset to defaults",
    resetAnisetteHint: "Resetting Anisette provisioning state helps if provisioning gets out of sync or Apple rejects the token. This PC will re-provision on the next sign-in; saved IPAs and your auto-renewal list are kept.",
    resetAnisetteButton: "Reset Anisette state",
    confirmReset: mode => `Confirm reset (${mode === "builtin" ? "built-in" : "custom server"})`,
    resetBothModes: "Reset both modes",
    cancel: "Cancel",
  },
  pending: {
    title: "Verify previous installation",
    blockedSuffix: ". Automatic retry is blocked for this iPhone.",
    operation: "Operation",
    deviceDisconnectedHint: "This device is not connected right now — you can still clear the lock without it.",
    hint: "Check the app on this iPhone. If installation is still in progress, wait for it to finish. The button below only records your decision to allow a manual retry; it does not confirm success or start a new install.",
    resolveButton: "Checked on iPhone — allow retry",
    phaseUnknown: "Outcome unknown",
    phaseSuccessPending: "Completion receipt saved; verification needed",
    phaseStarted: "Started earlier; outcome unconfirmed",
  },
  readiness: {
    deviceDone: name => `iPhone: ${name}`,
    deviceTodo: "1. Connect iPhone",
    ipaDone: name => `.ipa: ${name}`,
    ipaTodo: "2. Choose .ipa",
    accountDone: email => (email ? `Account: ${email}` : "Account: signed in"),
    accountTodo: "3. Sign in to Apple ID",
    missingPrefix: "Still needed before install",
    blockedByPending: "First confirm the previous install verification block above.",
    allReady: (appName, deviceName) => `Ready to install: "${appName}" will be signed and installed on "${deviceName}".`,
  },
  installButton: {
    busy: "Working… Do not disconnect iPhone",
    ready: "Sign and install",
  },
  postInstall: {
    title: "Installed! One last step on your iPhone",
    subtitle: (appName, deviceName) => `"${appName}" was sent to "${deviceName}". If iOS asks for permission when opening the app, do this once:`,
    trustTitle: "1. Trust your developer certificate",
    trustPath: "iPhone Settings → General → VPN & Device Management → your Apple ID → Trust.",
    devModeTitle: "2. Enable Developer Mode (iOS 16+)",
    devModePath: "iPhone Settings → Privacy & Security → Developer Mode → On (your iPhone will restart).",
    trackButton: "Add to 7-day auto-renewal",
    alreadyTracked: "This app is already tracked for auto-renewal.",
    dismiss: "Hide guide",
  },
  renewalSection: {
    title: "Auto-renewal",
    enabled: "Enabled",
    disabled: "Disabled",
    hint: "Free Apple profiles last 7 days. iReSign checks expiration in the background (from the system tray when closed) and re-signs over USB or Wi-Fi sync.",
    renewBeforeLabel: "Renew before",
    hoursUnit: hours => `${hours} h`,
    checkIntervalLabel: "Check every",
    minutesUnit: minutes => `${minutes} min`,
    autostartLabel: "Launch iReSign in background at Windows sign-in",
    autostartTip: "Recommended when using auto-renewal — starts minimized in the system tray.",
    sessionOnlyRenewalWarn: "Auto-renewal is on, but your Apple ID session is not saved across Windows restarts. You will need to sign in again after rebooting.",
    trackCurrent: "Add current app",
    schedulerChecking: "Checking auto-renewal status…",
    schedulerInactive: "Auto-renewal is inactive.",
    schedulerOff: "Auto-renewal is disabled.",
    nextCheck: "Next check",
    checkNow: "Check now",
    schedulerError: "The auto-renewal scheduler reported an error. Reset the list to start fresh.",
    resetList: "Reset list",
    confirmResetList: "Clear all tracked apps?",
    cancelReset: "Cancel",
    emptyList: "No tracked apps yet. After your first install, click \"Add current app\" so iReSign renews it automatically every 7 days.",
    enableApp: "Renew",
    profileUntil: "Profile expires",
    expiryUnknown: "unknown",
    expiryExpired: "expired",
    expiryLessThanHour: "< 1 h left",
    expiryInHours: hours => `${hours} h left`,
    expiryInDays: days => `${days} d left`,
    lastRenewed: "Last renewed",
    neverRenewed: "not yet",
    renewNow: "Renew now",
    remove: "Remove",
    outcomeSucceeded: "Succeeded",
    outcomeBlocked: "Needs verification of previous iPhone install",
    outcomePending: "Pending check",
    outcomeFailedFallback: "Renewal error",
  },
  footer: "Auto-renewal runs in the background while iReSign is running (or minimized to the system tray) and your iPhone is reachable via USB or Wi-Fi. Based on iloader / isideload, MIT.",
  tfa: {
    title: "Apple Verification",
    modeChoose: "Choose how to verify your Apple Account sign-in.",
    modeSms: "Enter the 6-digit code from SMS.",
    modeDevice: "Enter the 6-digit code shown on your iPhone, iPad, or Mac.",
    deviceWaitHint: "Tap Allow on your trusted Apple device to view the 6-digit code.",
    retryHint: "The previous code or method did not work. Try again or switch methods.",
    codeLabel: "Verification code",
    resend: "Resend code",
    verifying: "Verifying…",
    confirm: "Verify",
    smsNumberLabel: "SMS phone number",
    getSmsCode: "Get code via SMS",
    sendToDevices: "Send code to trusted device",
    cancel: "Cancel",
  },
  status: {
    initial: "Connect your iPhone, pick an .ipa file, and sign in with your Apple Account.",
    genericFailure: "Operation failed. Check the connection and try again.",
    initFailed: "Failed to initialize the application. Restart iReSign.",
    deviceAutoSelected: name => `iPhone "${name}" selected automatically.`,
    deviceDetectedSelect: "iPhone detected. Select a device.",
    deviceConnectPrompt: "Connect your iPhone via USB or Wi-Fi and unlock it.",
    checkingStorage: "Checking Windows Protected Storage…",
    storageAvailable: "Windows Protected Storage is available.",
    storageUnavailable: "Windows Protected Storage is still unavailable.",
    searchingDevices: "Searching for iPhones…",
    deviceChooseFromList: "Select an iPhone from the list.",
    checkingDevice: "Checking iPhone…",
    deviceSelected: "iPhone selected.",
    choosingIpa: "Choosing and verifying .ipa file…",
    ipaVerified: ".ipa verified. Review the app details before installing.",
    ipaCanceled: "File selection canceled.",
    credentialsRequired: "Enter both Apple Account and password.",
    loggingIn: "Signing in to Apple Account…",
    loggedIn: "Signed in. Ready to sign and install the selected app.",
    loggingOut: "Signing out…",
    loggedOut: "Signed out.",
    forgettingSession: "Removing saved session…",
    sessionForgotten: "Saved session removed.",
    restoringSession: "Restoring saved session…",
    sessionRestored: "Saved session restored.",
    resettingHeaders: "Resetting Anisette headers…",
    savingHeaders: "Saving Anisette headers…",
    headersSaved: "Custom Anisette headers saved.",
    headersReset: "Default Anisette headers restored.",
    resettingAnisette: "Resetting Anisette state…",
    anisetteReset: "Anisette state cleared. This PC will re-provision on the next sign-in.",
    installing: "Signing and installing… Do not disconnect your iPhone.",
    installed: "Installation complete! If the app does not open on iPhone, enable Developer Mode and trust the profile.",
    resolvingInstall: "Saving manual verification decision…",
    installResolved: "Decision saved. No new install was started. Click \"Sign and install\" to try again.",
    savingRenewal: "Saving auto-renewal settings…",
    renewalSaved: "Auto-renewal settings saved.",
    enablingAutostart: "Enabling auto-start…",
    disablingAutostart: "Disabling auto-start…",
    autostartEnabled: "iReSign auto-start enabled.",
    autostartDisabled: "iReSign auto-start disabled.",
    trackingApp: "Adding app to auto-renewal…",
    appTracked: "App added to auto-renewal.",
    untrackingApp: "Removing app from auto-renewal…",
    appUntracked: "App removed from auto-renewal.",
    savingAppSetting: "Saving app setting…",
    appEnabled: "App auto-renewal enabled.",
    appDisabled: "App auto-renewal disabled.",
    renewingApp: "Renewing app… Do not disconnect your iPhone.",
    appRenewed: "Renewal complete.",
    checkingRenewals: "Requesting auto-renewal check…",
    renewalsScheduled: "Renewal check will run shortly.",
    resettingRenewal: "Resetting auto-renewal list…",
    renewalReset: "Auto-renewal list reset.",
  },
  renewalErrors: {
    renewal_ipa: "Saved IPA copy is missing or corrupted",
    profile_query: "Failed to read provisioning profile expiration",
    session_required: "Apple Account sign-in required",
    not_logged_in: "Apple Account sign-in required",
    session_expired: "Apple developer session expired",
    session_restore: "Failed to restore saved session",
    session_corrupt: "Saved session is corrupted",
    apple_auth: "Apple rejected sign-in (check Apple Account or password)",
    account_locked: "Apple locked sign-in",
    anisette_check: "Local or custom Anisette server is unreachable",
    anisette_builtin: "Built-in Anisette is unavailable",
    anisette_rejected: "Apple rejected Anisette data",
    identity_claim: "Failed to switch session to Mac identity",
    developer_identity: "Apple rejected developer token for this platform",
    operation: "Signing or network operation failed",
    apple_rate_limit: "Too many Apple Account sign-in attempts",
    apple_max_certs: "Apple certificate limit reached (code 7460)",
    apple_app_id_limit: "Free account App ID limit reached",
    apple_app_limit: "Installed app or device limit reached",
    apple_developer: "Apple rejected profile or certificate request",
    developer_timeout: "Apple developer request timed out",
    signing_timeout: "IPA signing timed out",
    signing: "Failed to sign IPA",
    invalid_ipa: "Corrupted or incompatible IPA",
    protected_storage: "Windows Protected Storage is unavailable",
    device: "iPhone is unavailable",
    device_locked: "iPhone is locked",
    device_trust: "iPhone does not trust this computer",
    device_absent: "iPhone is disconnected",
    device_timeout: "iPhone is unavailable",
    developer_mode: "Developer Mode is disabled on iPhone",
    app_verification: "iPhone rejected installation (check 3-app limit)",
    install_unconfirmed: "iPhone installation needs verification",
    install_timeout_unknown: "iPhone installation needs verification",
    install_reconciliation_required: "iPhone installation needs verification",
    install_effect_active: "Installation is still in progress",
    operation_journal: "Operation journal is unavailable",
  },
};

export const TRANSLATIONS: Record<Lang, Messages> = { ru, uk, en };
