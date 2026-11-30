(() => {
  const STORAGE_KEY = "iresign.site.lang";

  function normalizeLocale(tag) {
    if (!tag || typeof tag !== "string") return null;
    const primary = tag.trim().split(/[-_.@]/)[0].toLowerCase();
    if (!primary) return null;
    if (primary === "uk" || primary === "ukr") return "uk";
    if (primary === "ru" || primary === "rus") return "ru";
    return "en";
  }

  function detectLang() {
    try {
      const saved = window.localStorage.getItem(STORAGE_KEY);
      if (saved === "ru" || saved === "uk" || saved === "en") return saved;
    } catch { /* ignore storage restrictions */ }
    const langs = navigator.languages && navigator.languages.length ? navigator.languages : [navigator.language];
    for (const tag of langs) {
      const resolved = normalizeLocale(tag);
      if (resolved) return resolved;
    }
    return "en";
  }

  const I18N = {
    ru: {
      homeTitle: "iReSign — подпись и автопродление IPA для iPhone с Windows",
      homeDesc: "Бесплатная утилита с открытым исходным кодом для Windows 10/11: подпись и 7-дневное автопродление IPA-приложений на iPhone с локальным macOS Anisette.",
      privacyPageTitle: "Политика конфиденциальности — iReSign",
      privacyPageDesc: "Как iReSign обрабатывает файлы IPA, учётную запись Apple, локальные кэши и системное хранилище Windows Credential Manager.",
      navDownload: "Скачать",
      navHow: "Как запустить",
      navFaq: "Вопросы",
      navPrivacy: "Приватность",
      heroTitle: "Подписывайте и продлевайте .ipa на iPhone с Windows",
      heroLead: "Независимая утилита с открытым исходным кодом: эмулирует macOS CoreADI локально на вашем ПК без установки iCloud и сторонних Anisette-серверов, а затем сама продлевает бесплатный 7-дневный сертификат.",
      heroCtaStore: "Установить из Microsoft Store",
      heroCtaAll: "Setup .exe, портативный и SHA-256",
      factWin: "Windows 10 / 11 x64",
      factLang: "RU · УКР · EN",
      factMit: "MIT Open Source",
      factStore: "Доступно в Microsoft Store",
      specTitle: "Как устроена подпись внутри",
      stageTab1: "1. Локальный Anisette",
      stageTab2: "2. Пароль и 2FA",
      stageTab3: "3. Продление (7 дн.)",
      stages: {
        anisette: {
          k1: "Модуль провижининга", v1: "macOS CoreADI 4.19 (icicle-vm)",
          k2: "Сетевой адресат", v2: "gsa.apple.com",
          k3: "Чужие серверы Anisette", v3: "Не используются",
          note: "При первом запуске скачивается только 3,47 МБ из CDN Apple с проверкой двух SHA-256 и кэшируется локально. Установка iCloud не нужна.",
        },
        auth: {
          k1: "Пароль и код 2FA", v1: "Только в памяти (очищаются сразу)",
          k2: "Опциональная сессия", v2: "Windows Credential Manager (dev.iresign.desktop.v1)",
          k3: "Режим WebView", v3: "Приватный (без автозаполнения)",
          note: "Пароль не сохраняется на диск. Техническая сессия записывается в системное хранилище Windows только если вы сами поставили галочку для автопродления.",
        },
        renew: {
          k1: "Интервал проверки", v1: "Порог 48 ч до истечения (настраивается)",
          k2: "Подключение iPhone", v2: "USB или Wi-Fi-синхронизация",
          k3: "Проверка целостности", v3: "Сверка SHA-256 файла .ipa",
          note: "Пока iReSign запущен (или свёрнут в системный трей), профиль переподписывается заранее. При неясном статусе установки срабатывает защита от слепого повтора.",
        },
      },
      dlTitle: "Скачать iReSign v0.1.0",
      dlLead: "Три способа установки под Windows 10/11 (x64): официальный пакет в Microsoft Store, классический установщик NSIS или переносимый .exe с GitHub.",
      storeTitle: "Microsoft Store",
      storeSub: "Store ID: 9NNP62G8MCJC · MSIX · EN / RU / UK",
      storeDesc: "Подписанный Microsoft Store пакет без предупреждений SmartScreen, автоматические обновления, изолированные данные приложения и встроенный системный автозапуск StartupTask.",
      setupTitle: "Установщик Windows (NSIS)",
      setupSub: "iReSign_0.1.0_x64-setup.exe · 7.45 MiB · EN / RU / UK",
      recommendedPill: "Рекомендуется",
      setupList: [
        "Устанавливает программу в стандартный профиль Windows с поддержкой EN, RU и UK языков мастера.",
        "Содержит встроенный локальный модуль CoreADI и автопродление через системный трей.",
        "Собран напрямую из открытого исходного кода репозитория smmisha/iReSign.",
      ],
      setupBtn: "Скачать Setup .exe",
      storeBtn: "Открыть в Microsoft Store",
      portableTitle: "Переносимый EXE",
      portableSub: "iReSign.exe · 32.19 MiB · один файл",
      portableList: [
        "Работает сразу без инсталлятора из любой папки.",
        "Если создать рядом папку data, вся база продления и кэш CoreADI хранятся портативно.",
        "Полный набор диагностических CLI-флагов (--diagnostics, --renew-now).",
      ],
      portableBtn: "Скачать iReSign.exe",
      allReleasesBtn: "Релиз на GitHub",
      copyHash: "Копировать SHA-256",
      copiedHash: "Скопировано",
      smartTitle: "Предупреждение Windows SmartScreen для сборок с GitHub",
      smartBody: "Для прямых .exe-сборок с GitHub без коммерческого сертификата защитник SmartScreen может показать «Неизвестный издатель» — сверяйте SHA-256 выше. Версия в Microsoft Store подписана сертификатом Store и ставится без этого окна.",
      howTitle: "От первого запуска до автопродления",
      howLead: "Подготовить Windows и iPhone нужно один раз. Дальше программа сама следит за сроком подписи в системном трее.",
      step1Tag: "Шаг 01",
      step1Title: "Драйвер Apple USB и подключение iPhone",
      step1Body: "Установите Apple Devices (из Microsoft Store) или iTunes на Windows, чтобы система увидела телефон. Подключите iPhone кабелем с передачей данных, разблокируйте и нажмите «Доверять этому компьютеру».",
      step2Tag: "Шаг 02",
      step2Title: "Файл .ipa и вход в Apple Account",
      step2Body: "Выберите локальный .ipa и войдите в Apple ID (можно использовать отдельный запасной аккаунт). Пароль не сохраняется; сессию для автопродления можно отдельно сохранить в защищённом хранилище Windows.",
      step3Tag: "Шаг 03",
      step3Title: "Доверие сертификату и режим разработчика на iOS",
      step3Body: "После первой установки откройте на iPhone Настройки → Основные → VPN и управление устройством (нажать «Доверять») и Настройки → Конфиденциальность и безопасность → Режим разработчика (на iOS 16+).",
      step4Tag: "Шаг 04",
      step4Title: "Автоматическое продление раз в 7 дней",
      step4Body: "Нажмите «Добавить в автопродление» сразу после установки. Пока ПК включён (окно можно свернуть в трей) и iPhone доступен по USB или Wi-Fi-синхронизации, сертификат обновляется заранее за 48 часов до истечения.",
      privBoxTitle: "Контроль данных и секретов",
      privBoxList: [
        "Пароль и одноразовый код 2FA живут только в оперативной памяти и отправляются напрямую Apple.",
        "Техническая сессия (по отдельному выбору) хранится только в Windows Credential Manager (dev.iresign.desktop.v1) без текстовых резервных копий.",
        "Выбранный .ipa перед каждой подписью и продлением сверяется по SHA-256 с одобренной копией.",
      ],
      limitsBoxTitle: "Честные ограничения платформы",
      limitsBoxList: [
        "Бесплатный сертификат Apple действует 7 дней и допускает до 3 одновременно установленных sideload-приложений.",
        "Автопродление срабатывает, пока компьютер включён, iReSign запущен (в том числе в трее), а iPhone доступен по USB или Wi-Fi.",
        "Неподтверждённый результат установки блокирует слепой повтор до ручной проверки на экране iPhone.",
      ],
      faqTitle: "Частые вопросы",
      faqLead: "Коротко о безопасности, совместимости и отличиях от альтернатив.",
      faq1Q: "Безопасно ли вводить свой Apple Account в iReSign?",
      faq1A: "Apple требует личный Apple ID для выдачи бесплатного 7-дневного сертификата разработчика. iReSign не имеет сервера разработчика, не сохраняет пароль и передаёт данные только на официальные адреса Apple (gsa.apple.com). При желании можно завести отдельный запасной Apple Account специально для подписи.",
      faq2Q: "Зачем нужен встроенный Anisette, и при чём здесь iCloud?",
      faq2A: "Для авторизации Apple проверяет заголовки Anisette. Чтобы не зависеть от чужих публичных серверов и не требовать установки iCloud на Windows, iReSign локально исполняет macOS CoreADI внутри встроенного эмулятора icicle-vm (x86_64). Внешний сервер по-прежнему можно указать вручную в «Дополнительных настройках Anisette».",
      faq3Q: "Можно ли продлевать приложения без кабеля по Wi-Fi?",
      faq3A: "Да. Первый раз удобнее подключить iPhone кабелем и включить Wi-Fi-синхронизацию в iTunes / Apple Devices. После этого iReSign сможет видеть iPhone и переподписывать отслеживаемые приложения в фоновом режиме, когда оба устройства в одной домашней Wi-Fi сети.",
      faq4Q: "Где прочитать полную политику конфиденциальности?",
      faq4A: "Подробный разбор всех сетевых запросов, файлов на диске и записей Windows Credential Manager опубликован на отдельной странице политики конфиденциальности (доступна на русском, украинском и английском).",
      faq4Link: "Открыть политику конфиденциальности →",
      footerCopy: "iReSign · Открытый проект под лицензией MIT (на основе iloader / isideload).",
      footerReleases: "Релизы",
      footerHome: "Главная",
      backHome: "← На главную iReSign",
      privacyTitle: "Политика конфиденциальности iReSign",
      privacyMeta: "Актуально на 29 ноября 2026 г. · Версия 0.1.0 · Идентификатор dev.iresign.desktop",
      p1Title: "1. Отсутствие серверов издателя и телеметрии",
      p1Body: "iReSign — локальное приложение для Windows без аналитики, рекламных идентификаторов, автообновлений и бэкенда разработчика. Программа не загружает ваши IPA-файлы, списки приложений или данные устройств на сторонние серверы.",
      p2Title: "2. Учётные данные Apple и хранилище Windows",
      p2List: [
        "Пароль Apple Account и одноразовый код 2FA используются только в оперативной памяти для авторизации у Apple; поле пароля очищается при отправке, пароль никогда не записывается на диск.",
        "Только если вы сами отметили «Запомнить сессию в Windows», техническая сессия (SPD, adsid, email и режим Anisette) сохраняется в Windows Credential Manager в пространстве dev.iresign.desktop.v1. Открытых резервных файлов нет.",
        "WebView работает в приватном режиме (incognito: true), сохранение паролей в формах отключено. Вы в любой момент можете завершить сессию или нажать «Забыть сохранённую сессию».",
      ],
      p3Title: "3. Как работает встроенный Anisette и куда идут запросы",
      p3List: [
        "При первом включении встроенного режима (macadi.rs) программа загружает с официального CDN Apple (secure-appldnld.apple.com) только 3,47 МБ из образа iTunes12.8.3.dmg с библиотекой CoreADI 4.19 (x86_64), сверяет два SHA-256 и кэширует библиотеку локально.",
        "При входе, провижининге и получении сертификатов запросы отправляются напрямую на серверы Apple (gsa.apple.com).",
        "Если вы сами ввели адрес своего внешнего v3 Anisette-сервиса, удалённые адреса допускаются только по HTTPS; пароль Apple Account на Anisette-сервер не передаётся.",
      ],
      p4Title: "4. Локальные файлы приложения",
      p4List: [
        "В %LOCALAPPDATA%\\dev.iresign.desktop\\ (или в папке data\\ рядом с переносимым .exe) хранятся только список автопродления (renewal.json), одобренные копии .ipa, язык интерфейса (language.json), журнал статусов установки и кэш CoreADI.",
        "Опция «Запускать iReSign в фоне при входе в Windows» управляет только записью iReSign в HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run (в обычной сборке) или задачей StartupTask (в версии из Microsoft Store) и отключается при снятии флага.",
      ],
      p5Title: "5. Удаление данных и контакты",
      p5Body: "Для полного удаления локальных данных выйдите из сессии (или удалите записи dev.iresign.desktop.v1 в Диспетчере учётных данных Windows) и удалите папку %LOCALAPPDATA%\\dev.iresign.desktop\\. Вопросы и отчёты об ошибках принимаются через GitHub Issues: https://github.com/smmisha/iReSign/issues.",
    },
    uk: {
      homeTitle: "iReSign — підпис і автопродовження IPA для iPhone з Windows",
      homeDesc: "Безкоштовна утиліта з відкритим кодом для Windows 10/11: підпис і 7-денне автопродовження IPA-додатків на iPhone з локальним macOS Anisette.",
      privacyPageTitle: "Політика конфіденційності — iReSign",
      privacyPageDesc: "Як iReSign обробляє файли IPA, обліковий запис Apple, локальні кеші та системне сховище Windows Credential Manager.",
      navDownload: "Завантажити",
      navHow: "Як запустити",
      navFaq: "Питання",
      navPrivacy: "Приватність",
      heroTitle: "Підписуйте й продовжуйте .ipa на iPhone з Windows",
      heroLead: "Незалежна утиліта з відкритим вихідним кодом: емулює macOS CoreADI локально на вашому ПК без встановлення iCloud і сторонніх Anisette-серверів, а далі сама продовжує безкоштовний 7-денний сертифікат.",
      heroCtaStore: "Встановити з Microsoft Store",
      heroCtaAll: "Setup .exe, портативний і SHA-256",
      factWin: "Windows 10 / 11 x64",
      factLang: "RU · УКР · EN",
      factMit: "MIT Open Source",
      factStore: "Доступно в Microsoft Store",
      specTitle: "Як працює підпис усередині",
      stageTab1: "1. Локальний Anisette",
      stageTab2: "2. Пароль і 2FA",
      stageTab3: "3. Продовження (7 дн.)",
      stages: {
        anisette: {
          k1: "Модуль провіжинінгу", v1: "macOS CoreADI 4.19 (icicle-vm)",
          k2: "Мережевий адресат", v2: "gsa.apple.com",
          k3: "Сторонні сервери Anisette", v3: "Не використовуються",
          note: "Під час першого запуску завантажується лише 3,47 МБ із CDN Apple з перевіркою двох SHA-256 і кешується локально. Встановлення iCloud не потрібне.",
        },
        auth: {
          k1: "Пароль і код 2FA", v1: "Лише в оперативній памʼяті",
          k2: "Опціональна сесія", v2: "Windows Credential Manager (dev.iresign.desktop.v1)",
          k3: "Режим WebView", v3: "Приватний (без автозаповнення)",
          note: "Пароль не зберігається на диск. Технічна сесія записується в системне сховище Windows, лише якщо ви самі позначили збереження для автопродовження.",
        },
        renew: {
          k1: "Інтервал перевірки", v1: "Поріг 48 год до завершення (налаштовується)",
          k2: "Підключення iPhone", v2: "USB або Wi-Fi-синхронізація",
          k3: "Перевірка цілісності", v3: "Звірка SHA-256 файла .ipa",
          note: "Поки iReSign запущено (або згорнуто в системний трей), профіль перепідписується заздалегідь. За неясного статусу встановлення спрацьовує блокування сліпого повтору.",
        },
      },
      dlTitle: "Завантажити iReSign v0.1.0",
      dlLead: "Три способи встановлення для Windows 10/11 (x64): офіційний пакет у Microsoft Store, класичний інсталятор NSIS або портативний .exe з GitHub.",
      storeTitle: "Microsoft Store",
      storeSub: "Store ID: 9NNP62G8MCJC · MSIX · EN / RU / UK",
      storeDesc: "Підписаний Microsoft Store пакет без попереджень SmartScreen, автоматичні оновлення, ізольовані дані програми та системний автозапуск StartupTask.",
      setupTitle: "Інсталятор Windows (NSIS)",
      setupSub: "iReSign_0.1.0_x64-setup.exe · 7.45 MiB · EN / RU / UK",
      recommendedPill: "Рекомендовано",
      setupList: [
        "Встановлює програму у стандартний профіль Windows із підтримкою EN, RU та UK мов майстра.",
        "Містить вбудований локальний модуль CoreADI та автопродовження через системний трей.",
        "Зібрано безпосередньо з відкритого вихідного коду репозиторію smmisha/iReSign.",
      ],
      setupBtn: "Завантажити Setup .exe",
      storeBtn: "Відкрити в Microsoft Store",
      portableTitle: "Портативний EXE",
      portableSub: "iReSign.exe · 32.19 MiB · один файл",
      portableList: [
        "Працює одразу без інсталятора з будь-якої папки.",
        "Якщо створити поруч папку data, уся база продовження й кеш CoreADI зберігаються портативно.",
        "Повний набір діагностичних CLI-прапорів (--diagnostics, --renew-now).",
      ],
      portableBtn: "Завантажити iReSign.exe",
      allReleasesBtn: "Реліз на GitHub",
      copyHash: "Копіювати SHA-256",
      copiedHash: "Скопійовано",
      smartTitle: "Попередження Windows SmartScreen для збірок із GitHub",
      smartBody: "Для прямих .exe-збірок із GitHub без комерційного сертифіката захисник SmartScreen може показати «Невідомий видавець» — звіряйте SHA-256 вище. Версія в Microsoft Store підписана сертифікатом Store і встановлюється без цього вікна.",
      howTitle: "Від першого запуску до автопродовження",
      howLead: "Підготувати Windows та iPhone потрібно один раз. Далі програма сама стежить за терміном підпису в системному треї.",
      step1Tag: "Крок 01",
      step1Title: "Драйвер Apple USB і підключення iPhone",
      step1Body: "Встановіть Apple Devices (з Microsoft Store) або iTunes на Windows, щоб система побачила телефон. Підключіть iPhone кабелем із передачею даних, розблокуйте й натисніть «Довіряти цьому компʼютеру».",
      step2Tag: "Крок 02",
      step2Title: "Файл .ipa і вхід в Apple Account",
      step2Body: "Виберіть локальний .ipa та увійдіть в Apple ID (можна використати окремий запасний акаунт). Пароль не зберігається; сесію для автопродовження можна окремо зберегти в захищеному сховищі Windows.",
      step3Tag: "Крок 03",
      step3Title: "Довіра сертифікату та режим розробника на iOS",
      step3Body: "Після першого встановлення відкрийте на iPhone Параметри → Основні → VPN і керування пристроєм (натиснути «Довіряти») та Параметри → Конфіденційність і безпека → Режим розробника (на iOS 16+).",
      step4Tag: "Крок 04",
      step4Title: "Автоматичне продовження раз на 7 днів",
      step4Body: "Натисніть «Додати в автопродовження» одразу після встановлення. Поки ПК увімкнено (вікно можна згорнути у трей) та iPhone доступний через USB або Wi-Fi-синхронізацію, сертифікат оновлюється заздалегідь за 48 годин до завершення.",
      privBoxTitle: "Контроль даних і секретів",
      privBoxList: [
        "Пароль і одноразовий код 2FA живуть лише в оперативній памʼяті та надсилаються безпосередньо Apple.",
        "Технічна сесія (за окремим вибором) зберігається лише у Windows Credential Manager (dev.iresign.desktop.v1) без текстових резервних копій.",
        "Вибраний .ipa перед кожним підписом і продовженням звіряється за SHA-256 зі схваленою копією.",
      ],
      limitsBoxTitle: "Чесні обмеження платформи",
      limitsBoxList: [
        "Безкоштовний сертифікат Apple діє 7 днів і дозволяє до 3 одночасно встановлених sideload-додатків.",
        "Автопродовження спрацьовує, поки компʼютер увімкнений, iReSign запущено (зокрема у треї), а iPhone доступний через USB або Wi-Fi.",
        "Непідтверджений результат встановлення блокує сліпий повтор до ручної перевірки на екрані iPhone.",
      ],
      faqTitle: "Часті запитання",
      faqLead: "Коротко про безпеку, сумісність і відмінності від альтернатив.",
      faq1Q: "Чи безпечно вводити свій Apple Account в iReSign?",
      faq1A: "Apple вимагає особистий Apple ID для випуску безкоштовного 7-денного сертифіката розробника. iReSign не має сервера розробника, не зберігає пароль і передає дані лише на офіційні адреси Apple (gsa.apple.com). За бажанням можна завести окремий запасний Apple Account спеціально для підпису.",
      faq2Q: "Навіщо потрібен вбудований Anisette і до чого тут iCloud?",
      faq2A: "Для авторизації Apple перевіряє заголовки Anisette. Щоб не залежати від чужих публічних серверів і не вимагати встановлення iCloud на Windows, iReSign локально виконує macOS CoreADI всередині вбудованого емулятора icicle-vm (x86_64). Зовнішній сервер досі можна вказати вручну в «Додаткових налаштуваннях Anisette».",
      faq3Q: "Чи можна продовжувати додатки без кабелю через Wi-Fi?",
      faq3A: "Так. Першого разу зручніше підключити iPhone кабелем і ввімкнути Wi-Fi-синхронізацію в iTunes / Apple Devices. Після цього iReSign зможе бачити iPhone й перепідписувати відстежувані додатки у фоновому режимі, коли обидва пристрої в одній домашній мережі Wi-Fi.",
      faq4Q: "Де прочитати повну політику конфіденційності?",
      faq4A: "Детальний розбір усіх мережевих запитів, файлів на диску та записів Windows Credential Manager опубліковано на окремій сторінці політики конфіденційності (доступна російською, українською та англійською).",
      faq4Link: "Відкрити політику конфіденційності →",
      footerCopy: "iReSign · Відкритий проєкт за ліцензією MIT (на основі iloader / isideload).",
      footerReleases: "Релізи",
      footerHome: "Головна",
      backHome: "← На головну iReSign",
      privacyTitle: "Політика конфіденційності iReSign",
      privacyMeta: "Актуально станом на 29 листопада 2026 р. · Версія 0.1.0 · Ідентифікатор dev.iresign.desktop",
      p1Title: "1. Відсутність серверів видавця й телеметрії",
      p1Body: "iReSign — локальний додаток для Windows без аналітики, рекламних ідентифікаторів, автооновлень і бекенду розробника. Програма не завантажує ваші IPA-файли, списки додатків або дані пристроїв на сторонні сервери.",
      p2Title: "2. Облікові дані Apple і сховище Windows",
      p2List: [
        "Пароль Apple Account і одноразовий код 2FA використовуються лише в оперативній памʼяті для авторизації в Apple; поле пароля очищається під час надсилання, пароль ніколи не записується на диск.",
        "Лише якщо ви самі позначили «Запамʼятати сесію у Windows», технічна сесія (SPD, adsid, email і режим Anisette) зберігається у Windows Credential Manager у просторі dev.iresign.desktop.v1. Відкритих резервних файлів немає.",
        "WebView працює у приватному режимі (incognito: true), збереження паролів у формах вимкнено. Ви в будь-який момент можете завершити сесію або натиснути «Забути збережену сесію».",
      ],
      p3Title: "3. Як працює вбудований Anisette і куди йдуть запити",
      p3List: [
        "Під час першого ввімкнення вбудованого режиму (macadi.rs) програма завантажує з офіційного CDN Apple (secure-appldnld.apple.com) лише 3,47 МБ з образу iTunes12.8.3.dmg із бібліотекою CoreADI 4.19 (x86_64), звіряє два SHA-256 і кешує бібліотеку локально.",
        "Під час входу, провіжинінгу й отримання сертифікатів запити надсилаються безпосередньо на сервери Apple (gsa.apple.com).",
        "Якщо ви самі ввели адресу свого зовнішнього v3 Anisette-сервісу, віддалені адреси допускаються лише через HTTPS; пароль Apple Account на Anisette-сервер не передається.",
      ],
      p4Title: "4. Локальні файли додатка",
      p4List: [
        "У %LOCALAPPDATA%\\dev.iresign.desktop\\ (або в папці data\\ поруч із портативним .exe) зберігаються лише список автопродовження (renewal.json), схвалені копії .ipa, мова інтерфейсу (language.json), журнал статусів встановлення та кеш CoreADI.",
        "Опція «Запускати iReSign у фоні під час входу у Windows» керує лише записом iReSign у HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run (у звичайній збірці) або завданням StartupTask (у версії з Microsoft Store) і вимикається після зняття прапорця.",
      ],
      p5Title: "5. Видалення даних і контакти",
      p5Body: "Для повного видалення локальних даних вийдіть із сесії (або видаліть записи dev.iresign.desktop.v1 у Диспетчері облікових даних Windows) і видаліть папку %LOCALAPPDATA%\\dev.iresign.desktop\\. Запитання та звіти про помилки приймаються через GitHub Issues: https://github.com/smmisha/iReSign/issues.",
    },
    en: {
      homeTitle: "iReSign — Sign and Auto-Renew iPhone .ipa Apps from Windows",
      homeDesc: "Free open-source Windows 10/11 utility to sign, install, and auto-renew 7-day iOS .ipa apps locally with embedded macOS CoreADI Anisette.",
      privacyPageTitle: "Privacy Policy — iReSign",
      privacyPageDesc: "How iReSign handles local .ipa files, Apple Account credentials, CoreADI caches, and Windows Credential Manager.",
      navDownload: "Download",
      navHow: "Setup",
      navFaq: "FAQ",
      navPrivacy: "Privacy",
      heroTitle: "Sign and auto-renew iPhone .ipa apps from Windows",
      heroLead: "A standalone open-source desktop utility: emulates macOS CoreADI locally on your PC without Windows iCloud or third-party Anisette servers, and automatically renews your 7-day certificate in the background.",
      heroCtaStore: "Get it from Microsoft Store",
      heroCtaAll: "Setup .exe, portable & SHA-256",
      factWin: "Windows 10 / 11 x64",
      factLang: "RU · UK · EN",
      factMit: "MIT Open Source",
      factStore: "Available on Microsoft Store",
      specTitle: "How signing works locally",
      stageTab1: "1. Built-in Anisette",
      stageTab2: "2. Credentials & 2FA",
      stageTab3: "3. 7-Day Auto-Renewal",
      stages: {
        anisette: {
          k1: "Provisioning engine", v1: "macOS CoreADI 4.19 (icicle-vm)",
          k2: "Network destination", v2: "gsa.apple.com",
          k3: "Third-party Anisette servers", v3: "None used",
          note: "First launch fetches only a 3.47 MB range from Apple's CDN, verifies two SHA-256 hashes, and caches CoreADI locally. No iCloud installation required.",
        },
        auth: {
          k1: "Password & 2FA code", v1: "Memory only (cleared on submit)",
          k2: "Optional saved session", v2: "Windows Credential Manager (dev.iresign.desktop.v1)",
          k3: "WebView isolation", v3: "Private mode (autofill disabled)",
          note: "Your password is never saved to disk. A technical session token is stored in Windows Protected Storage only when you explicitly opt into background renewal.",
        },
        renew: {
          k1: "Renewal window", v1: "48 hours before expiration (configurable)",
          k2: "Device transport", v2: "USB cable or Wi-Fi sync",
          k3: "IPA verification", v3: "SHA-256 checked before every renew",
          note: "While iReSign stays running (or minimized in the system tray), profiles refresh ahead of expiration. Unconfirmed installs lock blind retries until verified.",
        },
      },
      dlTitle: "Download iReSign v0.1.0",
      dlLead: "Three ways to install on Windows 10/11 (x64): the official Microsoft Store package, standard NSIS installer, or standalone portable executable.",
      storeTitle: "Microsoft Store",
      storeSub: "Store ID: 9NNP62G8MCJC · MSIX · EN / RU / UK",
      storeDesc: "Microsoft Store-signed MSIX package with no SmartScreen prompt, automatic Store updates, isolated package data, and native Windows StartupTask autostart.",
      setupTitle: "Windows Installer (NSIS)",
      setupSub: "iReSign_0.1.0_x64-setup.exe · 7.45 MiB · EN / RU / UK",
      recommendedPill: "Recommended",
      setupList: [
        "Standard per-user Windows installer with English, Russian, and Ukrainian wizard localization.",
        "Includes built-in CoreADI Anisette emulation and system-tray background renewal.",
        "Built cleanly from open-source commits in smmisha/iReSign.",
      ],
      setupBtn: "Download Setup .exe",
      storeBtn: "Get from Microsoft Store",
      portableTitle: "Portable Executable",
      portableSub: "iReSign.exe · 32.19 MiB · single binary",
      portableList: [
        "Runs directly from any folder without installation.",
        "Create a data folder beside iReSign.exe to keep renewal state and CoreADI cache portable.",
        "Full CLI diagnostics & automation flags (--diagnostics, --renew-now).",
      ],
      portableBtn: "Download iReSign.exe",
      allReleasesBtn: "GitHub Release",
      copyHash: "Copy SHA-256",
      copiedHash: "Copied",
      smartTitle: "Windows SmartScreen Notice for GitHub Builds",
      smartBody: "Direct GitHub .exe binaries are unsigned and may show an unrecognized publisher SmartScreen prompt — verify the SHA-256 checksum above before launching. The Microsoft Store version is Store-signed and installs without that warning.",
      howTitle: "From first launch to automatic renewal",
      howLead: "One-time setup for Windows and iPhone takes a couple of minutes. Afterward, iReSign monitors expiration from your tray.",
      step1Tag: "Step 01",
      step1Title: "Apple USB driver & iPhone trust",
      step1Body: "Install Apple Devices (Microsoft Store) or iTunes on Windows so USB detection works. Plug in your iPhone with a data cable, unlock the screen, and tap Trust This Computer.",
      step2Tag: "Step 02",
      step2Title: "Pick .ipa file & sign in to Apple Account",
      step2Body: "Select your local .ipa package and sign in with an Apple ID (a secondary Apple ID works cleanly too). Your password is never stored; opt in only if you want unattended 7-day renewals.",
      step3Tag: "Step 03",
      step3Title: "Trust certificate & enable Developer Mode on iOS",
      step3Body: "After your first install, open iPhone Settings → General → VPN & Device Management (tap Trust), then Settings → Privacy & Security → Developer Mode → On (iOS 16+).",
      step4Tag: "Step 04",
      step4Title: "Enable 7-day auto-renewal",
      step4Body: "Click \"Add to 7-day auto-renewal\" right after installation completes. While your PC is awake (even minimized to tray) and your iPhone is reachable over USB or Wi-Fi, certificates refresh automatically.",
      privBoxTitle: "Security & Credential Guarantees",
      privBoxList: [
        "Password and 2FA codes stay strictly in RAM and go directly to Apple.",
        "Optional persisted sessions live inside Windows Credential Manager (dev.iresign.desktop.v1) with zero plaintext fallback files.",
        "Approved .ipa copies are checked against their recorded SHA-256 before every signing or renewal run.",
      ],
      limitsBoxTitle: "Honest Apple & Platform Boundaries",
      limitsBoxList: [
        "Free Apple signing certificates expire after 7 days and allow up to 3 active sideloaded apps per account.",
        "Auto-renewal runs only while Windows is awake, iReSign is running (tray supported), and your iPhone is reachable via USB or Wi-Fi.",
        "Uncertain installation outcomes block automatic retries until you check the iPhone screen manually.",
      ],
      faqTitle: "Frequently Asked Questions",
      faqLead: "Straight answers about Apple Account safety, local CoreADI, and platform limits.",
      faq1Q: "Is it safe to sign in with my Apple Account in iReSign?",
      faq1A: "Apple requires an Apple ID to issue a personal 7-day signing certificate. iReSign has no developer server, never writes your password to disk, and communicates only with Apple endpoints (gsa.apple.com). You can also use a dedicated secondary Apple ID.",
      faq2Q: "Why built-in Anisette, and do I need iCloud for Windows?",
      faq2A: "Apple checks Anisette headers during sign-in. Instead of sending requests to community v3 servers or forcing an iCloud install, iReSign runs Apple's x86_64 CoreADI locally inside an embedded icicle-vm sandbox. Custom v3 servers remain optional in Advanced Settings.",
      faq3Q: "Can renewals happen wirelessly over Wi-Fi?",
      faq3A: "Yes. Connect once via USB and enable Wi-Fi syncing in iTunes or Apple Devices. Afterward, iReSign discovers your iPhone over the local network and renews tracked apps automatically.",
      faq4Q: "Where can I review the full privacy policy?",
      faq4A: "A complete technical breakdown of network destinations, local data files, and Windows Credential Manager entries is published on the dedicated Privacy Policy page in Russian, Ukrainian, and English.",
      faq4Link: "Open Privacy Policy →",
      footerCopy: "iReSign · MIT Open Source (adapted from iloader / isideload).",
      footerReleases: "Releases",
      footerHome: "Home",
      backHome: "← Back to iReSign home",
      privacyTitle: "iReSign Privacy Policy",
      privacyMeta: "Last updated November 29, 2026 · Version 0.1.0 · App identifier dev.iresign.desktop",
      p1Title: "1. Zero Publisher Servers or Telemetry",
      p1Body: "iReSign is a local-first Windows desktop utility with zero analytics, advertising IDs, silent updaters, or developer backend servers. It never uploads your .ipa packages, app lists, or device metadata to third parties.",
      p2Title: "2. Apple Account Credentials & Windows Storage",
      p2List: [
        "Your Apple Account password and 2FA code remain strictly in volatile memory during sign-in; the input is cleared immediately on submit and never persisted to disk.",
        "Only if you check \"Save session in Windows\", technical session material (SPD, adsid, email, and Anisette mode) is stored in Windows Credential Manager under dev.iresign.desktop.v1 with no plaintext fallback.",
        "The embedded WebView uses private mode (incognito: true) with password autofill disabled. You can sign out or click \"Forget saved session\" at any time.",
      ],
      p3Title: "3. Built-in Anisette & Network Destinations",
      p3List: [
        "On first run of built-in mode (macadi.rs), iReSign downloads only a pinned 3.47 MB range of iTunes12.8.3.dmg from Apple CDN (secure-appldnld.apple.com), verifies two SHA-256 digests, and caches CoreADI 4.19 locally.",
        "Provisioning, sign-in, and certificate requests go exclusively to Apple servers (gsa.apple.com).",
        "If you manually configure a custom external v3 Anisette URL, remote servers require HTTPS and never receive your Apple Account password.",
      ],
      p4Title: "4. Local Application Files",
      p4List: [
        "%LOCALAPPDATA%\\dev.iresign.desktop\\ (or a data\\ directory beside portable iReSign.exe) stores only tracked renewal metadata (renewal.json), approved .ipa snapshots, UI language (language.json), install effect state, and CoreADI caches.",
        "The optional Windows startup toggle manages only HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run\\iReSign (standalone builds) or the packaged StartupTask (Microsoft Store MSIX builds) and disables it when unchecked.",
      ],
      p5Title: "5. Deleting Data & Contact",
      p5Body: "To erase all local state, sign out or clear dev.iresign.desktop.v1 entries in Windows Credential Manager and delete %LOCALAPPDATA%\\dev.iresign.desktop\\. Questions or security reports are tracked via GitHub Issues: https://github.com/smmisha/iReSign/issues.",
    },
  };

  let currentLang = detectLang();
  let currentStage = "anisette";

  function applyStage(stageKey) {
    currentStage = stageKey;
    const dict = I18N[currentLang];
    const stage = dict.stages[stageKey] || dict.stages.anisette;
    document.querySelectorAll("[data-stage-tab]").forEach(btn => {
      btn.setAttribute("aria-selected", btn.getAttribute("data-stage-tab") === stageKey ? "true" : "false");
    });
    const set = (id, text) => {
      const el = document.getElementById(id);
      if (el) el.textContent = text;
    };
    set("spec-k1", stage.k1);
    set("spec-v1", stage.v1);
    set("spec-k2", stage.k2);
    set("spec-v2", stage.v2);
    set("spec-k3", stage.k3);
    set("spec-v3", stage.v3);
    set("spec-note", stage.note);
  }

  function applyLang(lang) {
    currentLang = lang;
    const dict = I18N[lang] || I18N.en;
    document.documentElement.lang = lang;
    try { window.localStorage.setItem(STORAGE_KEY, lang); } catch { /* ignore */ }

    const page = document.body.getAttribute("data-page");
    document.title = page === "privacy" ? dict.privacyPageTitle : dict.homeTitle;
    const descMeta = document.querySelector('meta[name="description"]');
    if (descMeta) {
      descMeta.setAttribute("content", page === "privacy" ? dict.privacyPageDesc : dict.homeDesc);
    }

    document.querySelectorAll("[data-lang-btn]").forEach(btn => {
      btn.setAttribute("aria-pressed", btn.getAttribute("data-lang-btn") === lang ? "true" : "false");
    });

    document.querySelectorAll("[data-i18n]").forEach(node => {
      const key = node.getAttribute("data-i18n");
      if (key && typeof dict[key] === "string") {
        node.textContent = dict[key];
      }
    });

    document.querySelectorAll("[data-i18n-list]").forEach(list => {
      const key = list.getAttribute("data-i18n-list");
      const items = key ? dict[key] : null;
      if (Array.isArray(items)) {
        list.innerHTML = "";
        items.forEach(text => {
          const li = document.createElement("li");
          li.textContent = text;
          list.appendChild(li);
        });
      }
    });

    if (page === "home") {
      applyStage(currentStage);
    }
  }

  document.querySelectorAll("[data-lang-btn]").forEach(btn => {
    btn.addEventListener("click", () => {
      const target = btn.getAttribute("data-lang-btn");
      if (target === "ru" || target === "uk" || target === "en") {
        applyLang(target);
      }
    });
  });

  const stageButtons = Array.from(document.querySelectorAll("[data-stage-tab]"));
  stageButtons.forEach((btn, idx) => {
    btn.addEventListener("click", () => {
      const key = btn.getAttribute("data-stage-tab");
      if (key) applyStage(key);
    });
    btn.addEventListener("keydown", event => {
      if (event.key === "ArrowRight" || event.key === "ArrowLeft") {
        event.preventDefault();
        const dir = event.key === "ArrowRight" ? 1 : -1;
        const nextBtn = stageButtons[(idx + dir + stageButtons.length) % stageButtons.length];
        const key = nextBtn.getAttribute("data-stage-tab");
        if (key) {
          applyStage(key);
          nextBtn.focus();
        }
      }
    });
  });

  document.querySelectorAll("[data-copy-hash]").forEach(btn => {
    btn.addEventListener("click", async () => {
      const hash = btn.getAttribute("data-copy-hash");
      const label = btn.querySelector("[data-copy-label]");
      if (!hash || !label) return;
      try {
        await navigator.clipboard.writeText(hash);
        const dict = I18N[currentLang] || I18N.en;
        label.textContent = dict.copiedHash;
        window.setTimeout(() => {
          label.textContent = (I18N[currentLang] || I18N.en).copyHash;
        }, 1800);
      } catch { /* clipboard unavailable on non-secure file URL */ }
    });
  });

  applyLang(currentLang);
})();
