[English](../actions.md) | **Русский**

# Экшены и визуальные шаблоны

Все 13 экшенов объявлены в [`plugin/manifest.json`](../../plugin/manifest.json) под UUID плагина `app.twir.streamdeck` с двумя важными флагами:

- `"DisableAutomaticStates": true` — `twir-deck-render` сам рисует всю поверхность кнопки (нативный заголовок хоста очищается, чтобы он никогда не перекрывал SVG-типографику).
- `"SupportedInMultiActions": true` — любой экшен можно включать в цепочки Multi-Actions в Elgato Stream Deck или OpenDeck (например, одним нажатием переключить сцену в OBS и запустить BRB-таймер в Twir).

> Ищете готовые рецепты «скопировал и настроил»? Смотрите **[Книгу примеров и рецептов](./examples.md)**.

## Справочник экшенов

| Экшен                                      | UUID                                   | Контроллеры      | Короткое нажатие                                         | Долгое нажатие (`long_press_ms`)                       | Поворот / Нажатие энкодера             |
| ------------------------------------------ | -------------------------------------- | ---------------- | -------------------------------------------------------- | ------------------------------------------------------ | -------------------------------------- |
| **Live Stats KPI**                         | `app.twir.streamdeck.dashboard-stats`  | Keypad           | Принудительно обновить статистику                        | То же самое                                            | —                                      |
| **BRB Timer**                              | `app.twir.streamdeck.brb`              | Keypad           | Запустить/остановить BRB (живой отсчёт `MM:SS`)          | Принудительный `brb_stop` (если `long_press_stops`)    | —                                      |
| **Song Requests**                          | `app.twir.streamdeck.song-requests`    | Keypad, Encoder  | Выполнить выбранный `mode`                               | `long_press_mode` (по умолчанию в пресете: `skip`)     | Громкость `±volume_step` / Play-Pause  |
| **TTS Control**                            | `app.twir.streamdeck.tts`              | Keypad, Encoder  | `toggle_enabled` / `toggle_auto_read` / `volume_up/down` | `long_press_mode` (по умолчанию: `toggle_auto_read`)   | Громкость TTS `±volume_step` / Toggle  |
| **Stream Info Preset**                     | `app.twir.streamdeck.stream-info`      | Keypad           | Применить название и/или категорию (`PATCH stream-info`) | То же самое                                            | —                                      |
| **Donation Goal**                          | `app.twir.streamdeck.donation-goal`    | Keypad, Encoder  | Прибавить `+step` к активной цели                        | Вычесть `-step` (если `long_press_subtracts`)          | `±step` за тик / Прибавить `+step`     |
| **End Credits Roll**                       | `app.twir.streamdeck.end-credits`      | Keypad           | Запустить финальные титры (`end-credits/roll`)           | То же самое                                            | —                                      |
| **Alert Box**                              | `app.twir.streamdeck.alert-box`        | Keypad           | Вкл/выкл Alert Box или отправить тестовый алерт          | Живой тестовый алерт (если `long_press_preview`)       | —                                      |
| **Giveaway**                               | `app.twir.streamdeck.giveaway`         | Keypad           | Старт/стоп розыгрыша (или выбор победителя)              | Выбрать победителя (`choose-winners`)                  | —                                      |
| **Event / Command / Timer / Keyword Toggle** | `app.twir.streamdeck.toggle`         | Keypad           | Переключить выбранный Event, Command, Timer или Keyword  | То же самое                                            | —                                      |
| **Variable Counter / Script**              | `app.twir.streamdeck.variable`         | Keypad, Encoder  | `increment` / `decrement` / `set_value` / `evaluate_script` | Сброс в `0` (если `long_press_reset: true`)         | `±step` за тик / Выполнить `mode`      |
| **Dudes Safe Mode**                        | `app.twir.streamdeck.dudes-safe-mode`  | Keypad           | Переключить Safe Mode (ON / OFF)                         | То же самое                                            | —                                      |
| **Custom Twir REST Action**                | `app.twir.streamdeck.custom-api`       | Keypad           | Отправить произвольный авторизованный REST-запрос Twir   | То же самое                                            | —                                      |

### Подробности `ActionConfig` (`crates/twir-deck-core/src/slot.rs`)

- **`dashboard_stats`** — `metric`: `viewers` | `uptime` | `followers` | `messages` | `subs` | `emotes`. Получает живые обновления по GraphQL-подписке `dashboardStats` (с резервным опросом `GET /v1/dashboard/stats`). Числа `>= 10,000` форматируются компактно (`12.4K`, `1.2M`).
- **`brb`** — `minutes` (по умолчанию `5`), `text` (по умолчанию в пресете `"AFK FOR"`), `long_press_stops` (`true`). Инициализируется через `GET /v1/channels/overlays/brb/state`, получает мгновенные события `overlaysBeRightBackStart` / `overlaysBeRightBackStop` и каждую секунду локально пересчитывает отсчёт `MM:SS` (или `+MM:SS` при превышении) без сетевого трафика.
- **`song_requests`** — `mode`: `play_pause` | `skip` | `play_next` | `volume_up` | `volume_down` | `clear_queue` | `current_track`; `volume_step` (`10`); `long_press_mode` (`Option<SongRequestMode>`). Живые обновления приходят через `songRequestPlaybackState`, `songRequestQueueUpdated` и `nowPlayingCurrentTrack`.
- **`tts_control`** — `mode`: `toggle_enabled` | `toggle_auto_read` | `volume_up` | `volume_down`; `volume_step` (`10`); `long_press_mode` (по умолчанию в пресете `toggle_auto_read`). Работает через `GET`/`PATCH /v1/channels/overlays/tts` + подписку `overlaysTTS`.
- **`stream_info_preset`** — `platform`: `twitch` | `kick` | `vk_video_live`; `title`; `category_id`; `category_name`. Применяет пресет через `PATCH /v1/channels/stream-info` и подсвечивается как `Active`, когда `dashboardStats` сообщает совпадающие название и категорию.
- **`donation_goal`** — `step` (строка с десятичным числом, по умолчанию `"5"`), `long_press_subtracts` (`true`). Рисует живую шкалу `TemplateKind::Progress`, обновляемую через `overlaysDonationGoal`.
- **`end_credits`** — без параметров; читает статус включения (`GET /v1/channels/overlays/end-credits`) и запускает титры (`POST /v1/channels/overlays/end-credits/roll`).
- **`alert_box`** — `alert_box_id`, `alert_box_name`, `mode`: `toggle_enabled` | `preview`, `event_type` (по умолчанию `"FOLLOW"`), `long_press_preview` (`true`). Переключается через `PATCH /v1/alert-boxes/{id}` и отправляет живые тестовые превью через `POST /v1/alert-boxes/{id}/preview` с `deliver_to_overlay: true`.
- **`giveaway`** — `giveaway_id` (пусто = последний розыгрыш канала), `giveaway_name`, `mode`: `toggle_start_stop` | `choose_winner`, `long_press_choose_winner` (`true`). Отображает живой счётчик участников из `GET /v1/giveaways/{id}/participants` и `giveawaysParticipants`.
- **`toggle_resource`** — `target_kind`: `event` | `command` | `timer` | `keyword`; `target_id` (UUID, выбираемый из выпадающих списков Studio); `target_name`. Для команд, таймеров и ключевых слов использует безопасное чтение-изменение-запись (read-modify-write), чтобы не затереть остальные поля в Twir.
- **`variable`** — `mode`: `increment` | `decrement` | `set_value` | `evaluate_script`; `variable_id`; `variable_name`; `step` (`1`); `set_value`; `script` (JS-код для `POST /v1/variables/evaluate`); `long_press_reset` (`bool`, по умолчанию в пресете `true`).
- **`dudes_safe_mode`** — без параметров; читает `GET /v1/channels/overlays/dudes/policy` и переключает `safe_mode`.
- **`custom_api`** — `method` (`GET`/`POST`/`PUT`/`PATCH`/`DELETE`), `path` (например, `/v1/events`), `body_json` (опциональное JSON-тело), `value_json_path` — извлекает скалярное значение из JSON-ответа через JSON Pointer (`/data/viewers`) или точечную нотацию (`$.data.items.0.title`).

## Визуальные шаблоны (`TemplateKind`)

Выбираются в поле `visual.template` (`crates/twir-deck-render/src/templates.rs`):

| Шаблон       | Назначение                                                                               |
| ------------ | ---------------------------------------------------------------------------------------- |
| `icon_label` | Иконка + основная подпись + дополнительный подзаголовок + угловой бейдж (универсальный)  |
| `toggle`     | Переключатель-капсула ON/OFF с акцентной подсветкой, иконкой, подписью и живым статусом  |
| `counter`    | Крупное число или короткое значение (`primary_value`) + подпись, подзаголовок и иконка   |
| `progress`   | Горизонтальная шкала прогресса (`runtime.progress` в `0.0..=1.0`) для целей, громкости, таймеров |
| `custom_svg` | Полностью произвольная SVG-разметка (`visual.custom_svg`) с подстановкой `{{placeholder}}` |

## Состояния кнопок и палитры по умолчанию (`ButtonStateKind`)

Каждая кнопка рендерится в одном из 5 состояний. Для любого состояния можно переопределить `bg_color`, `bg_gradient_end`, `accent_color`, `text_color`, `border_color`, `icon`, `label` и `subtitle` в `visual.states.<state>`:

| Состояние | Когда активно                                      | Градиент фона           | Акцент / Рамка         |
| --------- | -------------------------------------------------- | ----------------------- | ---------------------- |
| `idle`    | Обычное неактивное состояние                       | `#181B24` → `#11131A`   | `#7C6CFF` / `#2B3142`  |
| `active`  | Включено / играет / стрим онлайн / запущен BRB     | `#221C44` → `#14112B`   | `#2EE59D`              |
| `offline` | Нет входа в Twir или эндпоинт вернул `404`         | `#17181C` → `#121316`   | `#5E6472` / `#272A33`  |
| `loading` | Выполняется запрос / операция                      | `#1D2230` → `#141824`   | `#F5B841`              |
| `error`   | Ошибка API или конфигурации                        | `#32151A` → `#1F0D11`   | `#FF5C72`              |

## Переменные-плейсхолдеры (`{{placeholder}}`)

Подставляются внутри `label`, `subtitle`, `badge` и `custom_svg`. Неизвестные плейсхолдеры заменяются на пустую строку, чтобы сырой синтаксис `{{...}}` никогда не засорял маленькую клавишу, а все значения проходят XML-экранирование (`xml_escape`).

| Плейсхолдер                 | Экшен                | Примеры значений                 |
| --------------------------- | -------------------- | -------------------------------- |
| `{{brb.status}}`            | BRB Timer            | `OFF`, `04:30`, `+00:12`         |
| `{{brb.remaining}}`         | BRB Timer            | `04:30`, `5m`                    |
| `{{brb.minutes}}`           | BRB Timer            | `5`                              |
| `{{song.title}}`            | Song Requests        | `Lofi Beats`, `No track`         |
| `{{song.artist}}`           | Song Requests        | `FM-84`                          |
| `{{song.volume}}`           | Song Requests        | `65`                             |
| `{{song.status}}`           | Song Requests        | `PLAY`, `PAUSE`, `NOW`, `IDLE`   |
| `{{song.queue}}`            | Song Requests        | `3`                              |
| `{{tts.status}}`            | TTS Control          | `ON`, `OFF`                      |
| `{{tts.auto_read}}`         | TTS Control          | `AUTO ON`, `AUTO OFF`            |
| `{{tts.volume}}`            | TTS Control          | `75`                             |
| `{{tts.voice}}`             | TTS Control          | `en-US`                          |
| `{{stream.title}}`          | Stream Info Preset   | Текущее название стрима          |
| `{{stream.category}}`       | Stream Info Preset   | `Just Chatting`                  |
| `{{stream.status}}`         | Stream Info Preset   | `ACTIVE`, `APPLY`, `APPLIED`     |
| `{{goal.title}}`            | Donation Goal        | `New Mic`                        |
| `{{goal.current}}`          | Donation Goal        | `65`                             |
| `{{goal.target}}`           | Donation Goal        | `100`                            |
| `{{goal.currency}}`         | Donation Goal        | `USD`                            |
| `{{goal.percent}}`          | Donation Goal        | `65%`                            |
| `{{credits.status}}`        | End Credits          | `READY`, `ROLLING`, `DISABLED`   |
| `{{credits.title}}`         | End Credits          | Заголовок оверлея титров         |
| `{{alertbox.name}}`         | Alert Box            | `Main Alerts`                    |
| `{{alertbox.status}}`       | Alert Box            | `LIVE`, `MUTED`, `SENT FOLLOW`   |
| `{{giveaway.name}}`         | Giveaway             | `!join`                          |
| `{{giveaway.status}}`       | Giveaway             | `ACTIVE`, `STOPPED`, `WINNER`    |
| `{{giveaway.participants}}` | Giveaway             | `42`                             |
| `{{giveaway.winner}}`       | Giveaway             | `Alice`                          |
| `{{dudes.safe_mode}}`       | Dudes Safe Mode      | `SAFE ON`, `OFF`                 |
| `{{target.name}}`           | Resource Toggle      | Имя Event/Command/Timer/Keyword  |
| `{{target.state}}`          | Resource Toggle      | `ON`, `OFF`, `SETUP`, `404`      |
| `{{var.name}}`              | Variable             | `deaths`                         |
| `{{var.value}}`             | Variable             | `42`                             |
| `{{custom.value}}`          | Custom API           | Извлечённое JSON-значение или `OK` |
| `{{stats.viewers}}`         | Live Stats           | `142`                            |
| `{{stats.uptime}}`          | Live Stats           | `1h35m`, `OFF`                   |
| `{{stats.live}}`            | Live Stats           | `LIVE`, `OFFLINE`                |
| `{{stats.followers}}`       | Live Stats           | `3500`                           |
| `{{stats.messages}}`        | Live Stats           | `912`                            |
| `{{stats.subs}}`            | Live Stats           | `48`                             |
| `{{stats.emotes}}`          | Live Stats           | `230`                            |
| `{{stats.title}}`           | Live Stats           | Название стрима                  |
| `{{stats.category}}`        | Live Stats           | Категория / игра стрима          |
| `{{status}}`                | Любой (offline)      | `SIGN IN`                        |
| `{{error}}`                 | Любой (error)        | Последнее сообщение об ошибке    |

## Встроенные векторные иконки

Определены в `crates/twir-deck-render/src/icons.rs` (21 чёткая монохромная иконка `24×24`, окрашиваемая в акцентный цвет текущего состояния; псевдонимы указаны в скобках):

`twir`, `bolt`, `clock` (`brb`), `play_pause` (`music`), `play`, `pause`, `skip` (`next`), `volume_up` (`volume`), `volume_down`, `mic` (`tts`), `tag` (`stream_info`, `broadcast`), `target` (`goal`), `film` (`credits`), `bell` (`alert`), `gift` (`giveaway`), `trash` (`clear`), `shield` (`safe`, `dudes`), `toggle` (`power`), `hash` (`counter`, `variable`), `code` (`api`, `terminal`), `chart` (`stats`).

### Замечания по `custom_svg`

При `visual.template = "custom_svg"` рендерер берёт разметку из `visual.custom_svg`, подставляет XML-экранированные значения `{{placeholder}}` и растеризует SVG через `resvg`. Используйте `viewBox="0 0 144 144"` и локальные системные шрифты (без внешних `@import` URL). Для формата `ImageFormat::JpegRotated180` (используемого в будущих прямых USB HID адаптерах) итоговое изображение автоматически поворачивается на 180°.
