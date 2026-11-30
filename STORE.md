# Подготовка iReSign к публикации в Microsoft Store (MSIX)

Этот документ описывает сборку, проверку и настройки подачи пакета `.msix` в **Partner Center**. Публичная карточка в Microsoft Store: https://apps.microsoft.com/detail/9nnp62g8mcjc (`9NNP62G8MCJC`). Наличие локального `.msix` и прохождение автоматической валидации не гарантируют автоматического одобрения последующих обновлений — каждую отправку проверяет модерация Microsoft Store.

## 1. Почему для Microsoft Store выбран MSIX

- Обычный NSIS `.exe` из GitHub Releases подходит для прямой установки и не имеет EV/OV Authenticode-подписи издателя.
- Для **MSIX** покупать отдельный сертификат подписи кода не нужно: Microsoft автоматически переподписывает сертифицированный пакет своим доверенным Store-сертификатом после прохождения проверки.
- Внутри MSIX-контейнера `iReSign`:
  - использует нативный `Windows.ApplicationModel.StartupTask` (`TaskId="iReSignAutostart"`, параметр `--autostart`) вместо записи в `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`;
  - перенаправляет записи `%LOCALAPPDATA%\dev.iresign.desktop\` в изолированный `LocalCache\Local\dev.iresign.desktop\` без мусора при удалении;
  - продолжает использовать `Windows Credential Manager` (`dev.iresign.desktop.v1`) и приватный WebView2 (`incognito: true`).

## 2. Идентификаторы Partner Center (обязательно перед подачей)

Значения из **Partner Center → Управление продуктами → Просмотр удостоверения продукта**:

- **Package/Identity/Name:** `socialmediamisha.iReSign`
- **Package/Identity/Publisher:** `CN=D800CEBB-A019-4986-94AF-D4063AC04D7A`
- **Package/Properties/PublisherDisplayName:** `socialmediamisha`
- **Package Family Name (PFN):** `socialmediamisha.iReSign_x8zzqdmse75jt`
- **Store Product ID:** `9NNP62G8MCJC`

Эти значения уже заданы по умолчанию в `scripts/build-msix.ps1`.

## 3. Сборка MSIX-пакета

Требуются установленные Visual Studio C++ Build Tools (MSVC), Node.js/npm, Rust и Windows 10/11 SDK (`makeappx.exe`, `makepri.exe`, `signtool.exe`).

```powershell
# Перейти в корень репозитория и пересобрать Release + MSIX с параметрами по умолчанию
Set-Location M:\Projectorium\iReSign
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\build-msix.ps1 -Rebuild
```

Результат по умолчанию сохраняется в `dist-msix\iReSign_<Major.Minor.Build.0>_x64.msix` (`4`-компонентная версия обязательна для MSIX).

Для локального тестирования установки (sideloading) без Partner Center можно передать `-SelfSign` (подпишет временным локальным test-сертификатом) или `-CertThumbprint <THUMBPRINT>`. **Перед загрузкой в Partner Center соберите чистый `.msix` без `-SelfSign` или подпишите реальным доверенным сертификатом, если портал этого требует.**

## 4. Локальная проверка Windows App Certification Kit (WACK)

Перед отправкой в Partner Center рекомендуется прогнать локальную проверку (требует установленный MSIX или подписанный пакет в интерактивной сессии с правами администратора):

```powershell
# Путь к WACK в Windows 10/11 SDK:
"C:\Program Files (x86)\Windows Kits\10\App Certification Kit\appcert.exe"
```

## 5. Анкета Partner Center (готовые значения)

- **Display Name:** `iReSign`
- **Website:** `https://smmisha.github.io/iReSign/`
- **Support contact / Issues URL:** `https://github.com/smmisha/iReSign/issues`
- **Privacy Policy URL (Policy 10.5):** `https://smmisha.github.io/iReSign/privacy.html`
- **Age Rating (Policy 11.11):** заполнить анкету IARC в Partner Center (утилита разработчика, без насилия, азартных игр, встроенных покупок и рекламы).
- **Языки пакета (`<Resources>` в манифесте) и локализация карточки Store:**
  - `en-US` (English)
  - `ru-RU` (Русский (Россия) — в Microsoft Store отдельная витрина `ru-UA` отсутствует; русскоязычная витрина задаётся через `Русский (Россия)` / `ru-RU`, при этом внутри приложения Windows-локаль `ru-UA` автоматически включает русский интерфейс)
  - `uk-UA` (Українська)
- **Capabilities в `AppxManifest.xml` и обоснование для ревью (если спросит анкета):**
  - `internetClient` — прямые запросы к серверам Apple (`gsa.apple.com`, `developerservices2.apple.com`, `secure-appldnld.apple.com`) для входа, получения сертификатов разработчика, профилей и загрузки `CoreADI`.
  - `privateNetworkClientServer` — подключение к локальному процессу `usbmuxd` (`127.0.0.1:27015`) и опциональному локальному/LAN серверу Anisette, указанному пользователем.
  - `rescap:runFullTrust` — классическое настольное Tauri/Rust-приложение; требуется для работы нативных Windows USB/usbmuxd-сокетов, `Windows Credential Manager`, песочницы `icicle-vm` (`CoreADI`) и `StartupTask` в фоновом режиме трея.

## 6. Что важно написать в «Notes for certification» (при подаче)

Ревьюеры Microsoft Store часто проверяют зависимости сторонних драйверов и назначение приложения (Policy 10.2 / 7.20):

```text
iReSign is a developer utility for Windows that signs user-provided .ipa packages using the user's own Apple Account / Apple Developer signing certificates and installs them onto the user's USB/Wi-Fi paired iOS device.

Prerequisites for device detection & installation:
- Apple Devices app (Microsoft Store) or iTunes for Windows / Apple Mobile Device Support must be installed on the test PC for iOS USB/usbmuxd transport.
- A valid Apple Account and an unlocked iOS device with Developer Mode enabled are required to sign and install an .ipa end-to-end.
- No publisher backend account is needed: users sign in locally with their own Apple ID (credentials are processed in memory only; optional session tokens use Windows Credential Manager).
- The app can launch and pass diagnostics / UI inspection without an iPhone connected (it will display a clear prompt to connect an iPhone and install Apple Mobile Device Support if missing).
```

## 7. Известные риски модерации Microsoft Store

1. **Зависимость от стороннего софта Apple (Policy 10.1 / 7.20):** модератор может запросить пояснение или временно отклонить подачу, если на тестовой машине не установлен Apple Devices / iTunes — текст в `Notes for certification` выше заранее объясняет, как проверять UI и почему без драйвера Apple показана подсказка, а не ошибка.
2. **Ограниченная возможность `rescap:runFullTrust`:** в Partner Center при первой подаче нужно короткое обоснование `runFullTrust` (см. раздел 5).
3. **Эмуляция `CoreADI` из CDN Apple и подпись `.ipa`:** модераторы Store проверяют легальность/описание инструмента разработки. В карточке и на сайте явно указано, что программа предназначена для собственных `.ipa`-сборок и тестирования на своих устройствах под лицензией MIT без обхода DRM и без серверов издателя.
