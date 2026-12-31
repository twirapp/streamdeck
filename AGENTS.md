# PROJECT KNOWLEDGE BASE

**Stack:** Rust (edition 2024), Cargo workspace (`twir-deck-core`, `twir-deck-render`, `twir-deck-server`, `twir-deck-openaction`), `openaction` 2.8, `axum` 0.8, `reqwest` (`rustls-tls`), `tokio-tungstenite` (`rustls-tls-webpki-roots`), `resvg` + `tiny-skia` + `image`.
Нулевые внешние рантаймы (никакого Python/Node.js в поставке `.sdPlugin`).

## КАРТА РЕПОЗИТОРИЯ

| Область                        | Где смотреть                                                                   |
| ------------------------------ | ------------------------------------------------------------------------------ |
| Конфиг, пути и URL Twir        | `crates/twir-deck-core/src/config.rs` (`AppConfig`, `ConfigStore`, `TwirEndpoints`) |
| OAuth 2.1 + PKCE + rotation    | `crates/twir-deck-core/src/oauth.rs` (`OAuthManager`, `TokenStorage`)          |
| Twir REST-клиент               | `crates/twir-deck-core/src/api.rs` (`TwirClient`, `extract_json_path`)         |
| Realtime GraphQL WS подписки   | `crates/twir-deck-core/src/realtime.rs` (`RealtimeHandle`, `RealtimeTopic`, `RealtimeEvent`) |
| Модель слота, кэш и нажатия    | `crates/twir-deck-core/src/slot.rs` (`SlotConfig`, `SlotFrameCache`, `PressDetector`) |
| Исполнитель действий и live кэш| `crates/twir-deck-core/src/executor.rs` (`ActionEngine`)                       |
| SVG-рендерер, шаблоны, иконки  | `crates/twir-deck-render/src/{lib.rs,templates.rs,icons.rs}`                   |
| Локальный HTTP API и студия    | `crates/twir-deck-server/src/lib.rs`, `crates/twir-deck-server/static/index.html` |
| OpenAction бинарник и экшены   | `crates/twir-deck-openaction/src/{main.rs,actions.rs,presets.rs}`              |
| Генератор статических иконок   | `crates/twir-deck-openaction/src/bin/render_icons.rs`                          |
| Манифест `.sdPlugin` и PI      | `plugin/manifest.json`, `plugin/propertyInspector/index.html`, `plugin/icons/` |
| Скрипт установки в OpenDeck    | `scripts/install-opendeck.sh`                                                  |
| Документация                   | `docs/{getting-started,configuration,architecture,actions,api,backlog,DESIGN}.md` |

## АРХИТЕКТУРНЫЙ КОНТРАКТ

Инварианты, не стиль (подробности — `docs/architecture.md`):

1. **Направление зависимостей крейтов:**
   - `twir-deck-core` — чистый домен, **не знает** про OpenAction, HTTP-сервер, SVG-рендер и конкретное железо.
   - `twir-deck-render` → `twir-deck-core` (только `slot`-типы).
   - `twir-deck-server` → `twir-deck-core` + `twir-deck-render`.
   - `twir-deck-openaction` → `twir-deck-core` + `twir-deck-render` + `twir-deck-server` (composition root).
2. **Безопасность кода:** `unsafe_code = "forbid"` на уровне workspace (`Cargo.toml`); без `unwrap()`/`expect()` в продакшен-путях (возвращать `CoreError` / `RenderError` / `anyhow::Result`).
3. **OAuth refresh-token rotation:** Twir отзывает всю семью токенов при повторном предъявлении уже ротированного `refresh_token`. Любой refresh (из REST или WS) обязан проходить через single-flight `refresh_lock` в `OAuthManager` с перепроверкой токена под мьютексом и атомарным сохранением на диск **до** отпускания лока.
4. **Атомарная приватная запись состояния:** `config.json` и `tokens.json` пишутся только через `atomic_write_private` (temp-файл → `0600` на Unix → `sync_all` → `rename`). Секретные токены никогда не отдаются в `AuthStatus`, `/api/status`, логи или Property Inspector. Устаревшие/удалённые типы слотов в `config.json` безопасно пропускаются при чтении (`deserialize_slots_lenient`).
5. **Единый источник пресетов и экшенов:** каждый OpenAction экшен поддерживается синхронно в:
   - `ActionConfig` (`crates/twir-deck-core/src/slot.rs`) + `ActionEngine` (`executor.rs`) + `RealtimeTopic` (`realtime.rs`, если есть подписка);
   - `presets.rs` (`UUID_*`, `ALL_ACTION_UUIDS`, `default_config_for_uuid`);
   - `actions.rs` (`define_twir_action!`) + `main.rs` (`openaction::register_action`);
   - `bin/render_icons.rs` + `plugin/manifest.json` (`SupportedInMultiActions: true`, `DisableAutomaticStates: true`);
   - `twir-deck-server` (`static/index.html`, `/api/resources/{kind}`, демо-переменные превью);
   - `docs/actions.md` и `docs/api.md`.
6. **Дедупликация кадров и XML-безопасность:** исходящие кадры кнопок фильтруются через `SlotFrameCache` по SHA-256 от `ButtonRenderInput`; пользовательский текст и цвета в SVG-шаблонах всегда проходят `xml_escape` и `sanitize_color`.
7. **Логи только в `stderr`:** `tracing_subscriber` пишет строго в `stderr`, чтобы не загрязнять `stdout` (в `--studio` режиме допускается стартовое сообщение).

## ПРОВЕРКИ И ИНВАРИАНТЫ

| Инвариант                                              | Чем проверяется                                                     |
| ------------------------------------------------------ | ------------------------------------------------------------------- |
| Нет `unsafe`, предупреждений clippy и нарушений стиля  | `cargo fmt --all --check` и `cargo clippy --workspace --all-targets -- -D warnings` |
| Single-flight OAuth refresh (нет гонки/отзыва семьи)   | `cargo test -p twir-deck-core oauth::tests`                         |
| GraphQL WS auth, ping/pong, reconnect и polling fallback| `cargo test -p twir-deck-core realtime::tests`                     |
| `TwirClient`, `ActionEngine`, `SlotFrameCache`, нажатия | `cargo test -p twir-deck-core`                                      |
| Валидный PNG, 180° JPEG, кэш кадров, иконки, XML-экранирование | `cargo test -p twir-deck-render`                            |
| Локальный HTTP API (`/api/status`, `/api/preview`, CRUD) | `cargo test -p twir-deck-server`                                  |
| Сборка `.sdPlugin` и генерация статических иконок      | `./scripts/install-opendeck.sh`                                     |

## КОМАНДЫ

```bash
cargo test --workspace                                      # Все юнит- и интеграционные тесты
cargo clippy --workspace --all-targets -- -D warnings       # Линт всего workspace
cargo fmt --all --check                                     # Проверка форматирования
./scripts/install-opendeck.sh                               # Release-сборка + иконки + установка в OpenDeck
BUILD_PROFILE=debug ./scripts/install-opendeck.sh           # Быстрая debug-установка в OpenDeck
cargo run -p twir-deck-openaction --bin twir-streamdeck-plugin -- --studio  # Автономная студия без OpenDeck
```

## GIT

- Conventional Commits (`feat:`, `fix:`, `docs:`, `refactor:`, `chore:`), без `Co-authored-by`.
- Не коммитить `target/`, `tokens.json`, локальные `config.json` и собранные `.sdPlugin`-бандлы.
- Приватный канонический репозиторий: `github.com/twirapp/streamdeck` (`origin`). Публиковать в `public` или пушить релиз-теги только по явному запросу.
