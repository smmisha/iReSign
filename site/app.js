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
      skipToContent: "Перейти к содержимому",
      homeTitle: "iReSign — подпись и автопродление IPA для iPhone с Windows",
      homeDesc: "Бесплатная утилита с открытым исходным кодом для Windows 10/11: подпись и 7-дневное автопродление IPA-приложений на iPhone с локальным macOS Anisette.",
      privacyPageTitle: "Политика конфиденциальности — iReSign",
      privacyPageDesc: "Как iReSign обрабатывает файлы IPA, учётную запись Apple, локальные кэши и системное хранилище Windows Credential Manager.",
      navDownload: "Скачать",
      navHow: "Как запустить",
      navTrouble: "Ошибки",
      navFaq: "Вопросы",
      navPrivacy: "Приватность",
      heroTitle: "Подписывайте и продлевайте .ipa на iPhone с Windows",
      heroLead: "Бесплатная утилита с открытым кодом: подписывает и устанавливает .ipa локально на вашем ПК без iCloud и чужих серверов Anisette, а затем сама продлевает 7-дневный сертификат в фоне.",
      heroCtaStore: "Скачать в Microsoft Store",
      heroCtaAll: "EXE-сборки и SHA-256",
      factWin: "Windows 10 / 11 x64",
      factLang: "RU · УКР · EN",
      factMit: "MIT Open Source",
      factStore: "Microsoft Store",
      specTitle: "Как устроена подпись внутри",
      stageTab1: "1. Локальный Anisette",
      stageTab2: "2. Пароль и 2FA",
      stageTab3: "3. Автопродление",
      stages: {
        anisette: {
          k1: "Эмуляция Anisette", v1: "macOS CoreADI 4.19 (icicle-vm)",
          k2: "Сервер авторизации Apple", v2: "gsa.apple.com",
          k3: "Сторонние серверы", v3: "Не используются",
          note: "При первом запуске скачивается только 3,47 МБ из CDN Apple с проверкой двух SHA-256 и кэшируется локально. Установка iCloud не нужна.",
        },
        auth: {
          k1: "Пароль и код 2FA", v1: "Только в памяти (очищаются сразу)",
          k2: "Опциональная сессия", v2: "Windows Credential Manager (dev.iresign.desktop.v1)",
          k3: "Режим WebView", v3: "Приватный (без автозаполнения)",
          note: "Пароль не сохраняется на диск. Техническая сессия записывается в системное хранилище Windows, только если вы сами отметили сохранение для автопродления.",
        },
        renew: {
          k1: "Интервал проверки", v1: "За 48 ч до истечения (настраивается)",
          k2: "Подключение iPhone", v2: "USB или Wi-Fi-синхронизация",
          k3: "Проверка целостности", v3: "Сверка SHA-256 файла .ipa",
          note: "Пока iReSign запущен (или свёрнут в системный трей), профиль переподписывается заранее. При обрыве на неизвестном этапе повтор блокируется до ручной проверки.",
        },
      },
      dlTitle: "Прямые сборки v0.1.0 (GitHub)",
      dlLead: "Если удобнее ставить вручную или носить на флешке вместо Microsoft Store — выберите стандартный установщик или один переносимый .exe для Windows 10/11 (x64).",
      dlCardTitle: "Файлы релиза v0.1.0",
      dlCardSub: "Одинаковый открытый код из репозитория smmisha/iReSign · EN / RU / UK",
      setupTitle: "Установщик Windows (NSIS)",
      setupSub: "iReSign_0.1.0_x64-setup.exe · 7.45 MiB · EN / RU / UK",
      setupList: [
        "Стандартная установка в профиль пользователя без прав администратора.",
        "Встроенный локальный CoreADI, автозапуск в системном трее и ярлык в меню «Пуск».",
      ],
      setupBtn: "Скачать Setup .exe",
      portableTitle: "Переносимый EXE",
      portableSub: "iReSign.exe · 32.19 MiB · один файл",
      portableList: [
        "Запускается из любой папки без инсталлятора и записи в систему.",
        "Создайте рядом папку data, чтобы хранить кэш CoreADI и базу продления портативно; поддерживает CLI (--diagnostics, --renew-now).",
      ],
      portableBtn: "Скачать iReSign.exe",
      copyHash: "Копировать SHA-256",
      copiedHash: "Скопировано",
      smartTitle: "Про SmartScreen для сборок с GitHub",
      smartBody: "Прямые .exe-файлы с GitHub не имеют коммерческой подписи издателя, поэтому Windows может показать «Неизвестный издатель» — сверяйте SHA-256 выше. Пакет из Microsoft Store (кнопка вверху страницы) уже подписан Store и ставится без этого окна.",
      storeMetaText: "Microsoft Store (v0.1.0.0 · socialmediamisha.iReSign): пакет подписан Store и устанавливается без предупреждения SmartScreen.",
      storeOpenApp: "Открыть в приложении Microsoft Store →",
      trTitle: "Диагностика и частые коды ошибок",
      trLead: "Что делать, если Windows не видит iPhone, Apple вернула ошибку при подписи или сбился локальный кэш Anisette.",
      tr1Title: "Телефон не виден или отваливается по Wi-Fi",
      tr1Body: "Установите Apple Devices (из Store) или iTunes и проверьте службу Apple Mobile Device. Для продления без кабеля один раз подключите iPhone по USB, включите Wi-Fi-синхронизацию в Apple Devices / iTunes и оставьте ПК и iPhone в одной сети.",
      tr2Title: "Ограничения бесплатного Apple ID",
      tr2Body: "Коды 9401/9412 — достигнут лимит в 3 установленных sideload-приложения на iPhone (удалите одно). Код 7460 — слишком много активных сертификатов. Коды 36607/3018 — нужен повторный вход, а -22406 — временно сработал лимит запросов Apple.",
      tr3Title: "Сброс Anisette и ошибка установки 203",
      tr3Body: "Если вход прерывается ошибкой провижининга, откройте «Дополнительные настройки Anisette» и нажмите сброс кэша CoreADI (или укажите внешний HTTPS v3 сервер). При коде 203 проверьте свободное место, режим разработчика и удаление конфликтующей версии .ipa.",
      howTitle: "От первого запуска до автопродления",
      howLead: "Настроить Windows и iPhone нужно один раз. Дальше программа сама следит за сроком сертификата из системного трея.",
      step1Tag: "Шаг 01",
      step1Title: "Драйвер Apple и подключение iPhone",
      step1Body: "Установите Apple Devices (из Microsoft Store) или iTunes, чтобы Windows распознала iPhone. Подключите телефон кабелем, разблокируйте экран и нажмите «Доверять этому компьютеру».",
      step2Tag: "Шаг 02",
      step2Title: "Файл .ipa и вход в Apple Account",
      step2Body: "Выберите локальный .ipa и войдите в Apple ID (подойдёт и отдельный запасной аккаунт). Пароль не сохраняется; сессию для автопродления можно отдельно сохранить в хранилище Windows.",
      step3Tag: "Шаг 03",
      step3Title: "Доверие профилю и режим разработчика на iOS",
      step3Body: "После первой установки откройте на iPhone Настройки → Основные → VPN и управление устройством («Доверять») и Настройки → Конфиденциальность и безопасность → Режим разработчика (на iOS 16+).",
      step4Tag: "Шаг 04",
      step4Title: "Автоматическое продление раз в 7 дней",
      step4Body: "Нажмите «Добавить в автопродление» сразу после установки. Пока ПК включён (окно можно свернуть в трей) и iPhone доступен по USB или Wi-Fi, подпись обновляется за 48 часов до истечения.",
      privBoxTitle: "Контроль данных и секретов",
      privBoxList: [
        "Пароль и код 2FA живут только в оперативной памяти и отправляются напрямую Apple.",
        "Техническая сессия (по вашему выбору) хранится только в Windows Credential Manager (dev.iresign.desktop.v1) без текстовых копий.",
        "Перед каждой подписью и продлением .ipa сверяется по SHA-256 с одобренной локальной копией.",
      ],
      limitsBoxTitle: "Честные ограничения платформы",
      limitsBoxList: [
        "Бесплатный сертификат Apple действует 7 дней и допускает до 3 одновременно установленных sideload-приложений.",
        "Автопродление работает, пока компьютер включён, iReSign запущен (или в трее), а iPhone доступен по USB или Wi-Fi.",
        "Если установка прервалась на неизвестном этапе, повтор блокируется до ручной проверки на экране iPhone.",
      ],
      faqTitle: "Частые вопросы",
      faqLead: "Коротко о безопасности, совместимости и устройстве подписи.",
      faq1Q: "Безопасно ли вводить свой Apple Account в iReSign?",
      faq1A: "Apple требует личный Apple ID для выдачи бесплатного 7-дневного сертификата разработчика. У iReSign нет своего сервера: программа не сохраняет пароль и отправляет запросы только на официальные адреса Apple (gsa.apple.com). При желании можно завести отдельный Apple Account специально для подписи.",
      faq2Q: "Зачем нужен встроенный Anisette, и при чём здесь iCloud?",
      faq2A: "Для авторизации Apple проверяет заголовки Anisette. Чтобы не зависеть от чужих серверов и не устанавливать iCloud на Windows, iReSign локально запускает macOS CoreADI во встроенном эмуляторе icicle-vm (x86_64). Внешний сервер по-прежнему можно указать вручную в «Дополнительных настройках Anisette».",
      faq3Q: "Можно ли продлевать приложения без кабеля по Wi-Fi?",
      faq3A: "Да. Первый раз подключите iPhone кабелем и включите Wi-Fi-синхронизацию в iTunes или Apple Devices. После этого iReSign увидит телефон по домашней Wi-Fi-сети и переподпишет приложения автоматически.",
      faq4Q: "Где прочитать полную политику конфиденциальности?",
      faq4A: "Полное описание сетевых запросов, локальных файлов и записей Windows Credential Manager опубликовано на отдельной странице политики конфиденциальности (на русском, украинском и английском).",
      faq4Link: "Открыть политику конфиденциальности →",
      footerCopy: "iReSign · Открытый проект под лицензией MIT (на основе iloader / isideload).",
      footerReleases: "Релизы",
      footerHome: "Главная",
      backHome: "← На главную iReSign",
      privacyTitle: "Политика конфиденциальности iReSign",
      privacyMeta: "Актуально на 30 ноября 2026 г. · Версия 0.1.0 · Идентификатор dev.iresign.desktop",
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
        "Если вы сами ввели адрес своего внешнего v3 Anisette-сервиса, удалённые адресы допускаются только по HTTPS; пароль Apple Account на Anisette-сервер не передаётся.",
      ],
      p4Title: "4. Локальные файлы приложения",
      p4List: [
        "В %LOCALAPPDATA%\\dev.iresign.desktop\\ (в пакете Microsoft Store — в виртуализированной папке %LOCALAPPDATA%\\Packages\\socialmediamisha.iReSign_x8zzqdmse75jt\\LocalCache\\Local\\dev.iresign.desktop\\, либо в папке data\\ рядом с переносимым .exe) хранятся только список автопродления (renewal.json), одобренные копии .ipa, язык интерфейса (language.json), журнал статусов установки и кэш CoreADI.",
        "Опция «Запускать iReSign в фоне при входе в Windows» управляет только записью iReSign в HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run (в обычной сборке) или задачей StartupTask (в версии из Microsoft Store) и отключается при снятии флага.",
      ],
      p5Title: "5. Удаление данных и контакты",
      p5Body: "Для полного удаления локальных данных выйдите из сессии (или удалите записи dev.iresign.desktop.v1 в Диспетчере учётных данных Windows) и удалите папку %LOCALAPPDATA%\\dev.iresign.desktop\\. Вопросы и отчёты об ошибках принимаются через GitHub Issues: https://github.com/smmisha/iReSign/issues.",
    },
    uk: {
      skipToContent: "Перейти до вмісту",
      homeTitle: "iReSign — підпис і автопродовження IPA для iPhone з Windows",
      homeDesc: "Безкоштовна утиліта з відкритим кодом для Windows 10/11: підпис і 7-денне автопродовження IPA-додатків на iPhone з локальним macOS Anisette.",
      privacyPageTitle: "Політика конфіденційності — iReSign",
      privacyPageDesc: "Як iReSign обробляє файли IPA, обліковий запис Apple, локальні кеші та системне сховище Windows Credential Manager.",
      navDownload: "Завантажити",
      navHow: "Як запустити",
      navTrouble: "Помилки",
      navFaq: "Питання",
      navPrivacy: "Приватність",
      heroTitle: "Підписуйте й продовжуйте .ipa на iPhone з Windows",
      heroLead: "Безкоштовна утиліта з відкритим кодом: підписує та встановлює .ipa локально на вашому ПК без iCloud і сторонніх серверів Anisette, а далі сама продовжує 7-денний сертифікат у фоні.",
      heroCtaStore: "Завантажити в Microsoft Store",
      heroCtaAll: "EXE-збірки і SHA-256",
      factWin: "Windows 10 / 11 x64",
      factLang: "RU · УКР · EN",
      factMit: "MIT Open Source",
      factStore: "Microsoft Store",
      specTitle: "Як працює підпис усередині",
      stageTab1: "1. Локальний Anisette",
      stageTab2: "2. Пароль і 2FA",
      stageTab3: "3. Автопродовження",
      stages: {
        anisette: {
          k1: "Емуляція Anisette", v1: "macOS CoreADI 4.19 (icicle-vm)",
          k2: "Сервер авторизації Apple", v2: "gsa.apple.com",
          k3: "Сторонні сервери", v3: "Не використовуються",
          note: "Під час першого запуску завантажується лише 3,47 МБ із CDN Apple з перевіркою двох SHA-256 і кешується локально. Встановлення iCloud не потрібне.",
        },
        auth: {
          k1: "Пароль і код 2FA", v1: "Лише в оперативній памʼяті",
          k2: "Опціональна сесія", v2: "Windows Credential Manager (dev.iresign.desktop.v1)",
          k3: "Режим WebView", v3: "Приватний (без автозаповнення)",
          note: "Пароль не зберігається на диск. Технічна сесія записується в системне сховище Windows, лише якщо ви самі позначили збереження для автопродовження.",
        },
        renew: {
          k1: "Інтервал перевірки", v1: "За 48 год до завершення (налаштовується)",
          k2: "Підключення iPhone", v2: "USB або Wi-Fi-синхронізація",
          k3: "Перевірка цілісності", v3: "Звірка SHA-256 файла .ipa",
          note: "Поки iReSign запущено (або згорнуто в системний трей), профіль перепідписується заздалегідь. Якщо встановлення перервалось на невідомому етапі, повтор блокується до ручної перевірки.",
        },
      },
      dlTitle: "Прямі збірки v0.1.0 (GitHub)",
      dlLead: "Якщо зручніше ставити вручну або носити на флешці замість Microsoft Store — виберіть стандартний інсталятор чи один портативний .exe для Windows 10/11 (x64).",
      dlCardTitle: "Файли релізу v0.1.0",
      dlCardSub: "Той самий відкритий код із репозиторію smmisha/iReSign · EN / RU / UK",
      setupTitle: "Інсталятор Windows (NSIS)",
      setupSub: "iReSign_0.1.0_x64-setup.exe · 7.45 MiB · EN / RU / UK",
      setupList: [
        "Стандартне встановлення у профіль користувача без прав адміністратора.",
        "Вбудований локальний CoreADI, автозапуск у системному треї та ярлик у меню «Пуск».",
      ],
      setupBtn: "Завантажити Setup .exe",
      portableTitle: "Портативний EXE",
      portableSub: "iReSign.exe · 32.19 MiB · один файл",
      portableList: [
        "Працює з будь-якої папки без інсталятора та запису в систему.",
        "Створіть поруч папку data, щоб зберігати кеш CoreADI й базу продовження портативно; підтримує CLI (--diagnostics, --renew-now).",
      ],
      portableBtn: "Завантажити iReSign.exe",
      copyHash: "Копіювати SHA-256",
      copiedHash: "Скопійовано",
      smartTitle: "Про SmartScreen для збірок із GitHub",
      smartBody: "Прямі .exe-файли з GitHub не мають комерційного підпису видавця, тому Windows може показати «Невідомий видавець» — звіряйте SHA-256 вище. Пакет із Microsoft Store (кнопка вгорі сторінки) вже підписаний Store і встановлюється без цього вікна.",
      storeMetaText: "Microsoft Store (v0.1.0.0 · socialmediamisha.iReSign): пакет підписаний Store та встановлюється без попередження SmartScreen.",
      storeOpenApp: "Відкрити у додатку Microsoft Store →",
      trTitle: "Діагностика й часті коди помилок",
      trLead: "Що робити, якщо Windows не бачить iPhone, Apple повернула помилку під час підпису або збився локальний кеш Anisette.",
      tr1Title: "Телефон не видно або зникає через Wi-Fi",
      tr1Body: "Встановіть Apple Devices (зі Store) або iTunes і перевірте службу Apple Mobile Device. Для продовження без кабелю один раз підключіть iPhone через USB, увімкніть Wi-Fi-синхронізацію в Apple Devices / iTunes і залиште ПК та iPhone в одній мережі.",
      tr2Title: "Обмеження безкоштовного Apple ID",
      tr2Body: "Коди 9401/9412 — досягнуто ліміту 3 встановлених sideload-додатків на iPhone (видаліть один). Код 7460 — забагато активних сертифікатів. Коди 36607/3018 — потрібен повторний вхід, а -22406 — тимчасово спрацював ліміт запитів Apple.",
      tr3Title: "Скидання Anisette і помилка встановлення 203",
      tr3Body: "Якщо вхід переривається помилкою провіжинінгу, відкрийте «Додаткові налаштування Anisette» та натисніть скидання кешу CoreADI (або вкажіть зовнішній HTTPS v3 сервер). За коду 203 перевірте вільне місце, режим розробника й видалення конфліктної версії .ipa.",
      howTitle: "Від першого запуску до автопродовження",
      howLead: "Налаштувати Windows та iPhone потрібно один раз. Далі програма сама стежить за терміном сертифіката із системного трею.",
      step1Tag: "Крок 01",
      step1Title: "Драйвер Apple і підключення iPhone",
      step1Body: "Встановіть Apple Devices (з Microsoft Store) або iTunes, щоб Windows розпізнала iPhone. Підключіть телефон кабелем, розблокуйте екран і натисніть «Довіряти цьому компʼютеру».",
      step2Tag: "Крок 02",
      step2Title: "Файл .ipa і вхід в Apple Account",
      step2Body: "Виберіть локальний .ipa та увійдіть в Apple ID (підійде й окремий запасний акаунт). Пароль не зберігається; сесію для автопродовження можна окремо зберегти у сховищі Windows.",
      step3Tag: "Крок 03",
      step3Title: "Довіра профілю та режим розробника на iOS",
      step3Body: "Після першого встановлення відкрийте на iPhone Параметри → Основні → VPN і керування пристроєм («Довіряти») та Параметри → Конфіденційність і безпека → Режим розробника (на iOS 16+).",
      step4Tag: "Крок 04",
      step4Title: "Автоматичне продовження раз на 7 днів",
      step4Body: "Натисніть «Додати в автопродовження» одразу після встановлення. Поки ПК увімкнений (вікно можна згорнути у трей) та iPhone доступний через USB або Wi-Fi, підпис оновлюється за 48 годин до завершення.",
      privBoxTitle: "Контроль даних і секретів",
      privBoxList: [
        "Пароль і код 2FA живуть лише в оперативній памʼяті та надсилаються безпосередньо Apple.",
        "Технічна сесія (за вашим вибором) зберігається лише у Windows Credential Manager (dev.iresign.desktop.v1) без текстових копій.",
        "Перед кожним підписом і продовженням .ipa звіряється за SHA-256 зі схваленою локальною копією.",
      ],
      limitsBoxTitle: "Чесні обмеження платформи",
      limitsBoxList: [
        "Безкоштовний сертифікат Apple діє 7 днів і дозволяє до 3 одночасно встановлених sideload-додатків.",
        "Автопродовження працює, поки компʼютер увімкнений, iReSign запущено (або у треї), а iPhone доступний через USB або Wi-Fi.",
        "Якщо встановлення перервалось на невідомому етапі, повтор блокується до ручної перевірки на екрані iPhone.",
      ],
      faqTitle: "Часті запитання",
      faqLead: "Коротко про безпеку, сумісність і принцип підпису.",
      faq1Q: "Чи безпечно вводити свій Apple Account в iReSign?",
      faq1A: "Apple вимагає особистий Apple ID для випуску безкоштовного 7-денного сертифіката розробника. iReSign не має власного сервера: програма не зберігає пароль і надсилає запити лише на офіційні адреси Apple (gsa.apple.com). За бажанням можна завести окремий Apple Account спеціально для підпису.",
      faq2Q: "Навіщо потрібен вбудований Anisette і до чого тут iCloud?",
      faq2A: "Для авторизації Apple перевіряє заголовки Anisette. Щоб не залежати від сторонніх серверів і не встановлювати iCloud на Windows, iReSign локально запускає macOS CoreADI у вбудованому емуляторі icicle-vm (x86_64). Зовнішній сервер досі можна вказати вручну в «Додаткових налаштуваннях Anisette».",
      faq3Q: "Чи можна продовжувати додатки без кабелю через Wi-Fi?",
      faq3A: "Так. Першого разу підключіть iPhone кабелем і ввімкніть Wi-Fi-синхронізацію в iTunes або Apple Devices. Після цього iReSign побачить телефон у домашній мережі Wi-Fi й перепідпише додатки автоматично.",
      faq4Q: "Де прочитати повну політику конфіденційності?",
      faq4A: "Повний опис мережевих запитів, локальних файлів і записів Windows Credential Manager опубліковано на окремій сторінці політики конфіденційності (російською, українською та англійською).",
      faq4Link: "Відкрити політику конфіденційності →",
      footerCopy: "iReSign · Відкритий проєкт за ліцензією MIT (на основі iloader / isideload).",
      footerReleases: "Релізи",
      footerHome: "Головна",
      backHome: "← На головну iReSign",
      privacyTitle: "Політика конфіденційності iReSign",
      privacyMeta: "Актуально станом на 30 листопада 2026 р. · Версія 0.1.0 · Ідентифікатор dev.iresign.desktop",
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
        "У %LOCALAPPDATA%\\dev.iresign.desktop\\ (у пакеті Microsoft Store — у віртуалізованій папці %LOCALAPPDATA%\\Packages\\socialmediamisha.iReSign_x8zzqdmse75jt\\LocalCache\\Local\\dev.iresign.desktop\\, або в папці data\\ поруч із портативним .exe) зберігаються лише список автопродовження (renewal.json), схвалені копії .ipa, мова інтерфейсу (language.json), журнал статусів встановлення та кеш CoreADI.",
        "Опція «Запускати iReSign у фоні під час входу у Windows» керує лише записом iReSign у HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run (у звичайній збірці) або завданням StartupTask (у версії з Microsoft Store) і вимикається після зняття прапорця.",
      ],
      p5Title: "5. Видалення даних і контакти",
      p5Body: "Для повного видалення локальних даних вийдіть із сесії (або видаліть записи dev.iresign.desktop.v1 у Диспетчері облікових даних Windows) і видаліть папку %LOCALAPPDATA%\\dev.iresign.desktop\\. Запитання та звіти про помилки приймаються через GitHub Issues: https://github.com/smmisha/iReSign/issues.",
    },
    en: {
      skipToContent: "Skip to content",
      homeTitle: "iReSign — Sign and Auto-Renew iPhone .ipa Apps from Windows",
      homeDesc: "Free open-source Windows 10/11 utility to sign, install, and auto-renew 7-day iOS .ipa apps locally with embedded macOS CoreADI Anisette.",
      privacyPageTitle: "Privacy Policy — iReSign",
      privacyPageDesc: "How iReSign handles local .ipa files, Apple Account credentials, CoreADI caches, and Windows Credential Manager.",
      navDownload: "Download",
      navHow: "Setup",
      navTrouble: "Troubleshooting",
      navFaq: "FAQ",
      navPrivacy: "Privacy",
      heroTitle: "Sign and auto-renew iPhone .ipa apps from Windows",
      heroLead: "Free open-source desktop utility: signs and installs .ipa apps locally on your PC without Windows iCloud or third-party Anisette servers, then renews your 7-day certificate automatically in the background.",
      heroCtaStore: "Get from Microsoft Store",
      heroCtaAll: "EXE builds & SHA-256",
      factWin: "Windows 10 / 11 x64",
      factLang: "RU · UK · EN",
      factMit: "MIT Open Source",
      factStore: "Microsoft Store",
      specTitle: "How signing works locally",
      stageTab1: "1. Local Anisette",
      stageTab2: "2. Auth & 2FA",
      stageTab3: "3. Auto-Renewal",
      stages: {
        anisette: {
          k1: "Anisette engine", v1: "macOS CoreADI 4.19 (icicle-vm)",
          k2: "Apple auth endpoint", v2: "gsa.apple.com",
          k3: "Third-party servers", v3: "None used",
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
          note: "While iReSign runs (including in the system tray), profiles refresh ahead of expiration. If an install stops at an unclear stage, retries stay paused until you verify it on iPhone.",
        },
      },
      dlTitle: "Direct GitHub Builds v0.1.0",
      dlLead: "If you prefer manual installation or a portable folder instead of Microsoft Store, pick either the NSIS installer or standalone executable for Windows 10/11 (x64).",
      dlCardTitle: "Release artifacts (v0.1.0)",
      dlCardSub: "Same open-source build from smmisha/iReSign · EN / RU / UK",
      setupTitle: "Windows Installer (NSIS)",
      setupSub: "iReSign_0.1.0_x64-setup.exe · 7.45 MiB · EN / RU / UK",
      setupList: [
        "Standard per-user install without administrator privileges.",
        "Built-in CoreADI Anisette, system-tray renewal, and Start menu shortcut.",
      ],
      setupBtn: "Download Setup .exe",
      portableTitle: "Portable Executable",
      portableSub: "iReSign.exe · 32.19 MiB · single binary",
      portableList: [
        "Runs directly from any folder with no installer or registry changes.",
        "Create a data folder beside iReSign.exe for portable caches and renewal state; includes CLI flags (--diagnostics, --renew-now).",
      ],
      portableBtn: "Download iReSign.exe",
      copyHash: "Copy SHA-256",
      copiedHash: "Copied",
      smartTitle: "SmartScreen Note for GitHub Builds",
      smartBody: "Direct GitHub .exe binaries are not signed with a commercial publisher cert, so Windows may show an unrecognized publisher warning—verify the SHA-256 checksum above before running. The Microsoft Store package (button at top of page) is Store-signed and installs without that prompt.",
      storeMetaText: "Microsoft Store (v0.1.0.0 · socialmediamisha.iReSign): Store-signed package installs without SmartScreen warnings.",
      storeOpenApp: "Open in Microsoft Store app →",
      trTitle: "Troubleshooting & Error Codes",
      trLead: "Quick fixes if Windows does not detect your iPhone, Apple returns a signing error, or local Anisette cache needs a reset.",
      tr1Title: "iPhone Not Detected or Wi-Fi Sync Drops",
      tr1Body: "Install Apple Devices (Microsoft Store) or iTunes and ensure Apple Mobile Device Service is running. For wireless renewal, connect once via USB, turn on Wi-Fi syncing in Apple Devices / iTunes, and keep both devices on the same network.",
      tr2Title: "Free Apple ID Limits (7460 / 9401 / 36607)",
      tr2Body: "Codes 9401/9412 mean the 3-app sideload limit on your iPhone is full (uninstall one app). Code 7460 means too many active certs. Codes 36607/3018 require signing in again, and -22406 indicates temporary Apple rate limiting.",
      tr3Title: "Anisette Reset & Install Error 203",
      tr3Body: "If sign-in stalls at provisioning, open Advanced Anisette Settings and reset the CoreADI cache (or enter a custom HTTPS v3 server). For error 203, check free storage, Developer Mode, and remove any conflicting version of the app.",
      howTitle: "From first launch to automatic renewal",
      howLead: "Set up Windows and your iPhone once. Afterward, iReSign monitors certificate expiration from the system tray.",
      step1Tag: "Step 01",
      step1Title: "Apple USB driver & iPhone trust",
      step1Body: "Install Apple Devices (Microsoft Store) or iTunes so Windows recognizes your iPhone. Plug in via data cable, unlock the screen, and tap Trust This Computer.",
      step2Tag: "Step 02",
      step2Title: "Pick .ipa file & sign in to Apple Account",
      step2Body: "Choose your local .ipa package and sign in with an Apple ID (a dedicated secondary Apple ID works cleanly). Your password is never saved; opt in only if you want unattended 7-day renewals.",
      step3Tag: "Step 03",
      step3Title: "Trust certificate & enable Developer Mode on iOS",
      step3Body: "After your first install, open iPhone Settings → General → VPN & Device Management (tap Trust), then Settings → Privacy & Security → Developer Mode → On (iOS 16+).",
      step4Tag: "Step 04",
      step4Title: "Enable 7-day auto-renewal",
      step4Body: "Click \"Add to 7-day auto-renewal\" right after installation finishes. While Windows is awake (even minimized to tray) and your iPhone is reachable over USB or Wi-Fi, signing refreshes automatically.",
      privBoxTitle: "Security & Credential Guarantees",
      privBoxList: [
        "Password and 2FA codes stay strictly in RAM and go directly to Apple.",
        "Optional persisted sessions live inside Windows Credential Manager (dev.iresign.desktop.v1) with zero plaintext fallback files.",
        "Approved .ipa copies are checked against their recorded SHA-256 before every signing or renewal run.",
      ],
      limitsBoxTitle: "Honest Apple & Platform Boundaries",
      limitsBoxList: [
        "Free Apple signing certificates expire after 7 days and allow up to 3 active sideloaded apps per account.",
        "Auto-renewal runs while Windows is awake, iReSign stays running (tray supported), and your iPhone is reachable via USB or Wi-Fi.",
        "If an install stops at an unclear stage, automated retries pause until you check the iPhone screen manually.",
      ],
      faqTitle: "Frequently Asked Questions",
      faqLead: "Clear answers on Apple Account safety, local CoreADI, and platform rules.",
      faq1Q: "Is it safe to sign in with my Apple Account in iReSign?",
      faq1A: "Apple requires an Apple ID to issue a personal 7-day signing certificate. iReSign has no developer server, never writes your password to disk, and talks only to Apple endpoints (gsa.apple.com). You can also use a dedicated secondary Apple ID.",
      faq2Q: "Why built-in Anisette, and do I need iCloud for Windows?",
      faq2A: "Apple checks Anisette headers during sign-in. Instead of relying on public v3 servers or forcing an iCloud install, iReSign executes Apple's x86_64 CoreADI locally inside an embedded icicle-vm sandbox. Custom v3 servers remain optional in Advanced Settings.",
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
      privacyMeta: "Last updated November 30, 2026 · Version 0.1.0 · App identifier dev.iresign.desktop",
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
        "%LOCALAPPDATA%\\dev.iresign.desktop\\ (or the virtualized Store path %LOCALAPPDATA%\\Packages\\socialmediamisha.iReSign_x8zzqdmse75jt\\LocalCache\\Local\\dev.iresign.desktop\\, or a data\\ directory beside portable iReSign.exe) stores only tracked renewal metadata (renewal.json), approved .ipa snapshots, UI language (language.json), install effect state, and CoreADI caches.",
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
