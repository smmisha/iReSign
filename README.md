# iReSign

Самостоятельная утилита для Windows (x64), позволяющая подписывать и устанавливать `.ipa`-приложения на iPhone через личный Apple Account и автоматически продлевать их до истечения 7-дневного бесплатного сертификата.

- **Microsoft Store:** https://apps.microsoft.com/detail/9nnp62g8mcjc (`9NNP62G8MCJC`)
- **Идентификатор приложения:** `dev.iresign.desktop`
- **Пространство Windows Credential Manager:** `dev.iresign.desktop.v1`
- **Сайт и политика конфиденциальности:** https://smmisha.github.io/iReSign/ · [Политика конфиденциальности](https://smmisha.github.io/iReSign/privacy.html)
- **Релизы на GitHub:** https://github.com/smmisha/iReSign/releases
- **Лицензия кода приложения:** MIT (основано на потоках `iloader` / `isideload`)

## Возможности

- **Встроенный локальный Anisette (`macadi.rs`):** эмуляция macOS `CoreADI` 4.19 (`x86_64`) в песочнице `icicle-vm` без установки iCloud и без сторонних Anisette-серверов. Подробности: [ANISETTE.md](ANISETTE.md).
- **Безопасное хранение сессий:** пароль и код 2FA используются только в памяти; опциональная сессия для автопродления хранится исключительно в защищённом хранилище Windows (`Windows Credential Manager`), без текстовых резервных файлов.
- **Автопродление в фоне:** отслеживает срок provisioning-профиля и переподписывает выбранные `.ipa` по USB или Wi-Fi-синхронизации, сворачивается в системный трей и поддерживает автозапуск Windows (`HKCU\...\Run\iReSign` для NSIS/переносимой сборки и `StartupTask` для Microsoft Store MSIX).
- **Локализация (`ru` / `uk` / `en`):** автоматический выбор по языку Windows (включая `ru-UA` → `ru`, `uk-UA` → `uk`, прочие → `en`), переключатель в шапке окна (`language.json`), перевод трея, ошибок, CLI (`--lang ru|uk|en` / `IRESIGN_LANG`) и NSIS-установщика (`English`, `Russian`, `Ukrainian`).
- **Дружелюбный интерфейс и защита от ошибок:** пошаговый онбординг, подсказки при отсутствии драйвера Apple Devices / iTunes, чек-лист готовности установки, кнопка показа/скрытия пароля, памятка по включению режима разработчика и доверия на iOS.

## Сборка и документация

- Инструкция сборки и CLI-диагностики: [app/BUILD.md](app/BUILD.md)
- Подготовка к Microsoft Store (MSIX): [STORE.md](STORE.md)
- Политика обработки данных: [app/PRIVACY.md](app/PRIVACY.md)
- Порядок первого запуска и автопродления: [FIRST-RUN.md](FIRST-RUN.md)
- Устройство встроенного и внешнего Anisette: [ANISETTE.md](ANISETTE.md)
- План разработки и требования: [PLAN.md](PLAN.md)
