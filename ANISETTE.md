# Anisette для iReSign

Anisette нужен для входа в Apple Account, получения токена разработчика и подписи.
В iReSign есть два режима:

1. **Встроенный** — основной. Работает локально на этом компьютере через
   эмулируемый macOS `CoreADI` 4.19 (`macadi.rs` в песочнице `icicle-vm`).
   Устанавливать iCloud для Windows или запускать сторонние серверы не нужно.
2. **Свой Anisette-сервис** — адрес внешнего/локального v3-сервиса, который вводит
   пользователь.

## Встроенный Anisette (macOS CoreADI в `icicle-vm`)

### Как это работает

- При первом запуске встроенного режима `iReSign` скачивает с CDN Apple
  (`https://secure-appldnld.apple.com/.../iTunes12.8.3.dmg`) ровно 3,47 МБ
  диапазона (`Range` GET), извлекает из `cpio`+fat Mach-O срез `CoreADI.x86_64`,
  проверяет два SHA-256 и кэширует его в подпапке `mac-coreadi\CoreADI.x86_64`
  каталога данных приложения.
- Встроенные определения процессора Ghidra (`x86-sleigh.zip`, Apache-2.0)
  распаковываются в `sleigh-x86\` и проверяются по `.stamp`.
- Код `CoreADI.x86_64` исполняется в чистом Rust-эмуляторе `icicle-vm` с
  синтетическим macOS userland; клиент представляется Apple как Mac
  (`<MacBookAir10,1> <Mac OS X;27.3;26C5035r> <com.apple.AuthKit/1 (com.apple.akd/1.0)>`).
  Идентичность можно переопределить в разделе «Расширенные настройки Anisette».

### Как включить

Встроенный локальный режим активен по умолчанию. При необходимости выбрать внешний сервер можно в блоке **«Дополнительные настройки Anisette»**.

### Проверка

```powershell
.\iReSign\iReSign.exe --check-anisette builtin
.\iReSign\iReSign.exe --check-anisette-login builtin
```

- Первая команда при необходимости докачивает/проверяет `CoreADI.x86_64` и
  выполняет провижининг у Apple (`{"provisioned":true,"reachable":true}`).
- Вторая начинает вход для несуществующего аккаунта `iresign-check@example.invalid`.
  Ожидается `{"appleCode":-20970,"machineAccepted":true}`: Apple приняла машину и
  отклонила только аккаунт (без `-80045`). Не запускайте чаще раза в 30 секунд.

### Что и где хранится

| Что | Где |
|---|---|
| Состояние эмулированного macOS CoreADI и виртуальных `adi-*.pb` | Windows Credential Manager, запись `mac-adi-state-v1.dev.iresign.desktop.v1` |
| Идентификатор устройства и привязка к провижинингу | Windows Credential Manager, запись `coreadi_identity.dev.iresign.desktop.v1` |
| Кэш `CoreADI.x86_64` и `sleigh-x86` | `data\` рядом с `iReSign.exe` (в переносимом режиме) или `%LOCALAPPDATA%\dev.iresign.desktop\` |

### Сеть

- На первом старте (один раз при отсутствии кэша): `secure-appldnld.apple.com` (3,47 МБ payload из `iTunes12.8.3.dmg`).
- Далее наружу — только к `gsa.apple.com` (провижининг, ресинхронизация, вход, токены).
- Одноразовые OTP-коды передаются внутри процесса через `127.0.0.1` на случайном
  порту с одноразовым секретным путём.

### Сброс состояния

В UI в блоке «Расширенные настройки Anisette» есть кнопка **«Сбросить состояние Anisette»**
(встроенный / оба режима). Через командную строку при необходимости можно удалить
записи `mac-adi-state-v1.dev.iresign.desktop.v1` и `coreadi_identity.dev.iresign.desktop.v1`
в Windows Credential Manager.

## Свой Anisette-сервис

Удалённый адрес — только HTTPS, без логина, query и fragment. По HTTP
допускается только loopback (`127.0.0.1`, `localhost`, `[::1]`).

### Почему старые пути (WSL Android и Windows CoreADI64.dll) удалены / не работают

1. **WSL `anisette-v3-server` (Android CoreADI):** с 12 октября 2026 Apple
   детерминированно отклоняет Android-машины кодом **`-80045`** до проверки пароля.
2. **Windows `CoreADI64.dll` из iCloud для Windows:** вход проходит, но с
   19 ноября 2026 Apple отклоняет запрос токена Xcode (`com.apple.gs.xcode.auth`)
   кодом **`-80046`** для Windows-идентичности и **`-22410`** при попытке выдать
   Windows-данные Anisette за Mac. Оба пути не работают даже периодически, поэтому
   загрузчик Windows `CoreADI64.dll` удалён из кода.
