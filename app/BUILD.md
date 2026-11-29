# Сборка Windows-версии iReSign

Необходимы Node.js/npm, Rust MSVC и Visual Studio C++ Build Tools (Windows SDK,
MSVC, CMake). Если зависимостям нужен Perl, сценарий использует имеющийся Perl
из Git for Windows. Для сборки NSIS-установщика используется кэш NSIS в
`%LOCALAPPDATA%\tauri\NSIS` (при его отсутствии `tauri build` скачает NSIS).

Из каталога `signer` (или корня проекта):

```powershell
npm.cmd ci --ignore-scripts --prefix app
powershell -NoProfile -File scripts/build.ps1
```

Параметры сценария:

- `-DebugBuild` — собрать debug-бинарник вместо release;
- `-Bundle` — дополнительно собрать NSIS-установщик Windows (`target/release/bundle/nsis/iReSign_0.1.0_x64-setup.exe`, языки `English`, `Russian`, `Ukrainian`); PE-подпись издателя и MSIX/Store-пакет собираются отдельно через `scripts/build-msix.ps1` (см. [../STORE.md](../STORE.md)).

Интерфейс, трей и диагностический CLI поддерживают 3 языка: `ru` (Русский), `uk` (Українська), `en` (English). По умолчанию выбирается язык Windows (включая `ru-UA` → `ru`, `uk-UA` → `uk`, прочие → `en`), выбор в шапке сохраняется в `language.json`. Для CLI/запуска можно задать `--lang ru|uk|en` или переменную `IRESIGN_LANG`.

При наличии `signer/.tools/cargo` и `signer/.tools/rustup` сценарий использует
этот локальный Rust (PATH меняется только для процесса сборки).

После успешной сборки:

```powershell
app/src-tauri/target/release/iresign.exe --diagnostics
app/src-tauri/target/release/iresign.exe --check-frontend
app/src-tauri/target/release/iresign.exe --check-ipa "path\to\app.ipa"
app/src-tauri/target/release/iresign.exe --check-renewal
app/src-tauri/target/release/iresign.exe --check-session
app/src-tauri/target/release/iresign.exe --check-session-storage
app/src-tauri/target/release/iresign.exe --check-anisette builtin
app/src-tauri/target/release/iresign.exe --check-anisette-login builtin
```

Назначение диагностических команд:

- `--check-frontend` — наличие встроенных HTML/JS/CSS и приватный режим WebView;
- `--check-ipa` — разбор и SHA-256 локального IPA;
- `--check-renewal` — настройки, bundle ID, хеш UDID и сроки продления;
- `--check-session` — наличие сохранённой сессии в Windows Credential Manager;
- `--check-session-storage` — проверка записи/чтения/удаления фиктивной записи в отдельном пространстве `dev.iresign.desktop.v1.selftest`;
- `--check-anisette` — загрузка/инициализация `CoreADI` и провижининг (`builtin` или URL своего сервиса);
- `--check-anisette-login` — проба первого шага входа для заведомо несуществующего `iresign-check@example.invalid` (проверяет, принимает ли Apple машину без `-80045`).

Автозапуск включается переключателем в интерфейсе: в обычной сборке (NSIS / переносимый `.exe`) добавляет значение `iReSign` в `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` с флагом `--autostart`, а в пакете Microsoft Store (MSIX) управляет манифестным `StartupTask` (`iReSignAutostart`). В обоих случаях запуск при входе в систему сворачивается в системный трей.

Для проверок кода в среде MSVC:

```powershell
cargo fmt --manifest-path signer/app/src-tauri/Cargo.toml -- --check
cargo test --manifest-path signer/app/src-tauri/Cargo.toml --locked
cargo clippy --manifest-path signer/app/src-tauri/Cargo.toml --locked --all-targets -- -D warnings
npx.cmd --prefix signer/app tsc --noEmit
```
