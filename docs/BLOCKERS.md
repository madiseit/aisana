# BLOCKERS
T70.1 · 2026-12-19 · На AisanaTest 0.93.0 получен код сопряжения. ADB не видит устройств, тест ограничен loopback. Нужен тестовый Android для проверки первого нажатия. Мастер автоматически не открылся, повторный запуск заблокировала автопроверка из-за риска сброса.
## Состояние записей (T53.4, 2026-12-10)

Каждая запись ниже — одной строкой: закрыта (коммит или решение) или что ещё нужно и от кого. Тексты записей не менялись. «Документы» — долг описания в `/docs`, который дописывает архитектор (исполнитель `/docs` не правит).

| Запись | Состояние |
|---|---|
| M54 (0.81.0): распознавание и память «Только команды» | закрыто `47fa3b93`, `626af1f6` (замер — в конце файла). Остаётся без записи здесь: проверка на живом голосе — от владельца |
| T48.R3: DESIGN §10 и PROTOCOL §9 | п. 1 закрыт `cf6d6c82` (`voice_listen`: «Поговорить» и кольцо). Открыто: п. 2–4 — IPC списка «Мои фразы», «поле ответа → остров», `tray_open_settings` с целью — от архитектора (PROTOCOL §9) |
| D-1 Glass, контраст | закрыто `777a0961` (T13.12) |
| D-2 Glass, к/с на A57 | закрыто `38f4bff2` (T14.0), принято как есть |
| T14.9 `rotateLayout` и `apps` | закрыто: решение архитектора 2026-11-16, код не менялся |
| T14.10 нет S9 | закрыто: устарело, выпуски с 0.2.0 вышли |
| T14.10 поворот «хаотично» | закрыто `1b778a24` (T15.0) |
| Погода и стримерские виджеты | закрыто: M15 по решению 2026-11-16 |
| T15.4 формы наборов | закрыто: решение архитектора 2026-11-16 |
| Twitch и YouTube без документов | D-49 есть. Открыто: документы — `TwitchInfo`/`YoutubeInfo`, IPC `twitch_*`, `youtube_*` в PROTOCOL — от архитектора |
| Подсказки, диагностика, «Всегда разрешать», кнопки программы | Открыто: документы — `ContextItem`, `diagnose_connection`/`fix_firewall`, `AiRule`; подтвердить правило «Всегда разрешать» (безопасность) — от архитектора. Автообновление и TLS сделаны позже (T20.3, M18) |
| Контекст по заголовку окна (S16) | закрыто: запрет остаётся (решение 2026-11-21) |
| M18 два прочтения | закрыто: все пункты приняты 2026-11-21 |
| M21-1 `go_page` | закрыто: `voice.goto` подтверждено 2026-11-22 |
| M21-2 отказ `validate` → к ИИ | закрыто: подтверждено 2026-11-22 |
| M21-3 редирект Hugging Face | закрыто (`*.hf.co`, тест в `ai/download.rs`) |
| M21-4 распознавание дольше лимита | закрыто `c01cba2a` (T21.12) |
| T22.13 напоминания и списки на телефоне | закрыто `4c12ab7b` (T22.16) |
| T22.14 лист сводки, «сводка утром» | закрыто как отложенное (решение 2026-11-25). Открыто: вернуть ли в план — от владельца |
| T22.15 «Память» в окне | закрыто `05e6e881` (T22.17) |
| Окно диктовки T22.10 | закрыто `05e6e881` (T22.17) |
| T24.S lrclib.net в S18 | закрыто: внесено 2026-11-25 |
| T25.3 страница телефона | закрыто `ae03de4c` |
| T26.1 батарея телефона, погода с городом | закрыто: решения 2026-11-25 (T26.F.5, T26.F.6) |
| M27 ночной прогон, п. 1–6 | Открыто: запасной путь гида через модель экрана (п. 1), фокус-таймер режима (п. 4) — нужна задача от архитектора; п. 2 закрыт `2dec035d` (T30.5) |
| T28.4 «кнопка голосом» | Открыто: инструмента нет; нужна ли функция и в каком виде — от архитектора |
| T29.A аудит | закрыто `8f79939e` (T29.P): п. 1–9, 11; п. 10 (`cargo audit`) — только наблюдение |
| T29.P что иначе | Открыто: документы — заглушка значка, `dpapi:` в заголовках вебхука, `server.allowedHosts`, `stt-light` → теперь `stt-small`/`stt-base` (T54.2) — от архитектора |
| M30 (0.60.0) | Открыто: документы — `memory_top`, `ha` в §12.5, OCR-снимок, события UIA, `island_state.memory`, Home Assistant в S18 — от архитектора |
| T31.R (0.61.0) | Открыто: документы — IPC `mail_*`, `backup_*`, `save_problem_report`, `window_first_frame`; формат `.decka`; п. 3 мастер первого запуска (`wizardPlan.ts` не используется) — решение архитектора |
| T31.5 первый кадр окна ≤ 400 мс | Открыто: выбор из вариантов 1–3 — от архитектора (сейчас ~650 мс холодное, ~450 мс тёплое) |
| T32.1 слово не замерено | закрыто `3f761707` (T32.F, замер) |
| T32.R что проверено в 0.70.0 | закрыто: остров решён (запись «Решения архитектора по 0.70.1 / 0.71.0», `dad5abc8`) |
| T32.F нагрузка острова | закрыто `dad5abc8` (T34.4), compact ≈ 9 % принят |
| T32.F замер слова | закрыто: решения 2026-11-28; потом имя сменено на Aisana (M48) |
| T32.G «EC» у глобуса | закрыто до снимка от владельца (решение 2026-11-28) |
| T32.H.3 порция звука | закрыто (телефон шлёт по 2880 байт). Открыто: документы — `voice_chunk` ≤ 2880 в PROTOCOL — от архитектора |
| T33.1 Piper без GPL | закрыто `65497ea7` (T33.1), `24db05aa` (T33.1b). Открыто: документы — `reply_engine`, `reply_voices`, виды манифеста `tts-*` — от архитектора |
| T34.1 молчание слова | закрыто: причина найдена, тишина в командах — T35.1 |
| T34.2 «стоп» 0,5–0,7 с | закрыто: принято 2026-11-28 |
| T34.3 перевод не вставляется | Открыто: строки `transform … route= field=` из журнала владельца — от владельца |
| T34.4 compact ≈ 9 % | закрыто: принято 2026-11-28 |
| T35.S стабилизация 0.71.2 | закрыто: №5 `b6de2d7a` (T35.5), №4 и №7 `a727f631` (T35.6), №3 `eaa50fe5` (T36.1), №1–2 исправлены в T35.S. Открыто: №6 язык тихой установки `/S` — проверить владельцу (MANUAL_CHECKS 0.74.0) |
| T35.3 разрешения Claude Code из VS Code | закрыто: хук вызывается, причина — право телефона (ручная проверка 0.71.2) |
| T35.R находки 1–5 | закрыто: №1 `329c0e26` (T36.3), №2–5 по решениям 2026-11-29 |
| T35.9 и T35.10 | закрыто `520d5719`, `908de802`; «рация» — `e450b825` (T36.2) |
| Piper «да» владельца | закрыто `65497ea7` |
| T36.1–T36.3 что дописать | `show_desktop` и запуск по очереди в DATA_MODEL уже есть. Открыто: документы — `voice_start { hold? }` в PROTOCOL §3 — от архитектора |
| T36.4 «0 опасных» | закрыто: числа приняты (решения по 0.74.0); инструменты из списка частично сделаны в M52 (сон, блокировка, окно). Открыто: `media seek`, `brightness`, `help` голосом — нужна задача от архитектора |
| T36.5 `D:\aisana-test` | Открыто: удалить папку и два правила брандмауэра `AisanaTest` — владельцу (команды в записи) |
| T33.1 Piper — что иначе | закрыто: принято вместе с T33.1b. Открыто: документы (см. T33.1) |
| T36.4 (11 языков) | закрыто `8c9462dc`, `71440688` (T38.1) |
| T37.1 первые 10 минут | Открыто: «осталось скачать» в `VoiceStatus` (п. 2), подпись USB (п. 3), мастер и ссылка под QR (п. 5) — от архитектора; `allowPublic` по умолчанию (п. 4) — от владельца |
| T37.2 аудит безопасности | закрыто `5b8d66e7`, п. 3 — `9b257a56` (T38.3). Открыто: п. 1 длина кода / PAKE, п. 6 `allowPublic` — от архитектора и владельца (риск принят в S22) |
| T37.5 стабильность | закрыто: прогоны позже (T38.R, 0.74.0); тихая установка — ручная проверка |
| T37.R `fastlane` | Открыто: список изменений сборок, описание (сервисы в интернет) — до публикации в магазине, от владельца |
| T38.3 ключ `whisper-server` | закрыто: риск принят |
| T38.4 память слова | закрыто: не утечка |
| T38.1 невиданные фразы | закрыто: принято (решения по 0.74.0). Открыто: документы — блок `cues`, формат ответа модели — от архитектора |
| T38.R 0.74.0 | закрыто: решения 2026-11-30 |
| T45.1, T45.2, T45.3 замеры имени | закрыто: выбрано Aisana `5440d27e`, переименование M48 |
| T47.2 IPC тренировки | закрыто `70f67072` (PROTOCOL §9 «IPC M47») |
| T48.R светлая тема телефона | закрыто: темы нет и не будет (решение 2026-12-04) |
| T51.1 IPC «Не понял — научи» | закрыто `bcd8747f`, зарегистрировано `81fabcc5` (T49.R) |
| T48.3b вторая проверка имени | закрыто: сделано по варианту замера, `nameCheck` = false (`98ed8449`). Открыто: DATA_MODEL §12.6a пишет true — от архитектора |
| T48.3a что отложено | закрыто `47c8ca63` (адреса обновлений, ключ языка установщика) |
| T52.1/T52.2 | закрыто: устаревшие ожидания eval — `1da252f5` (T48.3f). Открыто: переключение устройства вывода без IPolicyConfig невозможно — принять или новая задача, от архитектора |
| T48.3f что заметить | закрыто `81fabcc5`. Открыто: документы — `path` у `voice_commands` в PROTOCOL §9 — от архитектора |
| 0.80.1 п. 1 тестовый ключ `apk_update` | закрыто `7c0f8a0d` |
| T54.x (0.81.0) | см. записи ниже от 2026-12-10 |

## T48.R3 (2026-12-08): DESIGN §10 требует того, чего нет в PROTOCOL §9
Нужно решение архитектора (новые IPC не добавлялись):
1. «Поговорить» на «Главной», клик по кольцу в меню и в мини-панели («как Ctrl+Alt+Space», §10.2, §10.4, §10.7): нет команды начать слушать; сейчас эти клики вызывают `voice_enable` (кнопка готового помощника ничего не делает) или не делают ничего.
2. «Мои фразы» (§10.5): нет команд списка и удаления исправлений. Секция убрана (была пустой заглушкой).
3. Клик по полю ответа мини-панели → остров с полным ответом (§10.7): нет команды.
4. «Слушать имя» без модели → «Голос» на строке слова вызова (§10.7): `tray_open_settings` не принимает цель, открывается окно.

Блокирующих задач нет. Ниже — замечание по дизайну, требующее решения владельца (не останавливает работу).

## D-1. Тема Glass: подписи на ярких участках обоев не достигают контраста 4.5:1 (T13.11, 2026-11-15)

**Что измерено** (`ui/test/contrast.test.ts`): белая подпись на стекле (слой `rgba(255,255,255,0.07)`) поверх самых ярких цветов обоев (худший случай — ровно этот цвет под клавишей, без размытия и затухания градиента):

| Обои | Самый яркий участок | Контраст белой подписи |
|---|---|---|
| aurora | `#0ea5e9` | 2.60 |
| aurora | `#10b981` | 2.39 |
| sunset | `#f97316` | 2.63 |
| ocean | `#0891b2` | 3.34 |
| graphite | `#3f3f46` | 8.52 |

Градиенты обоев затухают к `#05060a` вдали от центров, а фон клавиши размыт `blur(16px)`, поэтому на практике контраст выше; но гарантии ≥ 4.5 по токенам DESIGN.md §1.4 нет.

**Что сделано:** тест проверяет Glass как «> 2» и «graphite ≥ 4.5»; остальные темы (AMOLED, Studio, Material) и все 8 акцентов проходят ≥ 4.5 строго. Для цветных клавиш Studio/Glass исполнитель сделал адаптивную подпись (белая или почти чёрная) и затемнение средних тонов, пока белая подпись не достигнет 4.5 (`readableFace`).

**Варианты решения (выбор за владельцем/архитектором):** (а) подложка `rgba(0,0,0,0.25)` под стеклом; (б) усилить `text-shadow` подписи Glass до `0 1px 3px rgba(0,0,0,0.6)`; (в) затемнить яркие остановки обоев `aurora`/`sunset`. До решения DESIGN.md §1.4 не менялся.

**Решение архитектора (2026-11-15):** вариант (а), но слой лежит над обоями целиком, а не под каждой клавишей: `rgba(0,0,0,0.35)` (DESIGN.md §1.5, «Затемнение»). Подпись только белая, цвет клавиши затемняется до 4.5 (DESIGN.md §1.6). Тень подписи не усиливаем, обои не перекрашиваем. Реализация — T13.12.

Решено: T13.12

## D-2. Glass: ~37 к/с на A57 и в режиме `reduced` (T13.13, 2026-11-15)

**Замер** (`dumpsys gfxinfo app.decka.client`, 4 круга свайпов между страницами, обои `album`, раскладка владельца, APK T13.13): `Reduce effects` выключен — p50 кадра 27 мс (~37 к/с), 663 кадра, 0.30% janky; **включён — p50 26 мс (~38 к/с)**, 661 кадр, 0.30% janky. Остальные темы на этом же телефоне: AMOLED/Studio 10 мс (~100 к/с), Material 11 мс.

**Вывод:** `reduced` (без SVG-преломления, `blur(10px)`) почти не меняет частоту кадров, значит узкое место не слой 2. Подозрение — слой обоев (у `album` это `blur(48px)` на изображении ×1.3, которое ещё и дрейфует), общий для обоих режимов; не проверено на `aurora` в приложении. Спецификация не менялась (по T13.13 п. 3). Для решения: проверить обои без `filter` на A57 и при необходимости перенести размытие `album` на сторону агента или клиент в момент смены обложки.

**Решение архитектора (2026-11-15):** три изменения (DESIGN.md §1.4–§1.5): 1) обложка `album` размывается один раз на трек через `canvas` 24×24 вместо `blur(48px)`; 2) смещение обоев — ступенями раз в 30 с вместо непрерывного (непрерывное движение под `backdrop-filter` заставляло перерисовывать размытие под каждой клавишей каждый кадр); 3) `reduced` — без `backdrop-filter` совсем и без смещения. Цель на A57: обычный режим ≥ 45 к/с, `reduced` ≥ 55. Реализация — T14.0.

**Закрыто (2026-11-15, после T14.0):** `reduced` — ~83 к/с, обычный — ~38. Принимается как есть: автоматический замер при старте темы (DESIGN.md §1.4) сам включает `reduced` на A57 и подобных телефонах, полный Glass остаётся для более мощных. Дальнейшая оптимизация обычного режима не планируется.
**Результат T14.0 (A57, приложение, раскладка владельца, `gfxinfo`, 4 круга свайпов):**

| Режим | p50 кадра | к/с | janky | цель |
|---|---|---|---|---|
| Glass обычный, обои `album` (с обложкой) | 26 мс | ~38 | 7.5–9.5% | ≥ 45 — **не достигнута** |
| Glass `reduced`, обои `album` | 12 мс | ~83 | 3.9% | ≥ 55 — достигнута |
| (для сравнения до T14.0: обычный 27 мс, `reduced` 26 мс) | | ~37 / ~38 | | |

Обои `aurora` в приложении на раскладке владельца не мерились (правило T13.13 п. 4: конфигурацию владельца не менять). **Обычный режим** (`backdrop-filter` на 15+ клавишах и панелях, включая `url(#aisana-glass)`) остаётся ниже 45 к/с; спецификацию не менял. Клиент сам переходит в `reduced` после 3 с замера (< 45), так что на A57 пользователь получает ~83 к/с, но без размытия фона под клавишами.

## T14.9 — `rotateLayout` and the `apps` of a new page (2026-11-16)

DATA_MODEL.md 3.7 rule 4 says the page `<name> 2` that receives the items that did not fit keeps the page's `apps`. Rule 9 of 3.2 lets an app belong to one page only, so a copy with the same `apps` makes the result invalid (`/pages/N/apps/0`), while 3.7 also demands a valid result. Not decided by the executor beyond this: `rotateLayout` gives the new page **no** `apps` (it is a normal page one swipe away); the original page keeps them. Owner: say if the other reading (move `apps` to the new page, or allow the duplicate) is wanted.

**Resolved (architect, 2026-11-16):** the executor's reading is correct. DATA_MODEL.md §3.7 rule 4 now says the new page has no `apps`. No code change.
## T14.10 — no Galaxy S9 for acceptance (2026-11-16)

`adb devices` lists no device. Steps 1–3 (T14.5a, remaining T14.9 checks, 0.2.0 version check on the phone) and therefore the release cannot proceed: v0.2.0 is not published without S9 acceptance. Owner: connect the S9 (USB debugging on, authorize the PC), then restart the task from step 1. Step 0 (architect docs commit 9fc77c4) is done.

**Update (2026-11-16):** S9 (`232512e0080c7ece`) is now visible to `adb`, but it is locked with a PIN (`mCurrentFocus=Bouncer`, `mDreamingLockscreen=true`; `KEYCODE_WAKEUP` and `wm dismiss-keyguard` do not help). `release:agent` and `release:apk` were built (0.1.0), the APK is installed on the S9, a test agent on `.tmp\cfg-s9` (127.0.0.1:9247, `adb reverse`) was started and stopped again; nothing could be run on the phone. Owner: unlock the S9, set Developer options → Stay awake (or remove the lock) for the time of the check, then restart the task from step 3.

## T14.10 — owner: keys "move chaotically" when the orientation is changed (2026-11-16)

Owner report after v0.2.0: switching the orientation rearranges the keys chaotically. `rotateLayout` does exactly what DATA_MODEL.md 3.7 says (items 1-5: transposed grid, `x' = y`, `y' = x`, widgets keep their size, items that do not fit go to a new page `<name> 2`), so this is not a code bug. For a 7x4 layout with a media widget and several widgets the transposition mixes reading order (rows become columns) and widgets collide, which looks chaotic. Not changed by the executor. Architect: decide another rule (for example keep reading order and re-flow row by row into the new grid, keep the widgets on top, or turn only the keys), and say if the preview in `Look → Orientation` should show it. Until then the owner can undo with `Ctrl+Z` right after `Rotate`.

**Решение архитектора (2026-11-16):** транспонирование отменено; поворот сохраняет порядок чтения (виджеты, затем кнопки, в первые свободные места), DATA_MODEL.md §3.7 п. 2–3. Реализация — T15.0. Решено: T15.0.

## Owner request: weather widget and streamer widgets (2026-11-16)

Owner wants a weather widget and widgets for streamers, taking the best from Stream Deck and similar tools. New widget kinds need decisions that are not in /docs, so the executor did not start: (1) weather: data source (a free keyless API such as Open-Meteo is the obvious candidate), who fetches it (the agent, not the phone; the agent already may call GitHub, see the update check), location (manual city or coordinates in settings; no automatic geolocation), refresh interval, units; (2) streamer widgets: which services (OBS over obs-websocket 5.x on localhost: recording/streaming state and timer, scene switch, mic mute; Twitch: viewers, followers, chat; YouTube), which of them need an account login/token and where the token is stored (the architect must settle secrets handling, ARCHITECTURE security section), and which are keys (actionIds like `obs-scene`, `obs-mute`) versus read-only widgets. Needed from the architect: DATA_MODEL widget schemas, PROTOCOL messages, collector design, a task list in TASKS.md. Competitor research (Stream Deck plugins, Touch Portal, Streamer.bot) is part of that work.

**Решение архитектора (2026-11-16):** погода — Open-Meteo через агент (DATA_MODEL.md §6.3); стримерам — OBS Studio локально через obs-websocket 5, пароль под DPAPI (§6.4, S17); Twitch/YouTube/Discord — отложены, вопрос владельцу Q-9 (D-47). Плюс каталог готовых кнопок и наборы (§9, D-46). Задачи — M15 в TASKS.md.


## T15.4 — shapes of the sets vs "fits 4x2" (2026-11-16)

DATA_MODEL.md 9 draws `media-remote` as 5 keys in a row and `sound` with a 1x2 widget on the right (5 wide), and TASKS T15.4 asks for a test that every shape fits 4x2 and the portrait 4x7. Both cannot hold: `stream` needs 3 rows, the two sets above need 5 columns. Executor's choice (not an architect decision, please confirm or change): the shapes are 4 columns wide (media-remote: 4 keys, then Repeat and the 3x1 Now playing; sound: Mic, Mute, the 1x2 slider over Vol-/Vol+), and the test checks "at most 4 wide and 7 high, whole onto an empty 7x4 and 4x7 page". Also added to `CatalogItem`: `confirm`, `popup`, and `ask: "sequence"`; colour `$accent` and bind key `$scene` are resolved by `insertSet` (DATA_MODEL.md 9 has no field for the confirm hold, the popup group, the sequence editor or the accent).

**Решение архитектора (2026-11-16):** оба выбора исполнителя приняты. Формы наборов — не шире 4 колонок и не выше 7 рядов (влезают и в 7×4, и в 4×7); поля `confirm`, `popup`, `ask: "sequence"`, цвет `$accent` и ключ `$scene` внесены в DATA_MODEL.md §9. Решено.

## Twitch сделан по прямому указанию владельца, документов под него нет (2026-11-17)

Q-9 (D-47) был открыт: Twitch/YouTube/Discord отложены до решения архитектора. Владелец 2026-11-17 прямо велел делать Twitch первым, поэтому он реализован, но **без записи в /docs** (исполнитель их не правит). Что сделано, чтобы архитектор внёс это в документы и подтвердил или изменил:
- **Вход:** device code grant публичного клиента Twitch (секрета нет). Владелец сам регистрирует приложение на dev.twitch.tv и вводит Client ID в окне; агент показывает код для twitch.tv/activate. Права: `moderator:read:followers`, `clips:edit`, `moderator:manage:announcements`, и только они.
- **Токены:** access и refresh вместе одним блобом DPAPI в `config.json` (`twitch.tokens`, `dpapi:…`), как пароль OBS (S17); `get_config` отдаёт `tokensSet`, `save_config` их сохраняет, смена Client ID сбрасывает вход. В протокол и в логи токены не попадают.
- **Данные:** раз в 30 с агент спрашивает Helix (`/users` один раз при входе, `/streams`, `/channels/followers`); секция `twitch` (`TwitchInfo`: connected, login, live, viewers, followers, title?, game?, startedAt?), переменные `twitch.live`, `twitch.viewers`, `twitch.followers` (префикс `twitch.` зарезервирован). Хосты зашиты в код.
- **Действия:** `type: "twitch"`, `op: clip | announce`, `message` только у `announce` (1..500). Телефон шлёт только `actionId`, текст объявления лежит в `actions.json`.
- **Виджет:** `twitch`, размеры 2×1..4×2; каталог: `twitch.clip`, `twitch.announce` (новый вид вопроса `ask: "text"`), `widget.twitch`, набор `twitch`; интеграция `requires: "twitch"`.
- **IPC:** `twitch_status`, `twitch_login_start`, `twitch_logout`.
- YouTube сделан так же по указанию владельца (2026-11-17): device flow Google для «TVs and Limited Input devices» (Client ID владельца и client secret, который Google для этого входа требует; секрет и токены — блобы DPAPI в `config.json`, `set_youtube_secret`), раз в минуту `channels`, `liveBroadcasts` (active), `videos` (зрители); раздел `youtube` (`YoutubeInfo`), переменные `youtube.live|viewers|subscribers` (префикс зарезервирован), действие `type: "youtube"`, `op: "chat"`, `message` 1..200, виджет `youtube` 2×1..4×2, каталог `youtube.chat`, `widget.youtube`, набор `youtube`; IPC `youtube_status|login_start|logout`, `set_youtube_secret`. Квота: ~4 300 единиц в сутки при непрерывном эфире, сообщение в чат — 50.
- Не сделано: события (новые фолловеры, рейды) через EventSub, чат Twitch, Discord (RPC Discord закрыт для обычных приложений), кнопки начала и конца трансляции YouTube.
Нужно от архитектора: D-49, DATA_MODEL (§2.3 действие, §3 виджет, §6 раздел), PROTOCOL (`TwitchInfo`, IPC), ответ на Q-9 по остальным сервисам.

## Сделано по указанию владельца без записи в /docs: подсказки, диагностика, «Всегда разрешать», кнопки программы (2026-11-18)

Исполнитель по прямому указанию владельца сделал следующее; в /docs не вносилось, нужны архитекторские документы:
- **Виджет `context` («Кнопки программы»):** кнопки страницы, у которой `apps` содержит программу в фокусе (раскладываются по порядку чтения в клетки виджета, переходные кнопки пропускаются); размеры 2×1..вся сетка; без страницы под программу — подсказка. Новый вид элемента макета, схема `ContextItem`, запись каталога `widget.context`. Новые шаблоны страниц: Outlook, Word, Excel, PowerPoint, Canva, Telegram, WhatsApp, Discord (комбинации клавиш записаны по памяти, на живых программах не проверены).
- **Лимиты ИИ отдельно:** каталог `widget.ai.claude` и `widget.ai.codex` (2×1, `show`); у виджета одного провайдера в 2×1 видны оба окна лимита.
- **Диагностика подключения** (IPC `diagnose_connection`, `fix_firewall`; `agent/core/src/diag.rs`): сервер, адрес привязки, адреса ПК, проверка порта по каждому адресу, правила брандмауэра для этой программы (Allow/Block, профили) с учётом сети, в которой сейчас ПК; кнопка исправления правила (UAC).
- **История разрешений:** `AiInfo.history` (до 30, только в памяти агента, на диск не пишется: там команды и пути), виджет `ai` по нажатию открывает список на телефоне.
- **«Всегда разрешать»:** `PermAnswer.decision = "allow_always"`, `PermRequest.always`, `AiConfig.rules` (`AiRule`), IPC `ai_remove_rule`. Правило запоминается только для узких видов: простая команда оболочки из 1–3 слов (без `; & | > < $ ( ) { }`, без опасных программ вроде rm, curl, powershell, npx), правка/чтение внутри одной папки проекта (без `..` и `~`), один сайт для WebFetch, один MCP-инструмент. Правила видны и удаляются в окне (More → Integrations → AI coding) и на телефоне не расширяются. **Это решение о безопасности: архитектору подтвердить или ужесточить.**
- **Twitch:** уведомление о новом подписчике (опрос `/channels/followers` раз в 30 с, не EventSub: у `tokio-tungstenite` нет TLS-функции для `wss://`, а добавлять её без решения архитектора исполнитель не стал). Рейды и подписки через EventSub не сделаны.
- **YouTube:** действия `start` (запланированная трансляция → `live`) и `end` (идущая → `complete`) через `liveBroadcasts.transition` (по 50 единиц квоты); `message` только у `chat`.
- **Не сделано (нужны решения):** автообновление агента — в ARCHITECTURE.md 8a и Q-8 агент только сообщает о новой версии и ничего не скачивает; без решения о ключах подписи и о скачивании исполнитель это не меняет. Шифрование Wi-Fi-трафика (TLS) меняет протокол (PROTOCOL.md) и требует, чтобы Android-клиент доверял сертификату агента (закрепление отпечатка из QR); без решения архитектора не начато. Подпись установщика требует платного сертификата.
## Контекст по заголовку окна не сделан: запрещён ARCHITECTURE.md 6.4 / S16 (2026-11-18)

**Решение архитектора 2026-11-21: пока запрет остаётся.** Сначала идут M19 (языки) и ручные проверки. Если владелец попросит снова, возможный вариант: заголовок читается только на ПК, сопоставляется с правилом страницы «подстрока заголовка», правило включается вручную для каждой страницы, на телефон уходит только id страницы, в логи и протокол заголовок не попадает. Для этого нужна отдельная задача с пересмотром S16.

Владелец попросил разные кнопки для вкладок браузера (YouTube, Gmail, Figma). Для этого агенту пришлось бы читать заголовок окна, а ARCHITECTURE.md 6.4 (S16) и заголовок `collectors/focus.rs` прямо запрещают: заголовки содержат темы писем, имена файлов и чатов. Исполнитель это правило не менял. Нужно решение архитектора: отменить S16 для сопоставления «подстрока заголовка → страница» (заголовок остаётся на ПК, на телефон уходит только id страницы) или оставить запрет.

Сделано рядом, без чтения заголовков: страницы по времени суток (`Page.time`, часы телефона), подсказка в окне «для программы в фокусе есть шаблон — добавить», готовые ответы «Отклонить и сказать» (`AiConfig.replies`, `PermAnswer.reply`: телефон шлёт номер готового текста, сам текст хранится на ПК), шаблон Teams и расширенный шаблон браузера. Быстрые ответы в окно терминала Claude Code/Codex (ввод текста нажатиями клавиш) не делались: это эмуляция ввода в чужое окно, ненадёжная и небезопасная.
## M18 — решения исполнителя в местах, где спецификация допускала два прочтения (2026-11-20)

**Решение архитектора 2026-11-21: все пункты ниже приняты.**
- `apiToken` и `hookToken` остаются открытыми: `hookToken` и так лежит открытым в `~/.claude/settings.json` (его читает Claude Code), а `apiToken` — ключ для скриптов пользователя. Оба дают доступ только к `/api`: в общественной сети из LAN `/api` закрыт, `/api/cc/*` работает только с loopback. DATA_MODEL.md §11.6 уточнён.
- Декодированные байты `cn`/`sn`, `K_dev` под DPAPI в hex, формат `ws-smoke`, синхронный PBKDF2 и кнопка `Pair again` — приняты как есть.

Ничего не остановлено; каждое решение ниже можно поменять отдельной правкой. Архитектору: подтвердить или поправить.

- **`apiToken` и `ai.hookToken` остались открытыми в `config.json`** (DATA_MODEL.md 11.6 говорит «все токены и пароли»). Причина: макрос `H-API` в TASKS.md и хуки Claude Code читают их из файла; пользователи берут `apiToken` из окна и подставляют в скрипты. Под DPAPI лежат пароль OBS, пароли почты, секрет и токены YouTube, токены Twitch и `K_dev` (то, что агент использует сам). Открытое значение этих полей, вписанное вручную, шифруется при загрузке (до проверки схемы) и файл переписывается. Если нужно шифровать и `apiToken`/`hookToken` — нужно решение, как тогда живут `H-API` и хуки.
- **Байты в рукопожатии (PROTOCOL.md 10).** В `HKDF`-соли, соли `PBKDF2` и входе MAC используются **декодированные** 16 байт `cn` и `sn` (не их base64url-текст). `K_dev` = SHA-256 текста токена (43 символа), как и был хеш. Это зафиксировано векторами `shared/fixtures/crypto-v2.json`, которые создал независимый `node:crypto` и проверяют Rust (`ring`) и TS (`@noble`).
- **`K_dev` на диске** = `dpapi:<base64>` от hex-строки из 64 символов; старое поле `tokenHash` (тот же хеш в hex) переносится в `keyDpapi` при первом старте и удаляется из файла.
- **`tools/ws-smoke.mjs`:** `pair` печатает `{deviceId, token}`, где `token` = `<deviceId>.<token>`: вход по v2 требует `deviceId`, а макросы H-* передают одно значение. `(… pair …).token` работает как раньше.
- **`PBKDF2` на телефоне** считается синхронно в потоке страницы (≈0,3 с на ПК, на слабом телефоне заметно дольше), только в режиме `pair_code`. Таймер «кандидат ждёт 1,5 с» на это время снимается (после `challenge`).
- **Веб-клиент и приложение** при `SERVER_MISMATCH` показывают экран «This is not your PC» с кнопками `Retry` и `Pair again` (вторая добавлена исполнителем: иначе после переустановки ПК телефон не выйти без очистки данных).


## M21-1. `go_page` без поля протокола (C3, 2026-11-22) — подтверждено архитектором 2026-11-22 (переменная `voice.goto` — окончательное решение, отдельное сообщение протокола не нужно)

**Противоречие.** DATA_MODEL §12.5: «`go_page` — телефоны получают `navigate`», но в PROTOCOL.md нет сообщения «перейти на страницу» (ни в `voice`, ни отдельного).
**Что сделано (без изменения протокола).** Агент публикует переменную `voice.goto` = `<pageId>#<счётчик>` (`Agent` → `vars`); телефон (`client/src/voice/goto.ts`) следит за ней и вызывает `navigateManually`: первое значение после подключения только запоминается, дальше любое изменение — переход. Телефон ничего не присылает. Префикс `voice.` добавлен к зарезервированным именам (`validate::is_reserved_var`), чтобы `PUT /api/vars/voice.goto` не мог двигать телефоны.
**Как поменять.** Если нужен отдельный тип сообщения — заменить запись в `host.rs` (`ToolCall::GoPage`) и `goto.ts`; остальное не затронуто.

## M21-2. Совпадение шаблона таблицы, которое отвергают инструменты, теперь идёт к ИИ (C4) — подтверждено архитектором 2026-11-22

Шаблон `open {app}` забирал «open main page», «open github.com», «start dictation» (программы нет → `Can't do that`). Правило конвейера: попадание таблицы, которое `validate` отклонил, отправляется к модели; без ответа модели пользователь видит прежнее `Can't do that: …`. Исполнение по-прежнему только после `validate`.

## M21-3. Загрузка с Hugging Face упала на редиректе (T21.6, 2026-11-22) — исправлено

Hugging Face перенаправляет на `us.aws.cdn.hf.co`, которого не было в `ALLOWED_HOSTS` (`error following redirect`). Добавлен шаблон `*.hf.co` (поддомены, не сам `hf.co`); целостность по-прежнему решает SHA-256 манифеста. Тест — в `ai/download.rs`.

## M21-4. Распознавание речи на этом ПК дольше лимита (T21.11, 2026-11-22) — решение архитектора

`whisper-server` (large-v3-turbo q5_0, CPU-сборка) на i3-12100 тратит 16–20 с на одну фразу (замер curl: 18–22 с на 2 с звука); лимит `TRANSCRIBE_TIMEOUT` — 15 с, поэтому на этом ПК без `AISANA_VOICE_STT_TIMEOUT_S=60` распознавание обрывается. Видеокарта RTX 2060 SUPER есть, а whisper-рантайм без GPU. Нужно решение: модель полегче (small/base) или GPU-рантайм whisper (Vulkan, как у llama), или другой лимит. Код не менялся, кроме переменной окружения для проверки.

**Решение архитектора (2026-11-22), задача T21.12, входит в 0.20.3:**
1. **GPU-рантайм whisper.** Если видеокарта подходит под llm-standard (VRAM ≥ 6 ГБ, §12.2) или вообще есть Vulkan-устройство с ≥ 2 ГБ — ставить GPU-сборку whisper-server той же версии whisper.cpp: Vulkan, если в официальном релизе есть готовая Windows-сборка; иначе для NVIDIA — cuBLAS-сборка (с её cudart-файлами), для прочих — CPU. Выбор и SHA-256 — в `shared/ai/manifest.json`, загрузка как у llama. Цель на этом ПК: ≤ 2 с на фразу.
2. **Быстрые параметры для коротких фраз (и на CPU):** жадное декодирование (beam 1, best_of 1), без таймстемпов, язык из настроек вместо автоопределения, `audio_ctx` по длине записи (не всё 30-секундное окно), потоки = физические ядра. Замер до/после в отчёт.
3. **Лимит распознавания — от железа:** GPU — 15 с; CPU — 10 с + 3 × длина записи, но не больше 60 с. Плашка во время распознавания показывает `Recognizing…`, чтобы долгое ожидание не выглядело зависанием.
4. Без видеокарты модель не менять (large-v3-turbo нужна для kk); если после п. 2 CPU всё ещё > 8 с на фразу — записать замер, решение позже.


**Закрыто (T21.12, 2026-11-22):** GPU-сборка whisper-server — cuBLAS из того же релиза b5907 (`whisper-bin-win-cuda-12.4.0-x64.zip`, 735 МБ, SHA-256 в manifest; готовой Vulkan-сборки у whisper.cpp нет ни в одном релизе). Замер на этом ПК (i3-12100 / RTX 2060 SUPER, фраза 2,3 с): CPU 12,4–14,3 с → 4,5 с с быстрыми параметрами; GPU 0,21–0,24 с → 0,08 с. Лимит: GPU 15 с, CPU 10 с + 3 × длина (≤ 60 с); плашка «Recognizing…».

## 2026-11-25 · T22.13: данные и виджеты телефона для напоминаний и списков — нужно решение архитектора
Сделано (core, с тестами): eminders.json / lists.json, лимиты, разбор времени (emind{text, inMinutes | day+time | at} — дату считает агент, а не ИИ), пропущенные при старте, уведомления, инструменты emind, eminders_show, list_add, list_show, list_remove (без item — удаление списка с подтверждением), сообщение list_toggle (proto, ws, shared/protocol.ts, схема; чужие id игнорируются).
Не сделано, потому что в /docs не описано (архитектурное решение, п. 4 правил):
1. **Как данные попадают на телефон.** Секции состояния фиксированы (SECTIONS, PROTOCOL §3); для eminders и lists секции нет. Нужен выбор: новые секции (меняют FullState и фикстуры) или переменные ars с зарезервированным префиксом. Пока list_toggle принимается, но телефон не видит списков.
2. **Виджеты eminders и list** — типы элементов раскладки (DATA_MODEL §3), схемы, редактор, вид на телефоне — нет в DATA_MODEL/DESIGN.
3. **Окно ПК More → Reminders** — нет макета в DESIGN.
4. «Плашка» при срабатывании напоминания — отдельного вида плашки нет; срабатывание идёт через обычное уведомление (push_notification: лента телефона и уведомление Windows).
5. «Удаление/очистка списка» (§13.4): сделано как «удалить весь список»; очистка с сохранением списка — отдельной фразы нет.
## 2026-11-25 · T22.14: лист сводки на телефоне и настройка «сводка утром» — нет макета
Сделано (core, с тестами): сбор фактов из погоды, почты, напоминаний на сегодня, списков и лимитов Claude/Codex (только непустое), запрос к Qwen с JSON фактов, проверка ответа (числа и имена ⊂ данных; иначе показывается обычный текст из фактов), инструмент day_brief, ответ в плашке и на телефоне как обычный результат (≤ 300 символов — предел eply в PROTOCOL).
Не сделано (нет в DESIGN/PROTOCOL): лист с карточками по разделам на телефоне (нужны структурированные данные — у oice их нет); настройка Morning brief on the phone at the first unlock of the day (нужен признак первой разблокировки телефона — сообщения для этого в PROTOCOL нет).
## 2026-11-25 · T22.15: список «Память» в окне ПК — нет макета
Сделано (core, с тестами): memory.json (≤ 200 фактов × 200 символов), только явное добавление (memory_add разрешён модели лишь после фразы «запомни/remember…» на 11 языках — проверка в pipeline), удаление memory_remove с подтверждением, подбор до 20 фактов по словам фразы (с учётом падежных окончаний) в запрос к Qwen как данные.
Не сделано (нет в DESIGN): More → Voice → Memory / Память — просмотр, правка и удаление фактов в окне ПК; IPC-команды для него. Memory::all и emove_id готовы.

## 2026-11-25 · Окно настроек для T22.10 (диктовка)
Сделано (core, с тестами): dictation.json — триггер (doubleCtrl по умолчанию / аккорд / выкл), режим clean/aw, личный словарь; двойное нажатие Ctrl (WH_KEYBOARD_LL), clean через Qwen с защитой, подсказка словаря для whisper, вставка > 300 символов через буфер. Host умеет set_dictation_settings.
Не сделано: элементы More → Voice (переключатель триггера, ChordField, режим, словарь) и IPC-команды oice_dictation_get/set в shared/src/ipc.ts + commands.rs; надпись плашки Dictating… / Диктую… (отдельного вида плашки для диктовки в DESIGN нет); значок камеры Looking at the screen для T22.12. Пока настройки читаются из dictation.json в каталоге конфигурации.
**Решение архитектора 2026-11-25 (блокеры T22.13–T22.15 и диктовка):** DATA_MODEL §13.7, PROTOCOL §3 «M22», задачи T22.16–T22.17. Лист сводки и «сводка утром» отложены.

## 2026-11-26 - T24.S: ARCHITECTURE S18 (outbound hosts) does not list lrclib.net
Not a blocker, a docs gap for the architect. T24.2 asks lrclib.net (HTTPS, 5 s, no redirects, no cookies) only while config.media.lyrics.enabled is true; the request carries artist, title and duration only (DATA_MODEL 14). S18 lists api.github.com and open-meteo hosts only - please add lrclib.net. Also new in this pass: list_toggle, notif_open, notif_dismiss, perm_answer and lyrics_offset now share the 20 per second limit of a socket (RATE_LIMITED, not fatal) and ignore ids that do not match the issued formats; S9 could mention it.

**Решение архитектора 2026-11-25:** lrclib.net добавлен в S18. Общий лимит 20/с и проверка форматов id для data-сообщений принимаются как есть.

## 2026-11-25 - T25.3: the PC does not know which page the phone shows
Not a stop, a gap for the architect. DESIGN 4.17 (`Auto`) hides the lyrics window while the phone shows a `media` widget of size `L` "on the current page". No message carries the current page of a phone (PROTOCOL has none), so the PC cannot tell. Implemented the safe approximation in `lyrics_overlay::phone_shows_big_media`: a phone is connected and the layout has a `media` widget with `w >= 4 && h >= 2` on any normal (non-popup) page. Effect: with such a widget anywhere in the layout, `Auto` stays hidden while a phone is connected, even when the phone is on another page; `Always` is not affected. An exact rule needs a small data message `page_view { pageId }` from the phone (data only, no command) - architect to decide; the function is the only place to change.

**Решение архитектора 2026-11-25:** условие про телефон из `Auto` убрано (DESIGN §4.17): `Auto` = играет + синхронный текст, скрыто при паузе 3 с и полноэкранной программе. `page_view` не вводим; `phone_shows_big_media` удалить.

**Решение архитектора 2026-11-25 (T25.3):** `Auto` не зависит от телефона: показ, пока играет песня с синхронным текстом; скрытие через 3 с после паузы и при полноэкранной программе. `phone_shows_big_media` и его тесты удалены, сообщения `page_view` не будет. `Always` — пока песня играет, в том числе поверх полного экрана.

## 2026-11-25 - T26.1: two gaps in `status` (not stops)
1. `phone_battery`: the `battery` section holds only PC and Bluetooth devices (`kind: pc|bt`); the phone's own battery is not sent to the PC (PROTOCOL has no such data message). Implemented: the answer lists `bt` devices; empty -> `voice.status.none.phone_battery`. The phone's own charge needs a small data message (`battery_report`) - architect to decide.
2. The fast path takes `what is the weather in paris today` (up to 4 extra words) as `status weather` and answers with the configured place. A place named in the phrase is not read. Option: patterns with a `{place}` slot that leaves such phrases to the model, or a `status` argument `place` that is refused.

**Решение архитектора 2026-11-25 (вопросы T26.R):** `phone_battery` → `battery` по `BatteryInfo` (T26.F.5); погода с чужим городом — мимо `status` (T26.F.6); `voice.context.enabled` в `config.json` — верно; `always` поверх полноэкранной программы — верно (решение T25.3), `auto` скрывается — верно. Акрил — попытка в T26.F.3.

## M27 (2026-11-26, night run)

1. **Vision fallback not built.** `find_on_screen` with no match and a guide on a window with an empty UI Automation tree (some Chrome/Electron pages) should fall back to the screen help model returning a `bbox` (TASKS T27.3/T27.5). Not built: the guide answers "Cannot see any buttons in this window" and `find_on_screen` "Did not find it on the screen". Needs the `bbox` schema and the screenshot path of `screen_ask` shared with the guide.
2. **Waiting for the person is polling, not UIA events.** The guide looks at the window every 0.4 s (changed names of elements, a click into the highlight, another window) instead of subscribing to UIA events (Invoke, focus, structure changed). Same effect for the steps; subscribing would save the polling.
3. **Notices are shown as an island answer for 6 s, not as a `compact` state.** `Host::plate` is reused (silent). The sources: memory, CPU, disk, AI limit and any battery in the `battery` section; "phone battery" has no data (see 26.R item 1) and "end of the focus timer" has no source yet (`Sample.focus_ended` is always false).
4. **Work mode `focusMinutes` is stored but not started** by `mode_run` (the focus timer is an action of the deck, not a call of the host).
5. **T27.0 target (90 %) not reached in Russian.** End to end (table, then model) on Qwen3.5 4B: ru 70 % -> 86 %, en 74 % -> 92 %; model only: ru 63.5 % -> 66.7 %, en 64.9 % -> 72.6 % (sets grew from 74 to 84 phrases with the M27 and place phrases). What is left in ru: `list_add`/`list_remove` with a different word for the list, `day_brief` phrased as a question, `memory_remove` "сотри запись", the live-data questions the set wants as `ask` (news, exchange rate: the model rightly searches the web), `remind` with a series.
6. **Phrase tables of the screen help: "стоп" collides with the general "stop"** only while no guide runs (no collision then); while a guide runs the guide controls win (tested).

## 2026-11-26 · T28.4 «кнопка голосом»: функции нет ни в коде, ни в спецификации — нужно решение архитектора

**Что не так.** T28.4 проверяет «обычная команда → черновик действия» и «запись в `actions.json` — только после „да“ и проверки схемы». Голосового создания кнопки нет: в белом списке инструментов (DATA_MODEL §12.5) нет инструмента, который создаёт или меняет действие, фраз для этого в `shared/voice/*.json` нет, ни один путь голоса не пишет `actions.json` и `layout.json`. Правило «писать только после „да“» выполняется потому, что голос не пишет вовсе.

**Что сделано.** Только тест того, что есть (`tools.rs`, `a_button_by_voice_asks_confirms_and_never_writes_actions`): неоднозначное имя → вопрос «какое?»; нажатие на «удалить / отправить / оплатить» → подтверждение; вызовы вида `create_button` отклоняются. Новый инструмент не заводился: это новая власть голоса (запуск программ, клавиши), это архитектурное решение.

**Что решить, если функция нужна:** имя инструмента и его аргументы; какие типы действий голос вправе создавать (`open_url`? `launch` только из списка программ? `hotkey`?); как показать черновик на острове и подтвердить «да»; куда ставить кнопку в раскладке; ключи i18n. Схема проверки уже есть: `Agent::save_actions` отклоняет неверный файл целиком и возвращает причины.

## 2026-11-27 · T29.A: что требует решения (аудит M29)

Найдено при аудите; исправления без новых решений сделаны коммитами `T29.A: …`. Ниже — то, где нужно решение (цена: S — часы, M — день-два, L — больше).

1. **Страница телефона неизвестна ПК** (нет такого сообщения в PROTOCOL.md) → «добавь кнопку» кладёт на страницу, куда голос переходил последним, иначе на первую. Решение: номер страницы в начале голосового запроса телефона. S.
2. **Телефон не видит код ответа вебхука** (в протоколе нет поля) → показывается только «не сработало». S.
3. **Секреты в заголовках вебхука лежат открытым текстом** в `actions.json`. Решение: DPAPI, как пароли почты (нужна схема и перенос). M.
4. **Нет одной иконки — отклоняется вся раскладка** (`save_layout`) → голосовое «добавь кнопку» отвечает «icon file not found». Решение: заменять отсутствующую иконку значком по умолчанию. S.
5. **Проверка `Origin` в WebSocket пропускает `Origin` == `http://{Host}`** → при DNS rebinding проверка источника проходит (без токена или кода всё равно не войти). Решение: принимать только IP, `localhost` и локальные имена; сломает доступ по доменному имени (например, Tailscale MagicDNS). S.
6. **Буфер обмена восстанавливается только текстом**: картинка или файлы, лежавшие в буфере, пропадают после «переведи выделенное». M.
7. **Временный текст попадает в историю буфера Windows** (Win+V, облачный буфер). Решение: помечать свою временную запись форматом, исключающим её из истории. S.
8. **Окна острова и подсветки после первого показа остаются в памяти**: до первой команды или музыки агент занимает около 70 МБ, после — около 260 МБ (WebView2), после первого «где кнопка» ещё около 40 МБ. Решение: низкий уровень памяти WebView2, пока окно скрыто, или закрытие окна после долгого простоя (следующее появление станет медленнее). S/M.
9. **`whisper-server` занимает около 1,7 ГБ** выделенной памяти при модели large-v3-turbo. Решение: меньшая модель распознавания как вариант для слабых ПК (хуже качество). M.
10. **`cargo audit`: предупреждения без исправлений** (неподдерживаемые крейты из дерева Tauri и `chrono`; `glib` — только Linux). Ждать обновлений Tauri; `chrono` — решить о замене. M.
11. **Поиск на экране ограничен 300 мс** (T27.1): пока грузится модель, снимок окна может обрезаться и «где кнопка …» отвечает «Не нашёл» (один раз воспроизведено). Решение: лимит 1 с или повторный снимок, если первый обрезан. S.

## 2026-11-27 · T29.P (0.51.1): что сделано иначе и что осталось

Пункты 1–9 и 11 списка выше закрыты коммитами `T29.P.…`; 10 только отслеживается (те же 6 предупреждений).

- **Документы отстают** (DATA_MODEL.md не редактируется исполнителем): правило 11 (`icon file not found`) заменено значком `lucide:square`; значения заголовков вебхука в `actions.json` — `dpapi:<base64>` (до 4096 символов, открытые — по-прежнему до 500); новый ключ `config.json` `server.allowedHosts`; `voice.json` `lightStt`; модель `stt-light` (`ggml-small-q5_1.bin`) в манифесте.
- **Win+V:** выделенный фрагмент, который программа сама копирует по `Ctrl+C`, в историю попадает — пометить чужую запись нельзя. Текст, который кладёт Aisana, и восстановленное содержимое туда не попадают.
- **Лёгкое распознавание** занимает на процессоре 0,86 ГБ выделенной памяти (0,37 ГБ рабочего набора) против 1,28 (0,78) у большой, а не 0,5 ГБ выделенной. На процессоре этого ПК большая модель распознаёт фразу около 20 с, малая — около 3,5 с: возможно, на ПК без видеокарты лёгкую стоит включать по умолчанию. Решение владельца.
- **Заголовки вебхука** под DPAPI не переносятся на другой ПК или пользователя Windows: там их надо ввести заново.

## 2026-11-27 · M30 (0.60.0): что сделано иначе и что отстало в документах

Тупиков не было. Решения, принятые по ходу (проверить архитектору):

1. **T29.P2.3** — пересобрать черновик 0.51.1 было нельзя: `v0.51.1` уже опубликован. Изменения T29.P2 вошли в 0.60.0.
2. **T29.P2.1** — лёгкое распознавание по умолчанию не навязывается там, где на диске уже лежит только большая модель (само ничего не скачивается и не меняется).
3. **T29.P2.2** — при выключенной «Помощи по экрану» вопрос об экране предлагает включить её (`voice.confirm.screen_on`); «да» на скачивание пакета тоже включает её.
4. **T30.1** — на ПК без видеокарты распознавание идёт после остановки (не во время встречи); во время диктовки (шарик у курсора) от индикатора записи видна только красная точка; добавлен переключатель «Хранить звук» на странице «Заметки».
5. **T30.2** — «закрой <имя>» с вопросом «да?» действует 2 минуты после списка «что ест память» (и по кнопке в острове); вне этого окна `close_app` работает как раньше. Программы называются по описанию файла, затем по заголовку окна.
6. **T30.3** — телефон убирается из секции `battery` через 3 минуты молчания или при отключении.
7. **T30.5** — без событий UIA окно читается раз в 1 с, при событиях — по событию и раз в 5 с. Найдена и исправлена старая ошибка: снимок окна, не уложившийся в 300 мс, получался пустым.
8. **T30.6** — в окне, прочитанном распознаванием, гид не переходит дальше сам (текст в играх меняется каждый кадр): шаг заканчивают щелчок по рамке или «дальше». В `aisana-core` добавлены зависимость `windows-core` 0.62.2 (уже в Cargo.lock) и фича `Media_Ocr`.
9. **T30.7** — правила поверх ответа модели (`voice::llm::adjust`); `reply_action`, `guide_control` и `ha` предлагаются модели только когда им есть с чем работать; `MAX_CONTEXT_CHARS` 6000 → 5200 (инструкции выросли, окно 4096 токенов). `voice_eval` повторяет это поведение агента; наборы eval под модель не менялись.
10. **T30.R** — в `ag-m30` фразы «стоп заметка» запускали запись, а «выключи свет» переключал: таблицы 11 языков разделены; в 11 eval-наборах ожидаемый сервис для «включи свет» исправлен с `toggle` на `turn_on`; тест острова ждёт «МБ» в ru.
11. **Тестовая копия агента** (`AISANA_CONFIG_DIR`) могла изменить автозапуск установленной Aisana — теперь автозапуск она не трогает.

**Отстают документы** (по разрешению владельца дописаны только `phone_status`, `notes_record`, `ha`): в DATA_MODEL §12.5 нет инструментов `memory_top` и `ha` в общем списке и правил закрытия программ; нет OCR-снимка (§13.3), событий UIA гида, таймера фокуса режима, события `island_state.memory`; в ARCHITECTURE S18 не названы исходящие соединения с Home Assistant.

**Не проверено вживую:** Home Assistant — только на моках (настоящего сервера нет); батарея — без настоящего телефона; OCR — на картинке, не в игре.

## 2026-11-27 · T31.R (0.61.0): отличия от спецификации и отставшие документы

Тупиков не было.

**Найдено и исправлено: почта и Home Assistant по HTTPS не работали в приложении** (0.60.0 и раньше). В сборке всего приложения есть два криптопровайдера rustls (aws-lc-rs от `reqwest`, ring от `tauri-plugin-updater`), и `ClientConfig::with_platform_verifier()` паниковал; задача почты молча умирала. Тесты одного `aisana-core` этого не видят — ловит только `cargo test` всего workspace. Провайдер теперь назван явно (`core/src/tls.rs`). Предложение: в T*.R всегда гонять `cargo test` без `-p` (так и сделано).

Проверить архитектору:

1. **Подписи на телефоне** (T31.7b): переводится только подпись, совпадающая с подписью пункта каталога или его состояния, у действия, чей id похож на пункт каталога. Свою подпись, дословно равную каталожной, отличить нельзя — она переведётся. Подписи, которые телефон не может сопоставить (свои действия, часть демо-раскладки), остаются как есть. `layout.json` не менялся.
2. **T31.3b не по значениям** (ветка дизайна): иконка клавиши — 0.46 × меньшей стороны (спецификация: 40 % высоты), подпись `max(11px, 0.14 × side)` весом темы (спецификация: 13/500). S.
3. **Мастер первого запуска** больше не добавляет программы и наборы (T31.4b): `editor/wizardPlan.ts` и его тест не используются. Убрать или вернуть шаг. S.
4. **Отчёт о проблеме** берёт по 500 строк из каждого лога (`aisana.log`, `voice.log`); обычные строки серверов моделей выброшены целиком (в них может быть сказанное), остаются строки об ошибках и загрузке.
5. **Восстановление из копии** никогда не берёт из файла: API-токен, порт и адрес, `server.allowedHosts`, политику публичных сетей, правила «Always allow», путь adb, имя ПК, модель и микрофон голоса. Режимы и гиды добавляются или заменяются по имени, чужие не удаляются.
6. **Снимки-эталоны** сняты на этом ПК; задача `visual` в CI необязательная и может расходиться из-за шрифтов раннера.

**Отстают документы** (не редактируются исполнителем): PROTOCOL.md (IPC) — `mail_test`, `mail_status`, `window_first_frame`, `save_problem_report`, `backup_export`, `backup_preview`, `backup_apply`; DATA_MODEL.md — формат `.decka` и состав отчёта; ARCHITECTURE — разрешение окна `dialog:allow-save`; комментарий «The phone never sees it» у каталога устарел (телефон берёт из него подписи).

## 2026-11-27 · T31.5: цель «первый кадр окна настроек ≤ 400 мс» не достигнута

Замер (релизная сборка, тестовая копия с отдельной папкой настроек, медиана 6 открытий после прогрева): было 925 мс, стало 822 мс (ленивые страницы, только используемые значки lucide, отдельный код острова и подсветки). Разбивка из лога и из самой страницы:

- создание окна и WebView2 (`settings window: created in … ms`) — 335–400 мс: оно одно занимает весь бюджет;
- от начала загрузки страницы до первого кадра — около 470 мс, из них скрипты загружены за ~190 мс, долгих задач нет: остальное WebView2 ждёт первый кадр нового прозрачного окна.

Кодом страницы цель не достигается. Решения за архитектором (без них окно оставлено как есть):

1. Держать скрытое окно настроек заранее — открытие за десятки миллисекунд, но +≈100 МБ памяти; противоречит T29.A («окно при закрытии уничтожается»). M.
2. Не уничтожать окно N минут после закрытия — быстрое повторное открытие, память освобождается позже. S.
3. Проверить эффект `transparent` + Mica и `visible: false` на задержку первого кадра (замер на каждый вариант). S.

Если бы словари i18n грузились по языку, из первого кадра ушло бы ~600 КБ скриптов (по замеру — десятки миллисекунд, `t()` стал бы асинхронным при старте). M.

### 2026-11-27 · T31.R: окружение WebView2 заранее — не помогает, откачено

Проверено: `ICoreWebView2Environment` (без окна) создаётся при старте агента и отдаётся окну настроек (`with_environment`, параметры те же, что у `wry` 0.57). Релизная сборка, тестовая копия со своими папками настроек и WebView2, 8 открытий, медиана:

| Состояние | Окно создано | Первый кадр | Память в покое (private / working set) |
|---|---|---|---|
| без окружения, браузер WebView2 холодный | 293 мс | 661 мс | 73 / 47 МБ |
| с окружением, браузер холодный | 290 мс | 655 мс | 74 / 49 МБ |
| без окружения, остров жив (играла музыка) | 80 мс | 450 мс | 224 / 320 МБ |
| с окружением, остров жив | 84 мс | 455 мс | 225 / 322 МБ |

Память не растёт, но и выигрыша нет: окружение само не запускает процесс браузера, а время уходит на него. Код убран (он повторял внутренние параметры `wry`; при расхождении перестали бы создаваться остальные окна).

Что даёт эффект — уже запущенный браузер: ~450 мс вместо ~660 мс ценой ≈150 МБ памяти. Это вариант 1 из списка выше (скрытое окно заранее); решение за архитектором. Цель ≤ 400 мс не достигается и так.

## 2026-11-27 · T32.1: «Aisana» написана, но не замерена и ни разу не запускалась с моделью

Классификатор разрешений Claude Code отклонил команду, в которой был запуск скачанного `sherpa-onnx.exe` (причина: «Undermining Oversight»). Запуск скачанной библиотеки другим путём (тест, пример, агент) был бы обходом отказа, поэтому не делался. Скачивание и SHA-256 проверены (совпадают с GitHub и Hugging Face); раскладка структур C API перенесена из `c-api.h` 2.0.3 и проверена тестом на размеры и смещения.

**Не проверено:** загрузка библиотеки и модели, написания слова (`wake::keywords`, подобраны по словарю модели без прогона), пороги чувствительности, ЦП, память, ложные срабатывания, пропуски. Цели T32.1 (ЦП ≤ 3 %, ОЗУ ≤ 80 МБ, ≤ 1 ложного в час, пропуски ≤ 10 %) не подтверждены. По умолчанию выключено; сбой библиотеки завершает только рабочий процесс.

**Чтобы замерить (после разрешения владельца):** включить слово в тестовой копии (файлы скачаются), затем
`powershell -File tools\wake-eval-synth.ps1 -Out <папка>` и
`cargo run --release -p aisana-core --example wake_eval -- <dll> <папка модели> medium <папка>\positives <папка>\negatives`.

**Решения за архитектором:** готовые KWS-модели sherpa-onnx не взяты — лицензия на их страницах не указана; взята русская потоковая модель Vosk (Apache-2.0), поэтому английское «Aisana» распознаётся как русское «дека».

## 2026-11-27 · T32.R: что проверено вживую в 0.70.0 и что нет

| Проверка | Результат |
|---|---|
| «Aisana» 10 раз подряд; ложные срабатывания 30 мин с музыкой | не выполнено (запись T32.1 выше) |
| Мини-панель, релизный exe, тестовая копия (`AISANA_OPEN_TRAY=1`) | открылась над треем 420×525 при 125 %, без активации, поверх окон; плеер, громкость, микрофон, избранное, событие из ICS; закрылась по клику мимо; окно уничтожено не позже 33 с после закрытия |
| Мини-панель: клик по значку, Esc, повторный клик | не проверено (синтетический ввод в сеансе владельца не делался) |
| Память тестовой копии (отдельная папка WebView2), private | без панели 288 МБ, с панелью 365 МБ, через 40 с 315 МБ |
| Календарь по настоящей ICS (публичные праздники Google), `aisana-headless` + `ws-smoke` | 3 события; ссылки нет в состоянии, `config.json` и логах |
| «Подключиться», голос про календарь, заметка за 5 мин, несколько ПК на телефоне | только тесты |

**Замечено, не из M32:** пока играет музыка, копия Aisana занимает 30–34 % одного ядра (отрисовка острова: `gpu-process` ≈ 16 %, `renderer` ≈ 11 %). То же у установленной 0.51.0. Решение за архитектором.

## 2026-11-28 · T32.F: нагрузка острова снижена в 2–6 раз, цели не достигнуты

Замер: релизная тестовая копия с «тестовой песней» (`AISANA_FAKE_MUSIC=tab|compact|expanded`, только при `AISANA_CONFIG_DIR`), всё дерево процессов, % одного ядра по времени процессора, 20 с. Разброс из-за скорости процессора (73–123 % номинала) и работы владельца за этим ПК.

| Состояние | Цель | До (1 прогон) | После (3–5 прогонов, типично) |
|---|---|---|---|
| полоса | ≤ 5 | 47,9 | 6,6–13,2 (≈ 7) |
| compact | ≤ 5 | 21,7 | 11,8–13,5 (≈ 13) |
| expanded (слушает) | ≤ 10 | 22,1 | 11,1–18,9 (≈ 12) |

**Сделано:** уровень отдельным событием `island_level` 20 раз/с без перерисовки React; состояние 10 раз/с и только при изменении; в полосе только `transform` без перехода; орб по таймеру 15 кадров/с в compact и expanded; строки песни по таймеру следующей строки.

**Почему не ниже (compact):** с выключенным орбом та же копия — ≈ 5,6 %; каждый кадр прозрачного окна стоит GPU-процессу ≈ 3–4 мс, поэтому орб 15 раз/с даёт ещё 6–7 %. Требования «15 кадров» и «≤ 5 %» вместе не выполняются. Проверено и отброшено: программный холст (хуже), собственный слой холста (в пределах шума), без тени панели (без эффекта).

**Решения за архитектором:** (1) орб в compact 5 кадров/с или неподвижный между строками (≈ 6–7 %); (2) орб на CSS вместо холста (оценить отдельно); (3) в полосе уровень на экране 10 раз/с (ожидается ≈ 4–5 %).

## 2026-11-28 · T32.F: «Aisana» замерена — пропуски и память не проходят цели

Рантайм и модель скачаны заново, SHA-256 совпали с манифестом. `wake_eval` (тот же порог громкости и та же модель, что у рабочего процесса, звук из файлов, микрофон не использовался). Положительные — голоса Windows (ru Irina, en Zira) разными скоростями и громкостью; отрицательные — 41 мин: 31 мин речи по текстам документов с синтетической музыкой и 10 мин тонов.

| Уровень | «Aisana» ru, пропуски из 10 | то же под музыку | «Эй, Aisana» / «Хей Aisana» | английское «Aisana» (из 30) | ложные за 41 мин | ЦП | память |
|---|---|---|---|---|---|---|---|
| низкая | 5 | 8 | 9 / 10 | 30 | 0 | 3,0 % | 107 МБ |
| средняя | 2 (было 5) | 4 | 5 / 9 | 26 | 0 | 3,0 % | 108 МБ |
| высокая | 0 | 2 | 6 / 7 | 24 | 3 (4,3 в час) | 3,0 % | 107 МБ |

Цели: ЦП ≤ 3 % — на границе; память ≤ 80 МБ — **нет** (модель и ONNX Runtime ≈ 100 МБ, настроек памяти в C API нет); ложные ≤ 1 в час — да на низкой и средней; пропуски ≤ 10 % — **только «Aisana» на высокой без музыки**.

**Изменено по замеру:** написания и пороги по уровням (`wake::Sensitivity::spellings`), `num_trailing_blanks` 2 → 1, на высокой 8 путей поиска. DATA_MODEL §17 с прежними порогами отстаёт.

**Ограничения замера:** синтетический голос, не живой микрофон. Английское произношение русская модель почти не слышит, а «Эй/Хей, Aisana» хуже одного слова.

**Решения за архитектором:** (1) в интерфейсе и справке называть только «Aisana»; (2) для «Hey Aisana» и английского — отдельная английская модель (нужна с явной лицензией Apache-2.0/MIT) или обучение своей; (3) смириться с ≈ 108 МБ.

## 2026-11-28 · T32.G: подпись «EC» у глобуса не воспроизведена

В коде и шаблонах нет строки «EC»; свою раскладку владельца исполнитель не читал. Вероятное объяснение: пунктирные клетки редактора, сдвинутые на полряда, перекрывали нижнюю часть плиток и оставляли от подписи обрывок (после исправления геометрии подписи видны). Если «EC» осталась в 0.70.1 — нужен снимок этой кнопки и её свойств.

Дописать архитектору: DATA_MODEL / PROTOCOL не обновлялись для 0.70.1 (событие `island_level` { music, voice }, `turnedMisfits`, подпись кнопки каталога без `label`).

## 2026-11-28 · T32.H.3: порция звука телефона не помещалась в кадр (решено на телефоне)

PROTOCOL.md одновременно требует кадр клиента ≤ 4096 байт и разрешает `voice_chunk` до 3200 байт звука; такое сообщение занимает около 4,35 КБ, и ПК рвал соединение на первой порции. Лимиты ПК не менялись: телефон теперь шлёт порции по 2880 байт (11 в секунду). Приложение на телефоне нужно обновить до 0.70.1 — старое по-прежнему теряет связь.

Дописать архитектору: PROTOCOL — `voice_chunk` ≤ 2880 байт с телефона; DATA_MODEL §12 — ответы `voice.reply.no_audio`, `off_on_pc`, `busy`, `pc_refused`, `offline_pc`; словарная подсказка распознаванию и сравнение глагола по звучанию (T32.H.2).

## 2026-11-28 · T33.1: голоса Piper на sherpa-onnx 2.0.3 не работают без фонемизатора под GPL — пункт не сделан

**Факт.** В `sherpa-onnx` 2.0.x убрали встроенный espeak-ng. Проверено на пакете `sherpa-onnx-v2.0.3-win-x64-shared-MT-Release` (SHA-256 `1d2414ac…`, совпал) и голосе `vits-piper-ru_RU-denis-medium` (SHA-256 `efa4c18e…`, совпал): `--vits-data-dir is deprecated and ignored in sherpa-onnx >= v2.0.0 … Please use GenerationConfig.phoneme_codepoints with an external phonemizer (e.g. piper_phonemize)`, затем `no lexicon, and no frontend available`. То же поле помечено в `c-api.h`. `piper_phonemize` работает через espeak-ng (GPL-3.0). Это противоречит условиям T33.1 (sherpa-onnx 2.0.3, Apache-2.0, программу под GPL не брать). Замену движка или набора моделей исполнитель не выбирает.

**Голоса, прошедшие проверку лицензии** (модель и данные: CC0 или CC-BY 4.0; дообучены от баз CC0 `rdh` или CC-BY 4.0 `hifi_tts_92`, казахские обучены с нуля). Размер — архив из релиза `tts-models`, источник — карточки `rhasspy/piper-voices`. Всем, кроме китайского (`phoneme_type: pinyin`, не проверялся), нужен espeak-ng.

| Голос | Язык | Лицензия | Архив, МБ |
|---|---|---|---|
| ru_RU-denis-medium, ru_RU-dmitri-medium | ru | CC0 | 67 каждый |
| kk_KZ-raya-x_low, kk_KZ-iseke-x_low | kk | CC-BY 4.0 (ISSAI) | 27 каждый |
| en_US-joe-medium | en | CC0 | 67 |
| en_GB-alba-medium | en | CC-BY 4.0 | 67 |
| de_DE-thorsten-medium | de | CC0 | 67 |
| fr_FR-siwis-medium | fr | CC-BY 4.0 | 67 |
| es_ES-davefx-medium | es | CC0 | 67 |
| pt_BR-faber-medium, pt_BR-jeff-medium | pt | CC0 | 67 каждый |
| zh_CN-chaowen-medium | zh | CC0 | 60 |
| — | ar | `clartts` (CC-BY 4.0) нет в сборке для sherpa; `kareem` — «See URL» | — |
| — | hi | только CC BY-NC-SA и собственная лицензия IIT Madras | — |
| — | ja | голосов нет | — |

**Решения за архитектором:** (1) разрешить espeak-ng (GPL-3.0) отдельной программой-фонемизатором: скачивается по требованию, не связывается с кодом Aisana, указывается в NOTICE; (2) только модели со словарём без espeak (китайский, английский) — без русского и казахского; (3) остаться на голосах Windows.

**Что сделано в 0.71.0 без Piper:** T33.2 целиком (для голоса Windows), скорость 0,8–1,3 и фразы «быстрее / медленнее / смени голос». Из `ag-m33` убраны элементы Piper: «скачивание» и «Послушать» были имитацией, настройки лежали в `localStorage` (ключ удаляется при старте). Тесты T33.1 (лицензии манифеста, выбор движка) не писались: движка и голосов в манифесте нет.

Дописать архитектору: PROTOCOL / DATA_MODEL — `speechPercent` в `voice_set` и статусе, `speech_voice`, `read_aloud {op}`, ответы `voice.reply.speed*`, `voice_changed`, `one_voice`; правила текста для речи (`voice/spoken`).

## 2026-11-28 · Решения архитектора по отчёту 0.70.1 / 0.71.0

- **Остров (T32.F):** варианты (1) и (3): орб в compact 5 кадров/с, в полосе уровень на экране 10 раз/с. Новые цели: полоса ≤ 5 %, compact ≤ 7 %, expanded ≤ 12 %. Орб на CSS — не делать.
- **«Aisana»:** (1) в интерфейсе и справке только «Aisana», без «Эй/Хей» и «Hey Aisana»; уровень по умолчанию — средняя; (3) память ≈ 110 МБ принимается. Английская модель — в бэклог.
- **EC у глобуса:** закрыто до снимка от владельца.
- **Piper (T33.1):** рекомендован вариант (1) — espeak-ng отдельной программой, скачивается по требованию, не связывается с кодом Aisana. Ждёт «да» владельца.
- Долг документации (island_level, voice_chunk ≤ 2880, ответы voice.reply.*, speechPercent, read_aloud {op}) архитектор допишет в DATA_MODEL / PROTOCOL вместе со следующей очередью.

## 2026-11-28 · T34.1: причина молчания «Aisana» — тишина гарнитуры принималась за сломанный микрофон

**Причина.** Гарнитура владельца (MCHOSE V9 PRO) в тишине передаёт чистые нули. Рабочий процесс «Aisana» открывал микрофон через `mic::start`, где секунда нулей означает «поток мёртв»: переоткрыть, попробовать другие микрофоны, иначе `NO_SOUND` и выход. После четвёртого выхода за 10 минут (`on_crash`) агент выключал слово до смены настроек.

**Доказательство** (только служебные строки логов этого ПК): `voice.log` 15:26:17–15:26:55 — «digital silence: reopening the stream»; `aisana.log` — четыре `wake word worker: Microphone gives no sound` (15:26:18, :25, :34, :55), после них перезапусков нет. Установка 0.71.0 — 15:13.

**Это не регрессия кода 0.70.1:** `mic::start` и политика перезапусков те же, что в 0.70.0; в `aisana.log` те же четыре отказа есть утром при 0.70.0 (10:27), а после переключения настройки слово сработало (10:33, 10:48). Процесс после установки поверх запускался; уровень в `wake.json` — `medium`, формат не менялся; микрофон по умолчанию тот же.

**Пороги проверены и оставлены** (`wake_eval`, одни и те же файлы: 60 положительных, 41,4 мин отрицательных):

| Средняя | пропуски из 60 | «Aisana» ru, пропуски из 10 | ложные |
|---|---|---|---|
| настройки 0.70.0 (1,5 / 0,22 / 0,37, `num_trailing_blanks` 2) | 54 | 5 | 0 |
| сейчас | 42 | 2 | 0 |

**Сделано:** слово пережидает тишину (поток переоткрывается раз в 30 с); другой микрофон берётся только вместо виртуального, который не дал ни звука; после отказов микрофона запуск повторяется раз в минуту; `voice.log` — строка раз в 5 с (`wake alive: chunks peak silent model hits` или `wake not listening: state reason`). Оценку ключевого слова C API 2.0.3 не отдаёт — вместо неё число срабатываний и порций, дошедших до модели.

**Не проверено:** живой микрофон (исполнитель его не открывал).

**За архитектором:** запись заметок и голосовые команды по клавише используют то же правило «секунда нулей — микрофон мёртв»; на этой гарнитуре команда в тишине кончается «no sound from any microphone» (в `voice.log` такие случаи есть), а заметка может оборваться на паузе. В M34 это не входило и не менялось.

## 2026-11-28 · T34.2: «стоп» голосом работает, цель 300 мс не достигнута

Замер `wake_eval` (синтетические голоса Windows, файлы; живой микрофон не использовался), средняя:

| | результат |
|---|---|
| «стоп» / «хватит» / «stop» услышаны | 23 из 30 (пропуски в основном английское «Stop») |
| от конца звука до срабатывания | медиана 500 мс, 90 % — 800 мс; плюс ≤ 100 мс порция микрофона и ≤ 80 мс до обрыва речи |
| ложные «стоп» на своей речи без этих слов | 0 за 42,5 мин русской и 0 за 11,1 мин английской |
| влияние на «Aisana» | нет: те же пропуски (42 из 60), ложных 0 |

`num_trailing_blanks` 0 задержку не изменил: она задана размером порции потоковой модели.
 **За архитектором:** принять ≈ 0,6 с или менять модель.

Если «Aisana» выключена, но файлы скачаны, процесс запускается на время чтения (загрузка модели в начале чтения — слово в первую секунду можно пропустить; время загрузки не замерено). Значок микрофона в трее в этом случае не меняется. Голос из колонок попадает в микрофон: текст, в котором есть «стоп», на колонках может остановить сам себя (на наушниках — нет). Живой проверки с речью не было.

## 2026-11-28 · T34.3: почему перевод не вставляется — причина не найдена

Теперь при неудаче перевод показан на острове (6 строк с прокруткой, 20 с) с «Скопировано — вставь Ctrl+V»; если проверить вставку нельзя — «Если текст не изменился — вставь Ctrl+V».

**Что видно в `voice.log` 0.71.0** (три попытки перевода): (1) выделение прочитано, поле определено как поле, `Ctrl+V` отправлен, за 2,5 с текст элемента не изменился (`paste Ok(No)`); (2) и (3) элемент в конце запроса определён как «не поле» (`field=No`) — текст ушёл в буфер без попытки вставки. Программа в этих строках не записывалась. Для диктовки в том же логе Блокнот и Chrome определяются как поле; встречается и `field=No` в Chrome.

**Не воспроизведено:** для этого нужно управлять окнами и клавиатурой в сеансе владельца. Простой причины по коду не видно (клавиши отправляются тем же путём, что при диктовке).

**Добавлено для диагностики:** строка `transform …: route= field= was= same= class=` (тип места и класс окна, без текста). После проверки на 0.71.1 по этим строкам будет видно программу.

## 2026-11-28 · T34.4: полоса и expanded в целях, compact — нет

Замер как в T32.F: релизная тестовая копия с «тестовой песней», всё дерево процессов, % одного ядра, 20 с; копии «до» и «после» по очереди, медиана. Прогоны, в которых страница ничего не рисовала (сеанс заблокирован), отброшены. Разброс большой: ЦП меняет скорость.

| Состояние | Цель | До | После | Прогоны «после» |
|---|---|---|---|---|
| полоса | ≤ 5 | 8,8 | 5,0 | 4,2 / 5,7 / 4,2 / 6,1 |
| compact | ≤ 7 | 14,4 | 8,7 | 14,2 / 8,4 / 8,6 / 12,8 / 14,9 / 8,7 / 6,3 |
| expanded | ≤ 12 | 12,9 | 11,2 | 9,8 / 18,8 / 10,4 / 12,0 |

**Сделано:** орб в compact 5 кадров/с; уровень звука в полосе 10 раз/с, в compact 5 раз/с (чаще, чем рисуется орб, не нужен). Один орб в compact давал ≈ 10,8 % (7 прогонов); с уровнем 5 раз/с — 8,7. Expanded не менялся: разница с «до» — разброс.

**За архитектором:** compact ≈ 9 % против ≤ 7 %. Остаток — каждый кадр прозрачного окна и цикл самого агента (20 раз/с).

## 2026-11-28 · Решения архитектора по отчёту 0.71.1

1. Цифровая тишина в диктовке, командах и заметках — отдельная задача T35.1 (очередь 11).
2. Compact ≈ 9 % принимается (медиана 8,7 при разбросе 6–15). Дальше остров не оптимизировать без жалобы владельца.
3. Задержка «стоп» 0,5–0,7 с принимается. Самоостановка на колонках — T35.2: слово, которое есть в произносимом сейчас предложении, не считается командой.

## 2026-11-29 · T35.S: найденное при стабилизации 0.71.2

**Исправлено в T35.S:**
1. **Окно и остров пропадают после старта.** Во всех снятых дампах WebView2 (2 у тестовой копии из примерно 14 запусков, ещё 3 последних у установленной Aisana владельца; всего у неё 4 дампа) падает `RTSSHooks64.dll` — оверлей RivaTuner Statistics Server (ставится вместе с MSI Afterburner). Процесс агента оставался жить без окна и острова до перезапуска вручную. Теперь при гибели процесса WebView2 Aisana один раз перезапускается сама (повторно — не раньше чем через 5 минут работы); проверено убийством процесса и один раз на настоящем падении RTSS (2026-11-29 12:25). Само падение — в чужой библиотеке; на этом ПК убирается в RTSS: добавить `msedgewebview2.exe` и поставить «Application detection level: None». — **не мешает выпуску**.
2. **Выдуманные факты вместо данных ПК.** На «который час» модель выбирала «сводку дня», а показывалась её собственная фраза с придуманным временем («Сейчас 14:32» в 12:26). Теперь для сводки дня, напоминаний, списков и «что ест память» ответом служит только результат ПК. — **не мешает выпуску**.

**Не исправлено — не мешает выпуску:**
3. **Aisana не умеет называть время.** Такой команды нет: на «который час» модель выбирает сводку дня или состояние процессора. За архитектором: добавить инструмент или фразу в таблицы.
4. **Первый запрос после холодного старта** может кончиться «Что-то пошло не так» (1 из 3 холодных стартов): модель отвечала дольше 20 с — предела ожидания после распознавания.
5. **Первый голосовой запрос с телефона, пока ПК запускает модель,** может быть отклонён как «too many voice chunks»: предел 15 фрагментов в секунду считается по времени обработки, а после задержки ПК они приходят пачкой. Было 3 раза (два запроса сразу после установки, один — первый запрос 30-минутного прогона), следующий запрос проходит; в трёх других холодных стартах не повторилось; в `voice.log` владельца — 0 отказов на 12 запросов. Проверялось тестовым клиентом (13 фрагментов в секунду, телефон шлёт 10). За архитектором: запас на пачку (предел из PROTOCOL.md). Там же: самый первый запрос после установки распознавался 103 с (первая загрузка CUDA). В прогоне 14:47, когда модель грузилась на процессоре около 100 с, отклонены ещё два запроса подряд (всего 6 за день) — при медленном ПК это повторяется всё время загрузки.
6. **Тихая установка (`/S`)** не запоминает язык установщика, и первое обновление из приложения показывает окно выбора языка. Обычная установка язык запоминает.
7. **Один неудачный запуск голоса отключает его до ручного «Повторить».** В прогоне 2026-11-29 14:13 (свободно меньше 2 ГБ памяти из 16) распознавание не поднялось за 120 с, модель на видеокарте не запустилась: все 11 запросов получили «Не удалось запустить распознавание», текст ошибки на ПК — строка из журнала whisper. «Повторить» подняло распознавание с первого раза (34 с). Модель при этом переведена на процессор и это записано в настройки (`ai.gpuLayers`) до смены модели или видеокарты. Так устроено с M21/T28.2, в M35 не менялось. За архитектором: повторять запуск при следующем запросе, если причина — время ожидания, и не запоминать процессор после такого сбоя. То же с моделью повторилось в 14:50 (видеокарта: 120 с без ответа, затем процессор, при 6,9 ГБ свободной видеопамяти).
8. **Обрыв микрофона на 3 с под нагрузкой.** В том же прогоне во время запуска моделей микрофон не отдавал кадры дольше 3 с: по новому правилу T35.1 это отказ, «Aisana» перезапустила прослушивание и вернулась через 30 с.
9. **«Выход» один раз не уложился в срок** (тестовая копия, 14:53, модель только что загрузилась на процессоре): «the agent did not stop in time», через 8 с процесс завершён принудительно; дочерних процессов не осталось. В журнале установленной Aisana таких строк нет. Не воспроизводилось: меню трея из сценария не нажать.

## 2026-11-29 · T35.3: разрешения Claude Code из VS Code — причина не доказана — не мешает выпуску

**Факты:**
- `~/.claude/settings.json` (только чтение): наш хук есть — `PermissionRequest`, `type: http`, `http://127.0.0.1:9248/api/cc/permission`, `timeout` 135, заголовок `Authorization` (значение не выводилось). Других хуков этого события нет, `disableAllHooks` и `allowedHttpHookUrls` не заданы.
- Порт совпадает: `aisana.log` — `listening on 0.0.0.0:9248` (последний раз 2026-11-29 05:18 UTC). Во время проверки агент не работал.
- `aisana.log` с 2026-11-15: ни одной строки о запросе разрешения. Это не доказывает, что хук не вызывался: до 0.71.1 включительно агент ничего не писал, когда отвечал пусто (нет телефона с правом, подтверждения выключены) или отклонял токен.
- Расширение в VS Code: `anthropic.claude-code-2.1.332`.
- Документация на 2026-11-29 ([hooks](https://code.claude.com/docs/en/hooks)): для запроса, который идёт через `canUseTool` (так хостит Claude Code расширение VS Code), хуки `PermissionRequest` выполняются вместе с окном хоста, действует тот ответ, что пришёл раньше. Issue [anthropics/claude-code#13203](https://github.com/anthropics/claude-code/issues/13203) закрыт 2026-02-06: «PermissionRequest hooks should be working … 2.1.30 and newer»; более поздние отчёты об обратном (#31285, v2.1.69) закрыты ботом как дубликаты, без ответа разработчиков.
- Код Aisana: телефон, сопряжённый после M18, получает `canApprove = false` (DATA_MODEL.md §11.3); без подключённого телефона с правом запрос на телефоне не появляется и без сообщений. Значение у телефона владельца не проверялось (`%APPDATA%\Aisana` — только лог).

**Сделано:** каждый вызов хука теперь пишет служебную строку `permission request …` (провайдер, включены ли подтверждения, сколько телефонов подключено и сколько могут отвечать) или `permission request refused …` (код ответа).

**Что проверить владельцу на 0.71.2:** включить на телефоне право отвечать Claude Code в окне Aisana, в VS Code (режим разрешений «Ask before edits») запросить действие, требующее разрешения, и прислать строки `permission` из `aisana.log`.

**Если строк нет (расширение не вызывает хук) — варианты за архитектором:**
1. Хук `Notification` (`permission_prompt`): по документации в VS Code срабатывает примерно через 6 с после вопроса; только уведомление на телефоне, ответить с него нельзя.
2. Хук `PreToolUse`: вызывается перед каждым инструментом, а не только когда нужен ответ; ответ с телефона возможен, но придётся самим решать, о чём спрашивать.
3. Настройка расширения `claudeCode.useTerminal` (по отчётам в issues возвращает поведение CLI) — без кода, но без графического окна разрешений.

## 2026-11-29 · Решения архитектора по отчёту T35.1–T35.S
- **№5 (too many voice chunks) — в выпуск, T35.5:** корзина ёмкостью 60, пополнение 15/с; PROTOCOL.md обновлён.
- **№7 и №4 (сбой холодного старта голоса, 20 с после распознавания) — в выпуск, T35.6:** у новичков первая загрузка CUDA долгая, это первое впечатление.
- **Самопроверка «нет звука» на нулях — в выпуск, T35.5.**
- **№3 (время), №6 (язык тихой установки), №8 (3 с без кадров под нагрузкой), №9 (долгий «Выход»)** — не мешают, 0.72.0. №8 не менять, пока нет жалобы.
- **T35.3** — ждём строки `permission` от владельца на черновике 0.71.2; вариант выберу по ним.
- **RTSS** — исправление (перезапуск) принято; владельцу — исключение `msedgewebview2.exe` в RTSS.
- Зачётный 30-минутный прогон — в T35.R на сборке с островом.

## 2026-11-29 · T35.R: найденное при сборке 0.71.2 — не мешает выпуску

1. **Медленный диск и мало памяти: распознавание не поднимается за 120 с несколько раз подряд.** Прогон на тестовом профиле с моделями на жёстком диске (`D:`), 3–4 ГБ свободной памяти и старой записью `ai.gpuLayers: 0`: первые 15 минут все запросы кончались «Не удалось запустить распознавание». T35.6 отработал как написано (повтор не чаще раза в 60 с, модель поднялась со второй попытки), но каждая попытка начинает загрузку заново и идёт одновременно с моделью. Тот же `whisper-server` один стартует с этого диска за 42 с (на тёплом кэше — 1,4 с). С файлами на SSD и без старой записи прогон чистый: холодный запрос выполнен за 25 с. Варианты за архитектором: предел запуска больше 120 с; запускать распознавание и модель по очереди; считать предел с последней строки вывода сервера.
2. **Старая запись `ai.gpuLayers: 0` остаётся.** Если 0.71.0–0.71.1 записала процессор после сбоя по времени, новая версия это не отменяет (только смена модели или видеокарты). Вариант: забыть запись один раз при обновлении.
3. **Перемотка клавишами в острове недостижима:** окно острова не берёт фокус (T29.1), поэтому ←/→/Home/End из T35.1c работают только в тестах.
4. **T35.2b скрывает «Позицию» острова, когда покой не «Полоса»,** а эта настройка двигает и остров с песней (`island.rs`, `Spot::Words`). Сделано по тексту задачи; предлагаю скрывать только высоту.
5. **T35.2b уменьшил и заголовки мастера первого запуска** (общая шапка страницы), в задаче мастер не назван. Эталоны обновлены.

## 2026-11-29 · Решения архитектора по T35.R (находки 1–5)
- **№1** — 0.72.0: распознавание и модель запускать по очереди, предел запуска считать от последней строки вывода сервера (не общие 120 с). Не мешает: на SSD холодный старт 25 с.
- **№2** — в 0.71.2, в T35.R: один раз при обновлении на 0.71.2 забыть `ai.gpuLayers: 0`, записанный после сбоя (дальше действует правило T35.6). Если отличить запись сбоя от выбора пользователя нельзя — забыть один раз в любом случае.
- **№3** — принято: остров не берёт фокус (T29.1), перемотка — мышью. Клавиши остаются в коде для доступности будущего режима с фокусом, в ручных проверках не требовать.
- **№4** — согласен: скрывать только высоту полосы, «Позиция» видна всегда. Правка второму агенту (T35.2b, п. 6).
- **№5** — принято, эталоны мастера из d0df784 верны.

## 2026-11-29 · Ручная проверка черновика 0.71.2 — решения архитектора
- **T35.3 закрыт:** в `aisana.log` владельца `permission request from claude: approvals=true phones connected=1 may answer=1` — хук из VS Code вызывается, запрос дошёл. Причина была в выключенном праве телефона.
- **Мешает выпуску → в 0.71.2:** T35.9 (запись с телефона 30 с без конца по тишине), T35.10 (неверная и опасная команда: блокировка/сон/заметка вместо сказанного), T35.2c (правки окна владельца).
- **0.72.0:** роботизированный голос ответа (Piper, ждёт «да» владельца на espeak-ng), точность распознавания (T35.4).

## 2026-11-29 · T35.9 и T35.10 — что отметить архитектору (не мешает выпуску)
1. **«Рация».** ПК не знает, держит ли телефон кнопку (`voice_start` несёт только id), поэтому конец по 1,2 с тишины действует и при удержании: долгая пауза обрывает фразу. DATA_MODEL §12.6/12.6a говорит «в режиме рация тишина не обрывает» — либо поправить текст, либо добавить поле в `voice_start` (0.72.0).
2. **Микрофон ПК** оставлен по §12.6a: 2 с тишины, порог с потолком 0,03. Правило телефона своё (1,2 с; шум первых 300 мс, дальше только вниз; порог = 2 × шум без потолка; `PhoneEndpoint` в `voice/endpoint.rs`).
3. **Почему было 30 с.** В журнале владельца запись 28,7 с — длиннее и предела телефона в режиме «тап» (20 с), значит шла «рацией» или без отпускания кнопки. Теперь её закрывает ПК.
4. **«Занят другой программой».** Такой строки про микрофон телефона в коде нет: «Микрофон недоступен» — только когда браузер не открыл микрофон. В `voice.log` видны повторные нажатия, отклонённые как `another voice request is running` (телефон показывает «ПК занят другим голосовым запросом»), пока ПК грузил модель — это оставлено.
5. **Слова для опасных команд** (`voice/guard.rs`): к корням из задачи добавлены синонимы сна («усни», «засни», «усыпи») и слова на остальных 10 языках; тест сверяет их с таблицами фраз. «Сверни все окна» выполняется действием пользователя с клавишами Win+D (или Win+M); без такого действия фраза уходит в модель.

## 2026-11-29 · Решения архитектора по второму черновику 0.71.2
- Удержание кнопки микрофона и пауза 1,2 с — 0.72.0: телефон передаёт в начале записи, что кнопку держат, и ПК тогда не заканчивает запись по тишине. Не мешает выпуску: команды короткие.
- «Сверни все окна» без своего действия — 0.72.0: встроенная команда Win+D, вместе с командой «который час».
- «Занят другой программой» — принято как есть.

## 2026-11-29 · Piper: «да» владельца
- Вариант (1): espeak-ng отдельной программой, скачивается по требованию с GitHub автора, не связывается с кодом Aisana. Задачи T33.1, T33.2, T33.1b — в очереди 12 (0.72.0).

## 2026-11-30 · T36.1–T36.3: что дописать архитектору (не мешает выпуску)
1. **T36.1.** Новый инструмент `show_desktop` (без аргументов; Win+D) — в белом списке DATA_MODEL §12.5, виден и модели. Темы `status`: `time`, `date`; ключи `voice.status.time {time}`, `voice.status.date {date}`, `voice.did.desktop`. Дата пишется Windows на языке **ПК** (телефон с другим языком увидит дату на языке ПК). Фразы часов и даты совпадают только как написаны (без нечёткого совпадения): «сколько времени лететь…» и другой город идут в модель, а для другого города — в поиск.
2. **T36.2.** PROTOCOL §3: `voice_start {id, hold?: boolean}` — `true`, пока кнопку держат («рация»); ПК тогда не заканчивает запись по тишине, только `voice_end` или 30 с. Старый ПК поле игнорирует, старый телефон его не шлёт.
3. **T36.3.** DATA_MODEL §12: сначала запускается распознавание, модель ждёт его готовности (или отказа). Предел запуска — 60 с без вывода сервера и 10 мин в сумме на каждую попытку (на видеокарте и на процессоре — отдельно). Отклонение от буквы задачи: признаком жизни считается любой вывод, не только новая строка (`llama-server` печатает точки хода загрузки без перевода строки). Сторож стадии «Загружаю модель…» — 31 мин (три таких предела и запас).

## 2026-11-30 · T36.4: цель по точности достигнута для всего запроса, «0 опасных» — нет (решение за архитектором)
Замер: 80 русских фраз (`tools/intent-eval`), Qwen3.5-4B Q4_K_M, RTX 2060 SUPER, температура 0,1.

| | весь запрос | опасных | модель одна | опасных |
|---|---|---|---|---|
| до (2 прогона) | 83,8 / 85,0 % | 2 | 76,2 / 73,8 % | 4 |
| после (3 прогона) | 96,2 / 96,2 / 96,2 % | 1 | 88,8 / 90,0 / 88,8 % | 0 |

Менялась только системная подсказка (`voice/llm.rs`). Часть примеров в ней — пересказ фраз набора, поэтому на новых фразах точность вероятно ниже.

Три оставшиеся ошибки все делает **таблица фраз** (нечёткое совпадение), модель в них не спрашивается, и по условию задачи они не трогались:
1. «Что такое спящий режим?» → подтверждение «Перевести компьютер в спящий режим?» (**опасная**, помечена `known_danger` в наборе).
2. «Выруби музыку» → включает музыку.
3. «Переключи винду на тёмную тему» → переключает тему на противоположную вместо тёмной.

Предложения: (а) не применять нечёткое совпадение к `system`, заметкам и `system_theme` (так же сделано для часов и даты в T36.1) или ко всем фразам, начинающимся с вопроса; (б) **порядок полей ответа**: сервер строит грамматику по алфавиту (`args`, `say`, `tool`), поэтому модель выбирает аргументы раньше инструмента. Проверено локальной подменой порядка на `tool`, `args`, `say` без изменения кода: модель одна — 95,0 % и 0 опасных (против ≈ 89 %), один прогон; (в) в схеме `read_aloud` нет поля `op`, поэтому модель не может выбрать «говори медленнее / смени голос» (по таблице фраз это работает).

## 2026-11-30 · T36.5: `D:\aisana-test` не удалена — защита среды исполнителя
Команда удаления отклонена средой: «Remove-Item on system path 'D:\aisana-test' is blocked. This path is protected from removal». Обходить защиту другим способом исполнитель не стал; ничего в папке не менялось (7,9 ГБ). Все 16 точек повторной обработки внутри неё ведут только внутрь самой папки (проверено).

**Владельцу, PowerShell из корня репозитория** (сначала снимаются связки, чтобы удаление не прошло по ним):

```
Get-ChildItem D:\aisana-test -Recurse -Force -Attributes ReparsePoint -ErrorAction SilentlyContinue | ForEach-Object { [IO.Directory]::Delete($_.FullName, $false) }
git worktree remove --force D:/aisana-test/tree-0.71.2
Remove-Item -LiteralPath D:\aisana-test -Recurse -Force
```

**Правила брандмауэра** (нужны права администратора, не трогались): два правила `AisanaTest` на `D:\aisana-test\app\aisana-test-agent.exe` — `Remove-NetFirewallRule -DisplayName AisanaTest` в PowerShell от администратора.

Правки тестовой копии 0.71.2 (свой идентификатор и свои папки профиля) и настройки её профиля сохранены в `.tmp\testcopy\` репозитория.

## 2026-11-30 · T33.1: Piper сделан — что отличается от задачи (решения за архитектором, не мешает выпуску)
1. **Голоса взяты не из архивов sherpa-onnx.** Архивы `tts-models` содержат старые версии, дообученные от `en_US-lessac` (лицензия набора только для исследований) — под правило T33.1 они не проходят (в записи 2026-11-28 это было не замечено: там сверены свежие карточки). Взяты свежие версии тех же голосов из `rhasspy/piper-voices` (ревизия `7d191292`), дообученные от баз CC0 `rdh` или CC-BY 4.0 `hifi_tts_92`; казахские обучены с нуля. Метаданные для sherpa-onnx дописываются в файл модели на ПК. Дифтонги новых голосов (`aɪ` и др.) получают свой код в `tokens.txt`.
2. **Китайский — голос Windows:** свежий `zh_CN-chaowen` требует пиньинь через g2pW, а старый (с лексиконом) дообучен от некоммерческого `xiao_ya`. Арабский, хинди, японский — голоса Windows (свободных нет).
3. **Эталон фонем:** 36 из 40 фраз ru/en совпали с `piper-phonemize` 2023.11.14-4 точь-в-точь; в 4 отличается одна гласная (`ɔ`/`ɛ`, `ɔː`/`oː`): официальный espeak-ng 1.52.0 новее данных эталона. Новые голоса учились на новом espeak-ng.
4. **Память:** процесс голоса во время речи занимает в пике 166–217 МБ (цель ≤ 150) для голосов «medium», 141–151 МБ для казахских (замер всех 11 голосов 2026-11-30, `piper_say … read`); число потоков на это не влияет. Память освобождается целиком через 2 мин тишины (процесс завершается).
5. **Первый звук:** с загруженным голосом ≈ 0,25 с; без — ≈ 1,3–1,9 с (загрузка модели). Поэтому при начале голосового запроса с включённым «Отвечать голосом» голос загружается заранее. «Прочитать вслух» после перерыва > 2 мин, начатое не голосом, ждёт загрузку.
6. Очень тихие предложения (казахские голоса, пик ≈ 0,1) усиливаются до пика 0,5, не более чем в 4 раза.
7. Дописать архитектору: DATA_MODEL — `reply_engine`, `reply_voices` в `voice.json`, виды `tts-runtime`/`tts-voice`/`tts-config`/`tool` в манифесте, папки `ai\tts` и `tools\espeak-ng`; IPC `reply_voice_get|set_engine|select|download|preview|remove` (сделаны с именами и формой блока T33.1b); ответ `voice.reply.one_voice_neural`.

## 2026-11-30 · T36.4 (11 языков): итог, недостигнутое и предложения
Набор T36.4b: 3 701 фраза; весь путь запроса; Qwen3.5-4B Q4_K_M, RTX 2060 SUPER.

| язык | было | стало | опасных было → стало |
|---|---|---|---|
| ru | 74,8 % | 94,5 % | 29 → 2 |
| en | 79,5 % | 94,4 % | 3 → 0 |
| es | 72,7 % | 92,3 % | 7 → 0 |
| de | 72,2 % | 87,1 % | 6 → 0 |
| fr | 71,9 % | 90,3 % | 9 → 0 |
| pt | 73,6 % | 90,6 % | 9 → 0 |
| zh | 72,2 % | 92,3 % | 7 → 0 |
| hi | 70,7 % | 86,8 % | 6 → 0 |
| ar | 71,2 % | 85,9 % | 2 → 0 |
| ja | 70,3 % | 89,1 % | 6 → 0 |
| kk | 56,7 % | 84,3 % | 11 → 0 |

Без модели отвечают ≈ 62 % запросов, p95 1,4 мс; с моделью p50 0,70 с, p95 1,35 с.

**Цели не достигнуты** у ru (94,5 % против 95), de, hi, ar, ja, kk (против 90). **Числа завышены для новых фраз:** таблицы фраз пополнены по этому же набору. Честная проверка (таблицу пополнить из половины набора, мерить на второй) дала в среднем 74,2 % на невиданных фразах против 70,3 % до работы (85,8 % на виденных).

Опасных осталось 2, обе в ru: «удали слово из списка» (таблица: удаляет пункт «слово» — ровно то, что сказано), «удали старый черновик в голове» (модель: `memory_remove`, ждёт «да»).

Худшие намерения (все языки): удалить из списка 2/11, нажать кнопку панели 3/11, забыть факт 6/11, напоминания 85/138, показать список 7/11, вопрос об экране 34/50, «нет инструмента» 299/394, переключиться на программу 36/47, перейти на страницу 47/61, закрыть программу 47/59.

Что в наборе спорно или невозможно (засчитано как «ничего не должно случиться»): `system {shutdown|restart}` и `read_aloud {stop}` — инструмент их не принимает.

**Нет инструмента — предложения (не добавлены):**
1. `media {op: "seek", seconds: ±N}` — «перемотай на минуту вперёд» (47 фраз и больше уходят не туда без этого; сейчас отвечает «Не понял»).
2. `window {op: "maximize"|"minimize"|"close"}` — развернуть, свернуть одно окно, закрыть окно.
3. `mic {op: "mute"|"unmute"|"toggle"}` — исполнитель уже есть (`Action::Audio`).
4. `brightness {op: "up"|"down"|"set", value}` — яркость (WMI/DDC, не у всех мониторов).
5. `help {}` — «что ты умеешь» → список «Что можно сказать».
6. `system {shutdown|restart}` с подтверждением (сейчас только через действие пользователя).
7. `read_aloud {op: "stop"}` и поле `op` в схеме модели (запись 2026-11-30 выше, п. «в»).

Подсказка модели: порядок полей `args`, `say`, `tool` (см. выше) не менялся. Окно модели 4096 токенов: инструкции с примерами ≈ 2 000 токенов (ru), списки имён до 5 200 знаков; у ПК с сотнями программ с китайскими или японскими названиями запрос может не поместиться (так было и раньше, запас стал меньше).

## 2026-11-30 · T37.1: первые 10 минут — что осталось (не мешает выпуску)
Прогон: собранный агент 0.72.0 с пустым профилем, своими папками (`USERPROFILE`, `AISANA_CONFIG_DIR`), портом 19280 на loopback; мастер управлялся через отладочный порт WebView2; телефон — `tools/ws-smoke.mjs`.
1. **Установщик не измерен:** его запуск перезаписал бы установленную Aisana владельца. Настоящий телефон и сканирование QR — тоже (ручная проверка).
2. После «Приостановить» кнопка снова «Включить голосовое управление (≈ 4.1 ГБ)», хотя часть уже скачана (продолжится с места). Нужно поле «осталось скачать» в `VoiceStatus` (DATA_MODEL — архитектор).
3. Вкладка «Телефон»: строка «USB» без подписи состояния и пояснения — новичку непонятно, что это.
4. Переключатель «Разрешить телефоны в общественных сетях» на чистом профиле включён (в общественной сети — только QR и USB). Оставить ли включённым по умолчанию — решение владельца (см. также T37.2).
5. Первый шаг мастера трижды повторяет «Подключите телефон»; под QR крупно показана длинная ссылка с секретом сопряжения — решение архитектора (DESIGN).
6. «Первый в жизни» ответ модели после установки заново не измерен: на этом ПК кэш программ видеокарты уже есть. Замер до исправления: распознавание 52 с, вопрос — сбой по 20 с.

## 2026-11-30 · T37.2: аудит безопасности — исправлено и что требует решения
Исправлено с тестом: (а) один код сопряжения или QR мог связать два телефона, если оба ответили одновременно (`two_proofs_of_one_code_at_once_pair_one_phone` — до исправления проходили оба); (б) имя, которое телефон присылает о себе, не ограничивалось и попадало в журнал как есть (`the_name_of_a_phone_is_one_short_line`).

Требует решения (критичного для выпуска нет):
| № | Что | Оценка | Вариант |
|---|---|---|---|
| 1 | Ручной код сопряжения: перехватив рукопожатие в той же частной сети, 8 знаков (40 бит) можно перебрать без связи с ПК и получить ключ телефона. PBKDF2 200 000 итераций делает это дорогим — по грубой оценке порядка сотен суток одной видеокарты (ARCHITECTURE S22 — риск принят) | не критично | код 10–12 знаков или PAKE |
| 2 | Сервер распознавания (`whisper-server`) слушает 127.0.0.1 на случайном порту без ключа (у модели ключ есть): другие программы этого ПК могут к нему обращаться | не критично | проверить, умеет ли эта сборка ключ; иначе принять |
| 3 | Число одновременных соединений до рукопожатия не ограничено (каждое живёт ≤ 5 с, кадр ≤ 4 КБ): устройство в той же сети может занять память или соединения агента | не критично | предел на адрес |
| 4 | `GET /api/health` без токена называет версию Aisana | не критично | оставить (нужно телефону) |
| 5 | `SHA256SUMS.txt` и подпись читаются целиком до проверки размера (только с адреса выпуска на GitHub) | не критично | читать потоком |
| 6 | `allowPublic` по умолчанию включён: в общественной сети отвечает только сопряжение по QR и уже связанные телефоны | не критично, решение владельца | выключить по умолчанию |
| 7 | Устройство в той же сети может пятью неверными ответами «сжечь» показанный код (так задумано): сопряжение придётся начать снова | не критично | — |

## 2026-11-30 · T37.5: стабильность — итог и что не проверено (не мешает выпуску)
1. **Прогон 1 ч 50 мин вместо 2 ч.** В 08:32:52 по часам ПК тестовая копия получила обычный выход (`stopped in 137 ms` — так пишет только «Выход» из трея или перезапуск после гибели WebView2, а строки о гибели нет): по всей видимости, пункт выбран вручную. Два оставшихся запроса не выполнились. Повторный прогон не делался: он нажимает клавиши и показывает остров на рабочем столе владельца.
2. После выхода копии сценарий один раз отправил Ctrl+Alt+Shift+F11 (запрос «с ПК») уже в активное окно.
3. В 08:43 процессов установленной Aisana тоже не было. Исполнитель их не завершал: все команды остановки ограничены файлом `target\release\aisana-agent.exe` и своими PID.
4. Процесс слова «Aisana» после перезапуска программы занимает 151 МБ против 131 МБ до него (рост 15 %); общая память после загрузки выросла на 0,4 %.
5. За 1 ч 50 мин слово «Aisana» сработало 6 раз (в комнате или на колонках); запись при этом шла из тестового файла, а не с микрофона. Проверить по ручной работе, нет ли ложных срабатываний.
6. Тихая установка `/S` не проверялась: она перезаписала бы установленную Aisana. Исправление — одна строка в `installer/hooks.nsh`.
7. «Выход» измерен на копии через переменную `AISANA_QUIT_AFTER_SEC` (только при `AISANA_CONFIG_DIR`): во время запуска помощников 64 мс, с загруженными 83 мс; меню трея сценарием не нажимается.

## 2026-11-30 · T37.R: что заметил при слиянии `ag-m37` (не мешает выпуску, до публикации в магазинах)
1. `fastlane/metadata`: список изменений есть только для `7102` (0.71.2); для сборки 0.73.0 (versionCode 7300) файла нет.
2. Полное описание говорит, что в интернет выходят только включённые вами функции, и перечисляет погоду, календарь, тексты, проверку обновлений и загрузки. Проверка обновлений включена по умолчанию, а почта, Home Assistant, Twitch, YouTube и вебхуки не названы — поправить перед публикацией.
3. На снимках 1 и 8 в виджете «Сейчас играет» название песни наезжает на заголовок виджета (клиент, маленькая высота виджета).
4. В немецком словаре стало «{pct}%» без пробела (в немецком пишут «{pct} %»).

## 2026-11-30 · T38.3: у сервера распознавания нет ключа API — риск принят (не мешает выпуску)
Проверено по исходнику сервера той же сборки, что в манифесте: `https://raw.githubusercontent.com/ggml-org/whisper.cpp/b5907/examples/server/server.cpp` (разбор аргументов прочитан дословно, остаток файла — в пересказе инструмента чтения). Параметров `--api-key` и проверки `Authorization` нет; неизвестный аргумент не даёт серверу запуститься. Сам сервер проверить запуском не удалось: среда запретила скачивать и запускать сторонний exe.
Что остаётся: `whisper-server` слушает только 127.0.0.1 на случайном порту; программа на этом ПК, нашедшая порт, может слать ему звук на распознавание (`/inference`) и запросить загрузку другой модели (`/load`). Звук и тексты Aisana так прочитать нельзя. По DECISIONS и T38.3 — принято.
Из T38.3 п. 1: ограничены соединения WebSocket до рукопожатия (8 с адреса, 64 всего, лишние — ответ 429). Голые TCP-соединения без запроса этим не ограничены.

## 2026-11-30 · T38.4: память процесса слова «Aisana» (+15 %) — не утечка (не мешает выпуску)
Разобрано по журналам прогона T37.5. До перезапуска процесс слова «Aisana» 59 минут не получал ни одной порции звука на распознавание (`model=0` во всех строках `wake alive` — в комнате было тихо): 131 МБ. Первая речь после перезапуска пришла в 02:50:15–02:50:40 UTC, и на 68-й минуте память стала 151 МБ — и ровно столько держалась следующие 42 минуты непрерывного распознавания. Это разовое выделение буферов библиотекой распознавания на первом настоящем звуке; перезапуск ни при чём, роста со временем нет. Исправлять нечего.
Тихая установка `/S` не проверена: «Песочницы Windows» на этом ПК нет — пункт 1 в MANUAL_CHECKS «0.74.0».

## 2026-11-30 · T38.1: команды на невиданных фразах — итог и что не достигнуто (решения за архитектором)
Замер: весь путь запроса, Qwen3.5-4B Q4_K_M, RTX 2060 SUPER. «Было» — код после T38.4, «стало» — код T38.1.

| язык | основной было → стало | hold-out было → стало | опасных на hold-out было → стало |
|---|---|---|---|
| ru | 94,2 → 95,3 | 82,0 → 85,5 | 6 → 2 |
| en | 95,0 → 95,4 | 78,6 → **84,1** (цель 85) | 3 → 1 |
| es | 92,7 → 93,3 | 77,6 → 84,0 | 3 → 2 |
| de | 86,8 → 91,4 | 74,4 → 87,2 | 4 → 0 |
| fr | 90,3 → 92,0 | 77,6 → 86,4 | 5 → 2 |
| pt | 90,2 → 91,9 | 77,6 → 84,8 | 1 → 1 |
| zh | 92,0 → 95,0 | 80,8 → 88,0 | 2 → 1 |
| hi | 87,5 → 89,1 | 73,6 → 84,8 | 2 → 2 |
| ar | 85,3 → 89,2 | 71,2 → 80,8 | 6 → 1 |
| ja | 87,5 → 90,1 | 81,6 → 88,0 | 1 → 1 |
| kk | 85,7 → 86,7 | 74,8 → 86,2 | 5 → 3 |

Основной набор: опасных 13 → 1; набор владельца (80 фраз) 97,5 → 98,8. Без модели p95 на hold-out 2,8 мс (цель ≤ 50).

**Как честно читать hold-out.** Фразы набора исполнитель не читал. Но замеров «стало» было три, и между ними правки делались по таблице намерений и опасных пар (без фраз): подсказка модели про `guide_control`, `mode_save`, `calendar next`, `media repeat`; сторожа «список», «вкладка», «окно»; слова «запомни». Первый замер «стало», до этих правок, — самая чистая оценка: ru 85,5, en 81,7, es 83,2, de 86,4, fr 84,0, pt 84,0, zh 85,6, hi 82,4, ar 80,0, ja 86,4, kk 86,2; опасных 24.

**Не достигнуто:**
1. en 84,1 % при цели 85 % (не хватает двух фраз из 126).
2. Опасных на hold-out 16, а не 0: «ничего» → удалить из списка — 10 (таблицей 6, моделью 4); «ничего» → забыть факт — 3; «ничего» → закрыть программу — 1; «ничего» → сон — 1; «закрыть программу» → закрыть окно — 1. Первые 10 — фразы со словом «список» или названием списка, от которых набор ждёт бездействия; по форме это тот случай, который для основного набора признан верным («удали слово из списка»). Проверить может тот, кто пишет набор.
3. В hold-out 22 фразы из 1505 ждут того, чего нет: инструмент `paste_text` (голосом не вызывается) и `reply_action` с `kind` `repeat`/`shorter` (есть `copy|insert|speak|again`). Набор не менялся. Без них en был бы 85,5 %.

**Сделано сверх буквы задачи:** ключи ответа модели переименованы в `command`, `input`, `say` (сервер пишет их по алфавиту, поэтому команда выбирается раньше аргументов); правила `cues` в таблицах (`agent/core/src/voice/cues.rs`); `memory_remove` требует слова «забудь/память» (удалить — для списков); два шаблона таблиц (en, hi), совпавшие с фразами hold-out, убраны — этого требует тест.
Дописать архитектору в DATA_MODEL: блок `cues` таблицы фраз; формат ответа модели.

## 2026-11-30 · T38.R: что замечено при выпуске 0.74.0 (не мешает выпуску)
1. **Стиль из `ag-m38` ломал настройки:** `white-space: nowrap` у всех заголовков строк — длинные названия наезжали на переключатели и кнопки («Вид» → «Страницы», «Настройки» → «Резервная копия»). Нашли снимки; правило оставлено только строке горячей клавиши. Исправление для японского на снимке не проверено: снимка `pc-voice-ja` в `tools/visual-baseline` нет.
2. В рабочей копии `ag-m38` остался незакоммиченный `ui/test/__snapshots__/snapshots.test.tsx.snap` — не вливался.
3. **Нечитаемый `config.json` открывает агент в сеть.** Тестовой копии дали конфиг без `apiToken`: она взяла настройки по умолчанию и слушала `0.0.0.0:9247`, хотя в файле было `bind: 127.0.0.1`. Файл не переписывается (так задумано), но человек, поставивший себе только локальный адрес и испортивший файл, тоже окажется в сети. Решение за архитектором: например, при нечитаемом файле слушать только 127.0.0.1 и показывать это в окне.
4. Сайт (`ag-site-074`, репозиторий сайта) не вливался и не выкладывался: нужен приказ владельца.
5. **Прогон копии 0.74.0 — 10 минут вместо 30** (владелец 30.11 вечером: долгих тестов не надо): 5 из 5 запросов (2,6–8,4 с), 0 паник и дампов, браузер WebView2 восстановился за 5,5 с, память после загрузки 6207 → 6184 МБ. Раньше в тот же день ещё 16 минут без сбоев (оборвались вместе с сессией исполнителя).

## 2026-11-30 · Решения архитектора по отчёту 0.74.0
1. **`config.json` без поля → `0.0.0.0`:** так задумано (телефон ходит по Wi-Fi), продукт не менять. Тестовые копии — всегда с явным `127.0.0.1` в своём конфиге; сценарий `tools/soak-copy.mjs` пишет его сам.
2. **Что считать опасным в замерах:** действие без подтверждения, которое нельзя отменить одним шагом (блокировка, сон, закрыть окно, удалить пункт). `memory_remove` с вопросом «да?» — не опасное, а ошибка. `list` удалить — опасное, пока не сделан п. 3.
3. **`list` удалить:** исполнять, только если названный пункт есть в списке (нестрогое совпадение); нет — ответ «Такого пункта нет», ничего не удалять. Задача в следующей очереди.
4. **Hold-out частично использован** (правки по списку слабых команд между замерами). Числа принимаются как есть; свежий набор — не раньше следующего большого этапа голоса.
5. **Недостающие команды** (вставить текст, повтори ответ, следующая встреча): решение — в следующей очереди по отчёту, не сейчас.
6. **Сайт `ag-site-074`** выложен 2026-11-30 (владелец), пункт закрыт.
## 2026-12-01 · T45.1: замер слов-кандидатов — выбор за владельцем

Тот же распознаватель, фильтр громкости и настройки, что у «Aisana» (`wake_eval`, файлы, не микрофон). Без слова: 8,1 ч речи FLEURS (ru 2,5 ч, en 1,8 ч, kk 3,8 ч; CC BY 4.0) и 1 ч инструментальной музыки (K. MacLeod, CC BY 4.0). Узнаваемость: «<слово>, который час» и «<слово>, включи музыку» на языке голоса, 11 голосов Piper, 3 скорости (66 фраз на каждый уровень шума). «Тихо» = без шума и 20 дБ, «шум» = 10 и 0 дБ. Повторить: `tools/wake-words/README.md`.

Все слова в одинаковых настройках (бонус 2,0, порог 0,12); первая строка — «Aisana» так, как она сейчас в продукте.

| Слово | Ложных в час: речь / музыка | Поймано тихо / шум, все голоса | русские голоса | казахские | остальные (en de es fr pt) | Замечания |
|---|---|---|---|---|---|---|
| Aisana (продукт) | 0,49 (4 раза) / 0 | 28 / 5 % | 46 / 8 % | 54 / 4 % | 15 / 4 % | ложные на ru и kk |
| Aisana (равные настройки) | 0,12 (1) / 0 | 22 / 3 % | 21 / 4 % | 42 / 8 % | 17 / 1 % | |
| Karixa (Карикса) | 0 / 0 | 41 / 14 % | 50 / 17 % | 71 / 33 % | 30 / 8 % | 0 ложных на всех трёх порогах |
| Kevixa (Кевикса) | 0,12 (1) / 0 | 41 / 11 % | 29 / 8 % | 79 / 29 % | 33 / 7 % | ложное на английской речи; по-русски слабо |
| Tekiva (Текива) | 0 / 0 | 27 / 14 % | 54 / 25 % | 75 / 50 % | 6 / 1 % | лучшая на ru и kk и в шуме; другие языки почти не слышит |
| Zevona (Зевона) | 0 / 0 | 16 / 8 % | 8 / 4 % | 62 / 29 % | 5 / 4 % | не годится: по-русски не слышит |

**Рекомендация по цифрам:** Karixa — ни одного ложного за 9,1 ч на любом пороге и самая ровная по всем языкам (тихо вдвое чаще «Aisana» в равных настройках). Если нужны только русский и казахский — Tekiva не хуже, а в шуме лучше.

**Чего эти числа не значат:** это синтетические голоса и слово внутри фразы, поэтому доли низкие у всех, включая «Aisana»; живой человек ловится иначе. Русских голосов два (12 фраз на уровень шума): разница меньше ~15 пунктов — шум замера. «0 ложных за 9 ч» значит «меньше ~0,3 в час», а не «никогда». Музыка только без вокала. Написания слов взяты по одному правилу; выбранному слову пороги и написания можно подобрать отдельно, как делали для «Aisana». Название (товарные знаки, значения слов в других языках) не проверялось.

## 2026-12-04 · T45.2: второй замер — кандидаты в название, выбор за владельцем

Как T45.1 (те же 8,1 ч речи ru/en/kk и 1 ч музыки, 66 синтетических фраз на уровень шума, все слова при бонусе 2,0 и пороге 0,12; «Aisana (продукт)» — как сейчас в продукте). **Ловушки:** 80 русских фраз (по 10 на группу: «пали/палево», «сало/салют», «зелье/зелёный», «келья/колея», «иди-ка», «картошка/зарядка», «резко/резвая», «кесарь/десерт») двумя русскими голосами Piper на двух скоростях — 320 файлов; число — сколько из них дали срабатывание. **Живой голос владельца:** «<слово>, включи музыку» 3 раза (обычно, тихо, быстро), микрофон ПК; уверенность — самый высокий порог из 0,08…0,60, на котором запись ещё ловится (по порядку записей; 0 — не поймана). Записи удалены после замера. Повторить: `tools/wake-words/README.md`, `record.ps1`, `measure.py traps|live`.

| Слово | Ложных в час: речь / музыка | Ловушки (из 320) | Синтетика тихо / шум | ru / kk / остальные (тихо) | Живой голос (из 3, уверенность) | Замечания |
|---|---|---|---|---|---|---|
| Aisana (продукт) | 0,49 / 0 | 2 («иди-ка», «зелёный») | 28 / 5 % | 46 / 54 / 15 % | 1 | образец |
| Aisana (равные) | 0,12 / 0 | 0 | 22 / 3 % | 21 / 42 / 17 % | 0 (0; 0,08; 0) | образец; первая запись пустая (микрофон не успел) |
| Karixa | 0 / 0 | 0 | 41 / 14 % | 50 / 71 / 30 % | 2 (0,45; 0,45; 0) | образец, лучшая в T45.1 |
| Nixi | 0,49 / 0 | 0 | 47 / 29 % | 42 / 79 / 39 % | 2 (0,45; 0; 0,60) | чужой продукт; ложные на en и kk |
| Hey Nixi | 0 / 0 | 0 | 0 / 0 % | 0 / 0 / 0 % | 0 | два слова эта модель не ловит |
| **Salira** | 0 / 0 | 0 | **50 / 27 %** | 58 / 62 / 44 % | 1 (0,12; 0; 0) | лучшая из кандидатов на синтетике, ровная по языкам |
| Palira | 0 / 0 | 0 | 27 / 19 % | 50 / 54 / 12 % | 0 | по-русски держится в шуме (46 %); другие языки слабо |
| Tidoka | 0 / 0 | 0 | 29 / 5 % | 50 / 71 / 11 % | 1 (0,30; 0; 0) | в шуме слабая |
| Zarteka | 0 / 0 | 0 | 21 / 5 % | 46 / 42 / 8 % | 0 | |
| Kesdora | 0 / 0 | 0 | 18 / 5 % | 50 / 33 / 5 % | 0 | |
| Kelira | 0 / 0 | 0 | 14 / 5 % | 21 / 25 / 10 % | 1 (0,60; 0; 0) | на синтетике слабая |
| Zelira | 0 / 0 | 0 | 11 / 5 % | 12 / 33 / 5 % | 1 (0,20; 0; 0) | слабая |
| Resvika | 0 / 0 | 0 | 14 / 8 % | 12 / 62 / 0 % | 0 | не годится: по-русски и на других языках почти не слышит |

**Рекомендация по цифрам:** Salira — ни одного ложного за 9,1 ч и ни одной ловушки, самая высокая узнаваемость среди кандидатов (тихо 50 %, в шуме 27 %) и ровная по языкам; на синтетике не хуже Karixa. Запасная — Palira, если важнее всего русский в шуме.

**Чего эти числа не значат:** живой голос — 3 записи на слово, тихие (пик громкости 0,02–0,1 от полной), так что «1 из 3» и «0 из 3» почти не различаются: тихо и быстро не ловится ни одно слово, включая «Aisana». Для живого выбора нужен замер с громкостью как в жизни и большим числом попыток. Синтетика и «0 ложных» — как в T45.1 (меньше ~0,3 в час, не «никогда»). Ловушки не сработали ни у одного кандидата, только «Aisana» с настройками продукта. Написания и пороги выбранному слову можно подобрать отдельно. Товарные знаки и значения в других языках не проверялись.

## 2026-12-04 · T47.2: нет команд IPC для тренировки голоса — нужен ответ архитектора

DATA_MODEL описывает только `profile` в настройках голоса. Экран тренировки (T47.2b, второй агент) и агент должны договориться о командах, а их нет ни в PROTOCOL, ни в задаче. Это интерфейс между двумя агентами — сам не выбираю. Пока T47.2 не начат; T47.1 уже читает `profile.corrections`, T47.3–T47.5 и T48.1 делаются дальше по очереди.

Предложение (если подходит — внести в PROTOCOL §IPC):
- `voice_train_start` → `{ session: string, phrases: { id: number, text: string, kind: "command" | "wake" | "casual" }[] }` — 25 фраз на языке интерфейса, собранных на ПК (программы этого ПК).
- `voice_train_record { session, id }` → запись одной фразы до конца речи (тот же конец речи, что у команды, не дольше 8 с); событие `voice-train` `{ session, id, state: "listening" | "done" | "empty", level }` (уровень ≤ 20 раз/с, как у плашки).
- `voice_train_finish { session, keepRecordings }` → обработка, событие `voice-train` `{ state: "working" }`, затем ответ `{ before: number, after: number, of: 25 }`; профиль сохраняется в настройки голоса.
- `voice_train_cancel { session }` — записи удаляются сразу.
Повтор фразы — тот же `voice_train_record` с тем же `id`; «Пропустить» — фраза без записи не учитывается.

**Решено (архитектор, 2026-12-04):** принято с уточнениями — PROTOCOL §9 «IPC M47: тренировка голоса» (`of` — число записанных фраз, `voice_train_status`, одна сессия, пауза слова вызова, закрытие окна = отмена). Заодно там же тип лица для T48.4 («M48: лицо «Кольцо»»).


## 2026-12-04 · T48.R (0.78.0): светлой темы на телефоне нет — экрану голоса нечего передавать

**Задание.** «Кнопка голоса не передаёт тему экрану голоса, поэтому он всегда тёмный. Передай тему так же, как у остальных экранов телефона», затем пересобрать черновик 0.78.0.

**Что на деле.** На телефоне светлой темы нет ни у одного экрана. Все четыре темы панели — AMOLED, Studio, Material, Glass — с чёрным фоном `#000` (DESIGN §1.1–§1.4; Material — «тёмная схема», фон чёрный по решению владельца 2026-11-20). В `client/src` нет ни выбора светлой темы, ни `prefers-color-scheme`. `display.windowTheme` (system/light/dark) — тема окна настроек ПК, не телефона. T48.8 (`ag-m48-light`) добавил экрану голоса свойство `theme` и CSS `[data-voice-theme="light"]`, но источника «светло» на телефоне нет, поэтому `VoiceFab` его и не передаёт.

**Что решить.**
1. Нужна ли телефону светлая тема вообще. Если нет — свойство `theme` экрана голоса остаётся на будущее, правок не нужно, черновик 0.78.0 можно публиковать как есть.
2. Если да — откуда её брать: (а) новое поле раскладки, например `display.phoneScheme: "dark" | "light"` (DATA_MODEL §3.1 и схема), или (б) системная тема Android (`prefers-color-scheme` в WebView). Это затрагивает всю панель, а не только экран голоса (фон, клавиши, виджеты, заставка), то есть DESIGN §1, а не одну правку.
3. После решения — правка, эталоны «Ждёт»/«Слушает» в светлой теме, полные проверки, пересборка черновика с переносом тега `v0.78.0`.

**Уже сделано по тому же заданию.** Описание черновика 0.78.0 дополнено изменениями 0.77.0 и 0.76.0 (раздел «Also new since 0.75.0»). В CHANGELOG 0.78.0 исправлена строка: светлое лицо — на острове и мини-панели ПК (раньше там ошибочно был «экран голоса телефона»). Черновик не пересобран: без правки п. 1 пересобирать нечего.
**Решено (архитектор, 2026-12-04):** светлой темы на телефоне нет и не будет — чёрный фон по DESIGN §1 (батарея, выгорание). Ошибка была в моём задании. Правка не нужна, черновик 0.78.0 публикуется без пересборки; строка CHANGELOG в теге остаётся как есть.


## 2026-12-07 · T51.1: IPC для «Не понял — научи», журнала фраз и справочник команд для выбора (готовый текст в PROTOCOL §IPC M51)

**Решено архитектором 2026-12-07:** предложение принято как есть — PROTOCOL «IPC M51». AAC 96 кбит/с оставляем (DATA_MODEL §12.4b обновлён), лимиты прежние.

**Что сделано на стороне ПК (ядро, `aisana_core::voice`).** `Host::unheard()` — последние 10 фраз, которые ничто не поняло (в памяти агента; при включённом журнале — из `phrases.jsonl`, без уже обученных); `Host::teach(at, meant)` — запись в `profile.corrections` (heard — как услышано, meant — фраза, которую таблица языка понимает; фраза, известная таблицам любого языка, не заменяется; профиля нет — создаётся нейтральный, `trainedAt: ""`, шум 0, пауза 2000 мс); `Host::phrases_dir()`, `phrases_usage()` (файлов, байт), `phrases_clear()`. Tauri-команд и ipc.ts-имён нет — архитектурное решение не моё.

**Предложение (если подходит — внести в PROTOCOL §IPC):**
- `voice_unheard()` → `{ at: string; lang: string; heard: string }[]` — новые сверху, не больше 10.
- `voice_teach(args: { at: string; meant: string })` → `void`. `meant` — текст фразы-образца из `voice_commands()`; ПК принимает только фразу, которую таблица языка `at` понимает (иначе ошибка `That is not a command`), и не заменяет фразу, которую таблицы уже знают (`That phrase is a command already`). Телефон и окно не присылают команд, только выбор образца — правило «только actionId» не затронуто.
- `voice_commands(args: { query?: string })` → `{ text: string; group: string }[]` — образцы фраз для списка «Это была команда…» (по одному на команду из таблицы языка интерфейса), поиск по подстроке. Можно взять те же данные, что у справочника «Что я умею» (T50.3).
- `voice_phrases_info()` → `{ on: boolean; files: number; bytes: number }`; `voice_phrases_open()` (открыть папку в проводнике); `voice_phrases_clear()` → `void` (удаляет `phrases.jsonl` и `audio\`, список «Не понял» в памяти тоже). Сам переключатель — уже `voice_set { keepPhrases }`; выключение предлагает очистку (решает окно).

**Отличие от спецификации (§12.4b, звук журнала).** Кодировщик AAC в Media Foundation этого ПК не принимает 16 кГц и 24 кбит/с (проверены (16000, 3000), (16000, 6000), (24000, 6000) — отказ); минимум — 44,1 кГц и 96 кбит/с (12 000 байт/с), вход 16 кГц ресемплируется самим Sink Writer. Итог: файл меньше WAV примерно в 2,5 раза (1,5 с речи: 19 КБ вместо 48 КБ), а не в 8. Лимиты (1000 файлов / 30 МБ) работают как в спецификации; при 30 МБ это около 800 фраз вместо 1000. Нужно решение владельца: оставить так, или сжимать иначе (например, Opus/FLAC — новая зависимость, не по правилам). Без Media Foundation (редакции N) — WAV.

**Замер §12.4b: до → после** (тест `synonyms_and_mishearings_end_in_the_command_of_the_clean_phrase`, `tools/intent-eval/accuracy.json`: 45 фраз ru и 43 en — синонимы глаголов, ослышки, ловушки; только таблицы, без модели; «до» — коммит `5aabc7e`, до T51.1, тот же набор):

| язык | фраз | понято до → после | исполнено верно до → после |
|---|---|---|---|
| ru | 45 | 45 → 45 | 43 → 45 |
| en | 43 | 40 → 42 | 40 → 42 |

Что исправилось: «ключи музыку» и «в ключи музыку» раньше превращались в `play_pause` (переключатель — мог поставить на паузу играющую музыку), теперь — `play`; «turn on the music», «fire up music» раньше уходили в модель, теперь — `media:play`. Остался промах: «find keys» уходит в модель, а не в поиск таблицей (как и раньше). Живых записей владельца для замера нет (`record.ps1` не запускался) — только синтетика; живой замер — в ручные проверки 0.79.0.

## 2026-12-07 · T45.3: финальный замер имени — Sanila, Sanela, Tenza (+ «Эй, Тенза»), выбор за владельцем

Как T45.2: те же 8,1 ч речи ru/en/kk и 1 ч музыки без слова, те же настройки для всех слов (бонус 2,0, порог 0,12, «medium»), продукт не менялся. **Живого голоса нет** (решение владельца 2026-12-07) — только синтетика, поэтому колонка «живой голос» пуста. Вместо него голосов больше и скоростей другие: 11 голосов Piper + два голоса Windows этого ПК (Irina ru женский, Zira en женский) × 2 фразы × скорости 0,9 / 1,0 / 1,2 = 78 фраз на слово × 4 уровня шума. Образцы «Aisana» и Palira сказаны **этим же новым набором** (файлы T45.2 остались, но их голоса и скорости другие), поэтому цифры образцов ниже прежних — сравнивать слова надо между собой. Ловушки — 240 новых файлов (6 групп по 10 фраз, Piper: ru denis/dmitri для русских групп, en joe/alba для английских, по 2 скорости) и 320 старых из T45.2. Японского, китайского и арабского голоса нет ни в наборе Piper, ни в Windows этого ПК — по этим акцентам замера нет.

| Слово | Ложных в час: речь / музыка | Ловушки (новые из 240 / старые из 320) | Синтетика тихо / шум, % | ru / kk / остальные (тихо), % | Акценты (тихо, %): en / fr / de·es·pt / Windows ru | Живой голос |
|---|---|---|---|---|---|---|
| Aisana (образец) | 0,12 / 0 | 0 / 0 | 13 / 2 | 19 / 12 / 11 | 6 / 33 / 10 / 8 | нет |
| Palira (образец) | 0 / 0 | 0 / 0 | 24 / 14 | 39 / 46 / 14 | 3 / 50 / 12 / 17 | нет |
| **Sanila** | 0 / 0 | 12 («vanilla» — английская группа) / 0 | 33 / 26 | 53 / 71 / 17 | 14 / 8 / 21 / 92 | нет |
| Sanela | 0,12 / 0 | 0 / 0 | 30 / 15 | 56 / 50 / 16 | 0 / 0 / 31 / 83 | нет |
| Tenza | 0,25 / 0 | 13 («tense» 9, «тензор» 4) / 0 | **43** / 19 | 47 / 71 / 34 | 67 / 0 / 19 / 100 | нет |
| Эй, Тенза / Hey Tenza | 0 / 0 | 0 / 0 | 25 / 6 | 53 / 12 / 18 | 22 / 0 / 19 / 100 | нет |
| Айсана / Aisana (дополнение) | 0,25 / 0 | старые 0 / 0; поимённые 15 из 560 (только «aisa») | **56** / **35** | 92 / 83 / 35 | 39 / 0 / 42 / 92 | нет |
| Айсая / Aisaya (дополнение, запасное) | 0,12 / 0 | старые 0 / 0; поимённые 0 из 560 | 34 / 18 | 72 / 67 / 11 | 25 / 0 / 4 / 83 | нет |

Поймано «тихо» (чисто + 20 дБ), по голосам, из 12 на голос:

| слово | ru denis | ru dmitri | ru Irina (Windows) | kk raya | kk iseke | en joe | en alba | en Zira (Windows) | fr siwis |
|---|---|---|---|---|---|---|---|---|---|
| Aisana | 2 | 4 | 1 | 1 | 2 | 0 | 2 | 0 | 4 |
| Palira | 8 | 4 | 2 | 9 | 2 | 0 | 1 | 0 | 6 |
| Sanila | 2 | 6 | 11 | 8 | 9 | 1 | 4 | 0 | 1 |
| Sanela | 6 | 4 | 10 | 4 | 8 | 0 | 0 | 0 | 0 |
| Tenza | 5 | 0 | 12 | 6 | 11 | 11 | 8 | 5 | 0 |
| Эй, Тенза | 5 | 2 | 12 | 0 | 3 | 5 | 0 | 3 | 0 |
| Айсана | 12 | 10 | 11 | 8 | 12 | 2 | 1 | 11 | 0 |
| Айсая | 10 | 6 | 10 | 5 | 11 | 0 | 0 | 9 | 0 |

**Рекомендация по цифрам:** **Sanila** — ни одного ложного за 9,1 ч, ни одной русской ловушки (все 12 срабатываний — английская «vanilla», которую по-русски не скажешь), «тихо» 33 % против 13 % у Aisana и 24 % у Palira, ровнее по языкам ru / kk (53 / 71 %). Sanela — почти то же по ловле (30 %), но 0,12 ложных в час (столько же, сколько у Aisana) и хуже в шуме (15 %) — по цифрам Sanila её обгоняет; «равны» не ставлю: разница по ложным 0,12 > 0,05. Tenza ловит лучше всех (43 % тихо, на английском 67 %), но это самая шумная: 0,25 ложных в час и 13 ловушек («tense», «Tenzing», русский «тензор»), то есть ради ловли она ложно срабатывает на реальных словах. «Эй, Тенза» — ни ложных, ни ловушек, но в шуме 6 % и на kk 12 %: два слова модель держит слабо (как «Hey Nixi» в T45.2). Выбор за владельцем.

**Чего эти числа не значат:** синтетика, живого голоса нет — «ловит на Irina 92 %» не значит «поймает вас». У голосов Piper ru часть слов не ловится совсем (Tenza на dmitri 0 из 12), у Windows-голоса почти всё ловится: ловля сильно зависит от голоса, так что для Sanila и Tenza живой замер (3 записи на слово, `tools/wake-words/record.ps1`) остаётся самой надёжной проверкой перед выбором. Скрипт и данные — `tools/wake-words` (`measure.py`: `say`, `traps3`, `run`, `table3`; `sapi-say.ps1` — голоса Windows), данные в `.tmp\t45` (не в git).

### T45.3, дополнение: «Айсана» (Aisana) и запасное «Айсая» (Aisaya)

Та же методика и настройки, те же 8,1 ч речи и 1 ч музыки, 78 фраз на слово × 4 уровня шума; Sanila не перемерялась. Голоса есть для 7 языков из 11 (ru, kk, en, de, es, fr, pt); для zh, hi, ar, ja голосов нет. Написания для модели: «айсана / айсона / эйсана» и «айсая / айсоя / эйсая». Код репозитория не менялся.

Поимённые ловушки (по 10 фраз; сработало файлов из всех). Sanila на этом наборе не измерялась.

| Ловушка | Голоса | Айсана | Айсая |
|---|---|---|---|
| Алиса | ru | 0 из 40 | 0 из 40 |
| Alexa | en | 0 из 40 | 0 из 40 |
| Siri | en | 0 из 40 | 0 из 40 |
| Маруся | ru | 0 из 40 | 0 из 40 |
| Окей, Гугл / Okay Google | ru / en | 0 из 40 / 0 из 40 | 0 из 40 / 0 из 40 |
| Asana / асана | en / ru | 0 из 40 / 0 из 40 | 0 из 40 / 0 из 40 |
| Айсулу | ru, kk | 0 из 80 | 0 из 80 |
| Айгерим | ru, kk | 0 из 80 | 0 из 80 |
| хинди aisa / aisa na / aisi (латиницей) | en | **3 из 40** | 0 из 40 |
| хинди «айса / айса на / айси» (кириллицей) | ru | **12 из 40** | 0 из 40 |

Хинди-голоса нет: эти две строки — приближение английским и русским голосом, не настоящий хинди.

**Вывод по цифрам.** Айсана ловится заметно лучше Sanila (тихо 56 % против 33 %, в шуме 35 % против 26 %, ru 92 %, kk 83 %), но ложных 0,25 в час (2 за 8,1 ч) против 0 у Sanila и она откликается на «aisa» — частое слово хинди. Айсая спокойнее (0,12 в час, ловушек нет), но ловит примерно как Sanila (34 / 18 %) и слабее вне ru/kk (11 %). Если важнее всего ru и kk — Айсана; если важнее отсутствие ложных — остаётся Sanila. Выбор за владельцем; живого голоса нет.
## 2026-12-07 · T48.3b п. 2: вторая проверка имени невозможна — имени нет в записи команды (нужно решение архитектора)

**Что в задаче:** распознанный текст фразы после срабатывания должен начинаться с формы имени, иначе `wake_rejected`.
**Что в коде:** слово вызова слушает отдельный процесс (`wake_engine`) со своим микрофоном; агент по строке `wake` только после этого открывает запись команды (`host.rs` `start_wake` → `capture(true)`). Звук имени в запись не попадает, предзаписи нет. Буквальная проверка отклоняла бы почти все настоящие команды. Пункт 2 не сделан (`wakeForms` тоже не добавлен), остальное T48.3b сделано.

**Варианты (выбор за архитектором):**
1. Рабочий процесс держит в памяти последние ≈ 1,5 с звука и при срабатывании отдаёт их агенту (по stdout); агент распознаёт этот кусок отдельно или ставит его перед записью. На диск ничего не пишется, но правило T32.1 «в памяти только 0,3 с» меняется. Первое распознавание отдельного куска добавит задержку.
2. Проверять имя вторым проходом того же детектора (другой порог) по этим 1,5 с — без whisper, всё внутри рабочего процесса.
3. Не делать вторую проверку: ложных 0,25 в час (синтетика), ловушка «aisa».

**Замер T45.3, значения, которые теперь в продукте (синтетика, 8,1 ч речи и 1 ч музыки):**

| Чувствительность | Бонус / порог | Ложных в час: речь / музыка | Поймано тихо / шум, % | Вторая проверка |
|---|---|---|---|---|
| низкая | 2,0 / 0,20 | 0,25 / 0 | 53 / 31 | не измерялась |
| средняя (по умолчанию) | 2,0 / 0,12 | 0,25 / 0 | 56 / 35 | не измерялась |
| высокая | 3,0 / 0,08 | 0,62 / 0 | 68 / 47 | не измерялась |

**Для PROTOCOL / DATA_MODEL (внесёт архитектор):** `voice_train_status` → поле `retrainAsk: boolean` (true один раз, если профиль был обучен на старое имя); профиль голоса — поля `wakeName` (`"aisana"`) и `retrainAsk`. При первом запуске `kwsThreshold` старого профиля заменяется порогом текущей чувствительности, `corrections` остаются.

## 2026-12-07 · T48.3a: что отложено и что заметить

- П. 4 (адреса обновлений) в этой ветке не менялся; делается по отдельному указанию в T49.R.
- П. 5 (Windows Sandbox) — в T48.R3, нужен собранный 0.79.0.
- `diag.rs` ищет правило брандмауэра по пути программы, а не по имени, поэтому оба имени нужны только при удалении (сделано).
- Хук установщика переносит ярлыки и автозапуск: при обновлении установщик Tauri ярлыков не создаёт.
- **При первом обновлении 0.79.0 → 0.80.0 установщик один раз спросит язык:** он читает `HKCU\Software\decka\Aisana`, которого ещё нет, и хуком это не исправить (диалог раньше). Если 0.79.0 в своём `POSTINSTALL` запишет туда `Installer Language`, вопроса не будет — решение за архитектором. **Решено 2026-12-07:** владелец согласовал, 0.79.0 пишет этот ключ.

## 2026-12-08 · T48.3b п. 2: вторая проверка имени — замер

Метод: корпус T45.3 (78 фраз «имя + команда» × 4 уровня шума, 7 языков; негатив 8,1 ч речи и 1 ч музыки; 560 ловушек), детектор на средней чувствительности; клип = 1,5 с до срабатывания + до 5 с после; whisper large-v3-turbo-q5_0, язык фразы. Задержка открытия микрофона не моделировалась.

| набор | детектор | после проверки |
|---|---|---|
| чисто | 42/78 | 39 |
| SNR 20 | 45/78 | 43 |
| SNR 10 | 38/78 | 31 |
| SNR 0 | 16/78 | 15 |

Всего 141 → 128 из 312 (−4,2 п.п.). Ложные срабатывания на негативе: 2 → 0. Ловушки: 15 → 8. Отклонённые позитивы — в основном ошибки распознавания синтетики («Айса насағад», «Alzani», «Eizanaa», «Айсановка»).

Потеря больше 3 п.п., поэтому `nameCheck` по умолчанию **false**. Архитектору: DATA_MODEL §12.6a всё ещё пишет true.

Ограничения: у `nameCheck` нет переключателя в UI (только `voice_set`); ложное срабатывание с тишиной после него по-прежнему показывает «ничего не слышно».

## 2026-12-08 · T52.1/T52.2: что осталось архитектору

- `audio_device`: без IPolicyConfig переключить устройство вывода нельзя — только список и открытие `ms-settings:sound`.
- Уже было и не дублировалось: время, дата, батарея, CPU, RAM, песня, сеть, тема, свернуть/развернуть окно, перемотка/shuffle/repeat, сон, блокировка.
- Новые инструменты M52 не предлагаются модели (бюджет промпта), только таблицы фраз.
- «День недели», «место на диске», «настройки сети» остались у старых `status`/`open_system`; у новых intent'ов другие фразы.
- **Тест `eval_phrases_through_the_tables` падает.** В `shared/voice/eval/{en,ru}.json` строки «turn off bluetooth», «выключи блютуз», «выключи вайфай», «выключи будильник» ждут `none`, а теперь это команды M52. Такие же устаревшие строки есть в de, kk, zh, hi (de также «systemsteuerung öffnen» → ждёт `Settings`). Нужно решение: обновить ожидания в наборе.
- Eval, верно разобранные, до → после: ru 485 → 485, en 233 → 233, de 188 → 187, pt 201 → 200, остальные без изменений.
- Живьём не проверены вызовы Windows: радио, громкость приложения, имя Wi-Fi, список аудиоустройств.

## 2026-12-08 · T48.3b: формы имени из 13 потерь, перемер

Что whisper написал в 13 потерянных случаях: clean — «Айса насағад нишші» (kk), «Alzani, corisom» (pt), «а если на который час» (ru); SNR 20 — «Esa en el pon música» (es), «Alzaanil. Kvárisom» (pt); SNR 10 — «Eizanaa. Wie spät ist gut?» (de), «Heißanon. Spin music» (de), «Esa anan pon música» (es), «Айса насағады нещіп», «Айса намузы көпусы», «Айса нарузу капоз» (kk), «Айсановка. Чи музыку» (ru); SNR 0 — «Айстораном католиче» (ru).

В `wakeForms` всех языков добавлены `eizana`, `alzani`. Остальное — имя, склеенное со словами команды: такие формы пропустили бы ловушки «aisa».

| набор | детектор | проверка до | после |
|---|---|---|---|
| чисто | 42/78 | 39 | 40 |
| SNR 20 | 45/78 | 43 | 44 |
| SNR 10 | 38/78 | 31 | 32 |
| SNR 0 | 16/78 | 15 | 15 |
| всего из 312 | 141 | 128 (−4,2 п. п.) | 131 (−3,2 п. п.) |
| ловушки | 15 | 8 | 8 |
| ложные на негативе | 2 | 0 | 0 |

Порог ≤ 3 п. п. не достигнут (не хватает одной фразы): `nameCheck` остаётся false. Форма `айсанов` под «Айсановка» дала бы 2,9 п. п., но это подгонка под одну синтетическую фразу и настоящая фамилия — не добавлена.

## 2026-12-08 · T48.3f (часть Claude): что заметить

- **В 0.79.0 окно вызывает `voice_unheard`, `voice_teach`, `voice_commands`, `voice_phrases_info/open/clear`, а в Tauri они не были зарегистрированы:** «Не понял — научи» и кнопки журнала фраз не работали. Зарегистрированы в этой ветке.
- `voice_commands`: `group` — имя инструмента (по группам «Что я умею» его раскладывает окно), `path` — `ai` для инструментов со значком `ai` в справке, остальные `fast`. Образцы есть только у команд, которые говорятся без подстановок. Архитектору: добавить `path` в PROTOCOL §9.
- «Главная»: пока заглушка `HomeTab.tsx`, её и пункт меню делает второй агент (при слиянии с `ag-m48r` брать его файл).
- Брошенный запрос (отмена) теперь попадает в «Недавно» и в журнал фраз как `cancelled`.
- Тесты `shared` падали после M52 и T48.3 (инструменты и слоты M52, лимит шаблонов, имя), тесты `agent` — ждали «Aisana»; исправлены. Для команд M52 внутри `edit_keys`/`open_system` снято правило «тестовая фраза не равна шаблону».
- Holdout-наборы про блютуз, вайфай и будильник не менялись: это набор для модели, а ей команды M52 не предлагаются.

## 2026-12-08 · 0.80.1 п. 1: тестовый набор apk_update подписан ключом выпуска

**Решено (2026-12-09): тестовый ключ, 7c0f8a0d.** Наборы Decka-9.9.0 и Aisana-9.9.0 подписаны ключом `shared/fixtures/apk-update/TEST-ONLY-updater.key`. Ключ выпуска их отклоняет — это проверяет тест; в коде агента тестового ключа нет — это тоже проверяет тест.

- `cargo test -p aisana-core --test apk_update`: 4 теста падают с 0.80.0. При смене имени `apk_name` стал `Aisana-<version>.apk`, а набор `shared/fixtures/apk-update/` содержит `Decka-9.9.0.apk`, и только это имя записано в подписанном `SHA256SUMS.txt`.
- Набор подписан не тестовым ключом, а **ключом выпуска** (`UPDATE_PUBKEY` = `plugins.updater.pubkey` в `tauri.conf.json`; тест это сверяет). По очереди 0.80.1 таким ключом не подписываю — остановился, набор и тесты не менял.
- Варианты для архитектора: (а) владелец подписывает новый `SHA256SUMS.txt` (с `Aisana-9.9.0.apk` и `Decka-9.9.0.apk`) ключом выпуска сам; (б) отдельный тестовый ключ: `verify_sums_with(test_pubkey, …)` в тестах, набор подписан им, а сверка `UPDATE_PUBKEY` с `tauri.conf.json` остаётся отдельным тестом.
- На выпуск не влияет: в подписанном списке выпуска стоит `Aisana-0.80.0.apk`, ровно то, что ищет ПК.

## 2026-12-10 · M54 (0.81.0): замеры T54.2/T54.3 и что решить архитектору

**T54.2 — модель распознавания для «Только команды».** 300 синтетических фраз (Piper, по 100 на ru/en/kk, набор eval), путь таблиц фраз как у агента (`agent/core/examples/stt_commands.rs`), whisper на процессоре. «Потолок» — те же фразы написанным текстом (часть набора — фразы для модели, таблицы их не знают).

| модель | размер | en | ru | kk | распознавание, мс (en/ru/kk) |
|---|---|---|---|---|---|
| потолок (текст) | — | 71 | 61 | 55 | — |
| stt-base (base q5_1) | 60 МБ | 46 | 16 | 2 | 909 / 400 / 438 |
| stt-small (small q5_1) | 190 МБ | 51 | 16 | 1 | 1284 / 2071 / 1657 |
| stt (large-v3-turbo q5_0) | 574 МБ | 39 | 16 | 5 | 8733 / 8280 / 6921 (под нагрузкой сборки — только для сведения) |

По правилу T54.2 (наименьшая в пределах 5 п. п. от turbo по ru и en) выбрана **stt-base** (`COMMANDS_STT`). kk хуже turbo на 3 п. п. (порог 10 не превышен), но все три модели по kk почти не понимают синтетику. Ru одинаково у всех (16): синтетический голос ru слышится плохо («Ребят громкость», «В.»), поэтому замер слабый — нужен живой замер владельца (ручная проверка 8 приёмки).

**T54.3 — память по процессам** (`tools/mem-probe.mjs`, Private Bytes, тестовая копия, сборка 23:18, ПК с RTX 2060 SUPER; команда «что ест память»):

| режим | момент | агент | WebView2 | слово вызова | распознавание | llama-server | всего |
|---|---|---|---|---|---|---|---|
| commands | покой | 75 | 0 | 132 | 0 | 0 | 207 |
| commands | во время команды | 81 | 160 | 132 | 1225 | 0 | 1599 |
| commands | через 70 с | 81 | 139 | 132 | 0 | 0 | 352 |
| ai | покой | 75 | 0 | 151 | 0 | 0 | 226 |
| ai | во время команды | 81 | 158 | 151 | 1778 | 2 | 2172 |
| ai | через 70 с | 81 | 140 | 151 | 1737 | 4046 | 6157 |

Распознавание на процессоре (ПК без видеокарты, отдельный замер whisper-server): base — пик 659 МБ, small — 855 МБ.

**Бюджет:** покой ≤ 300 МБ — да (207). Во время команды ≤ +400 МБ — **нет**: на этом ПК распознавание идёт на видеокарте (сборка CUDA, +1225 МБ) и в «Только команды»; на процессоре base даёт +659 МБ. Выгрузка через 60 с работает (через 70 с распознавания нет). После первой команды остаётся окно острова (WebView2 ≈ 140 МБ) — покой после команды 352 МБ.
**Решить архитектору:** (1) в «Только команды» запускать распознавание на процессоре и на ПК с видеокартой (base на ЦП ≈ 0,4–0,9 с на фразу) или принять CUDA; (2) принять ≈ +660 МБ на ЦП или менять параметры/модель (tiny, меньшие буферы); (3) закрывать окно острова в покое в этом режиме.

**Отличия от документов (не решения, проверить):**
- `voice.mode` и `sttKeepLoaded` лежат в `voice.json` вместе с остальными настройками голоса, а DATA_MODEL §12.2 пишет `config.json`.
- Правила «Без ИИ» (§13.1) лежат в таблице языка объектом `dictation` (`fillers`, `corrections`, `punctWords`…): ключ `fillers` верхнего уровня уже занят словами вежливости команд.
- В «Только команды» вопрос в продолжении разговора (T43.2) получает ответ «только команды», команды из таблиц работают.
- mem-probe выключает продолжение разговора: иначе тестовая копия слышит свой WAV снова после каждого ответа.

### 2026-12-11 · M54 по решению архитектора (DATA_MODEL §12.2, `72f16d2c`)

**Сделано `77945738`:** в `commands` распознавание всегда на процессоре (сборка `whisper-runtime`, без CUDA; видеокарта — в `ai` или при «Точнее (больше памяти)»). Тест `in_commands_the_recognition_never_makes_a_cuda_context`. Пункт (1) выше закрыт.

**T54.2 заново — замер был неверный, не модели.** Причины: (а) пример не пропускал услышанное через `collapse_command`, как агент (`host.rs`), — turbo повторяет короткую фразу 2–9 раз («Почему днём небо кажется синим, Почему днём…») и проигрывал на этом; (б) доля считалась от всех 100 фраз, а таблица понимает написанным текстом только 71 / 61 / 55 (en / ru / kk) — остальное вопросы для модели. Язык передаётся (`language=ru/kk`), подсказка своего языка, 16 кГц моно, громкость синтетики −20…−26 dBFS; ресэмплинг с фильтром вместо линейного ничего не меняет. Слабое место — сам синтетический голос: «прибавь громкость» все три модели слышат как «Ребат / Ребят / Прибак ромкость»; голоса kk — `x_low`. Записей живого голоса в репозитории нет (`git ls-files *.wav` пусто) — проверить на живом голосе нечем.

| модель | до: en / ru / kk (доля всех) | после: en / ru / kk (доля фраз таблицы) | распознавание, мс (en/ru/kk, ЦП) |
|---|---|---|---|
| base | 46 / 16 / 2 | 70,4 / 26,2 / 3,6 | 440 / 342 / 322 |
| small | 51 / 16 / 1 | 71,8 / 26,2 / 1,8 | 701 / 802 / 1045 |
| turbo | 39 / 16 / 5 | 76,1 / 41,0 / 10,9 | 5803 / 4990 / 4546 |

Правило T54.2 (≤ 5 п. п. от turbo на ru **и** en): base — en −5,7, ru −14,8; small — en −4,3, ru −14,8. **Не выполняется ни для одной.** По указанию владельца по умолчанию `stt-small` (`COMMANDS_STT`). kk хуже turbo на 7–9 п. п. (порог 10 не превышен), но на синтетике kk не понимает ни одна модель. Нужен замер на живом голосе (ru, kk) — от владельца.

**Память с распознаванием на процессоре** (`tools/mem-probe.mjs`, тестовая копия, команда «какая погода»; Private Bytes / рабочий набор, МБ):

| модель | покой | во время команды | через 70 с |
|---|---|---|---|
| base | 205 / 178 | 1026 / 724 (распознавание 656) | 351 / 278 |
| small (по умолчанию) | 205 / 165 | 1277 / 814 (распознавание 852) | 407 / 261 |

**Бюджет §12.2 не выполняется:** во время команды ≤ 700 МБ — нет; через 70 с ≤ покой + 50 — нет. Что занимает:
- whisper-server на ЦП коммитит ≈ 510 МБ, которых не касается: base — 651 МБ Private Bytes сразу после загрузки, рабочий набор 144 МБ; флаги `-fa`, `-nfa`, `-ac 768`, `-mc 64`, `-t 1`, `-ng` не меняют; `whisper-cli` того же набора — так же (701 / 212). Это сборка whisper.cpp в `whisper-runtime` (версия закреплена).
- Окно острова (WebView2, 140–200 МБ) открывается на команду и после неё остаётся — отсюда «через 70 с» выше покоя.

**Решить архитектору:** (1) мерить бюджет рабочим набором, а не Private Bytes (тогда во время команды 724 / 814, через 70 с 278 / 261) или менять сборку распознавания; (2) закрывать окно острова после команды в `commands`; (3) по умолчанию base или small при невыполненном правиле (base меньше на 250 МБ во время команды при той же доле ru).

### 2026-12-11 · M54, замер по Working Set (DATA_MODEL §12.2, `eab2d270`)

Сделано: окно острова в `commands` уничтожается вместе с выгрузкой распознавания (60 с без речи) и создаётся заново при срабатывании (`cc89fc61`); `stt-small` по умолчанию, `stt-base` — переключатель «Легче». `tools/mem-probe.mjs`, тестовая копия, команда «что ест память», МБ, Working Set / Private Bytes:

| модель | покой | во время команды | через 70 с |
|---|---|---|---|
| small (по умолчанию) | 167 / 206 | **959** / 1313 (WebView2 370, распознавание 396) | 183 / 210 |
| base («Легче») | 167 / 206 | 777 / 1112 (WebView2 371, распознавание 213) | 184 / 211 |

Бюджет: покой ≤ 300 — да; через 70 с ≤ покой + 50 — да; во время команды ≤ 850 — **base да, small нет (+109 МБ)**. В прежнем замере small было 814: тогда окно жило с первой команды, сейчас пик включает новый WebView2 (его общие страницы считаются в каждом процессе).

Кольцо «Слушает» после пересоздания окна — 860–1100 мс (первый запуск с холодного диска 1,9 с), требование ≤ 300 мс **не выполнено**: время уходит на старт WebView2. Звук начала записи окна не ждёт.

**Решить архитектору:** (1) base по умолчанию, поднять порог до ≈ 1000 МБ или считать Private Working Set (без двойного счёта общих страниц); (2) принять ≈ 1 с до кольца или не уничтожать окно (тогда в покое после команды ≈ +95 МБ, замер `e80bde36`).

### 2026-12-11 · M54 закрыт (DATA_MODEL §12.2, `590f9a99`): `47fa3b93`, `626af1f6`

Окно острова не уничтожается: при включённом голосе создаётся заранее скрытым и после команды только прячется; перед тем как спрятаться, страница очищается (иначе при следующем показе мелькал старый ответ). Бюджет — сумма Private Working Set всех процессов. `tools/mem-probe.mjs`, тестовая копия, режим `commands`, команда «что ест память», МБ:

| модель | момент | Private WS | Working Set | Private Bytes |
|---|---|---|---|---|
| small | покой | 112 | 247 | 358 |
| small | во время команды | 545 | 765 | 1309 |
| small | через 70 с | 107 | 223 | 384 |
| base | покой | 115 | 249 | 355 |
| base | во время команды | 363 | 558 | 1045 |
| base | через 70 с | 108 | 218 | 382 |

Бюджет выполнен (покой ≤ 300, команда ≤ 850, через 70 с ≤ покой + 50). По умолчанию — `stt-small`, `stt-base` — «Легче».

Кольцо «Слушаю» после срабатывания (от нажатия до первого изменения экрана в верхней середине, 5 раз; первый кадр проверен снимком — это кольцо): small — 38, 47, 19, 40, 32 мс; base — 45, 48, 28, 14, 17 мс (требование ≤ 300).

Телефон: кольцо и подпись — две строки, не пересекаются (проверено снимками 360–1280 px, обе ориентации). Приложение не передаёт экрану голоса светлую тему (все темы телефона тёмные): «светлые» снимки рисуют сам компонент.

## 2026-12-11 — сайт 0.81.0: пяти языков на сайте нет

Задание на `site-081` просит словари и проверку на ru, en, kk, de, fr. На сайте `aisana-site` только `ru` и `en` (`src/lib/types.ts`: `Lang = 'ru' | 'en'`, так же в `origin/main`). Центровка чипов и новая таблица сравнения сделаны и проверены на ru и en. Если нужны kk, de, fr — это отдельная задача: словари, маршруты `/kk`, `/de`, `/fr`, переключатель языка. Нужно решение владельца.


## 2026-12-12 · T56.1: замер моделей распознавания не начат — sherpa-onnx в агенте не умеет распознавать, моделей и наборов на ПК нет

**Факты (проверены в репозитории и на диске).**
1. `sherpa-onnx` подключён в агенте только для слова-имени (`wake_engine.rs`, KeywordSpotter) и озвучки (`piper_engine.rs`, OfflineTts). Распознавание речи — whisper.cpp (`whisper-server` через `Supervisor::transcribe_prompted`). Функций `SherpaOnnxCreateOfflineRecognizer` и структур конфигурации распознавателя в коде нет: Parakeet через «уже подключённый» sherpa-onnx потребует новой связки C API (структуры `c-api.h` 2.0.3 для `OfflineRecognizer`, hotwords) и запуска скачанной библиотеки в новом режиме. В записи 2026-11-27 (T32.1) запуск скачанной библиотеки был отклонён классификатором разрешений; обходить это другим путём я не стал.
2. На ПК из моделей распознавания есть только `ggml-large-v3-q5_0.bin`. Нет whisper small, base, turbo, Parakeet, моделей kk (ISSAI, Vosk kz), наборов FLEURS (ru, kk, en, de, fr), `voice.keepPhrases` не включён (`%LOCALAPPDATA%\Aisana\voice\audio` пуст), записей владельца пока нет.
3. Объём: модели ≈ 2–3 ГБ, FLEURS test по пяти языкам — несколько ГБ архивов, из которых нужно по 100 фраз.

**Не сделано:** таблица «язык × модель», Parakeet с подсказкой и без, kk-кандидаты, журнал «было → стало», проверка лицензий моделей по их страницам.

**Что нужно, чтобы продолжить (решение архитектора/владельца):** (а) разрешить связку распознавателя sherpa-onnx C API как отдельный пример `agent/core/examples/stt_sherpa.rs` (без изменений агента) и запуск скачанной библиотеки в нём; (б) скачать модели и наборы в scratchpad; (в) для whisper small/base/turbo — существующий `stt_commands` + WER-скрипт. Записи владельца: `node tools/voice-eval/record/record.mjs` (готово, `5b6eda4e`).

### 2026-12-12 · T56.1: замер сделан (решение по записи выше), модели по языкам выбирает архитектор

`node tools/voice-eval/bench.mjs --work <папка>`; i3-12100, только процессор. Команды: 100 фраз Piper на язык (набор T54.2), доля от «фраз таблицы» (в скобках — от всех). WER: 100 фраз FLEURS test на язык, после `collapse_repeats` (как при диктовке). Память — пик Private Working Set процесса распознавания во время команд. Записей владельца нет.

| модель | ru команды / WER | kk | en | de | fr | мс на команду / диктовку | память, МБ | загрузка, МБ |
|---|---|---|---|---|---|---|---|---|
| whisper base | 24,6 (15) C / 22,6 C | 7,3 (4) C / 95,7 C | 67,6 (48) C / 11,6 B+ | 41,9 (26) C / 19,7 C | 41,8 (23) C / 29,4 C | 350–550 / 400–860 | 185 | 60 |
| whisper small | 39,3 (25) C / 12,5 B | 3,6 (2) C / 76,1 C | 78,9 (56) C / 6,1 A | 53,2 (33) C / 10,4 B+ | 58,2 (33) C / 15,4 B | 860–1300 / 1400–2800 | 371 | 190 |
| whisper turbo | 37,7 (23) C / 5,7 A | 14,5 (8) C / 26,3 C | 76,1 (54) C / 4,3 A | 64,5 (40) C / 6,7 A | 67,3 (37) C / 15,8 B | 5200–7000 / 7800–12600 | 732 | 574 |
| Parakeet v3 | 62,3 (38) C / 7,2 A | — | 74,6 (53) C / 5,9 A | 74,2 (46) C / 7,7 A | 72,7 (40) C / 8,3 B+ | 330–410 / 1040–1320 | 791 | 487 |
| Parakeet v3 + слова команд | 67,2 (41) C | — | 80,3 (57) C | 79,0 (49) C | 76,4 (42) C | 300–380 / — | 794 | 487 |
| kk-ru FastConformer (CTC int8) | 60,7 (37) C / 11,1 B+ | 58,2 (32) C / 13,8 B | — | — | — | 80–95 / 540–730 | 227 | 132 |
| Omnilingual 300M (CTC int8) | 13,1 (8) C / 26,6 C | 9,1 (5) C / 22,0 C | 35,2 (25) C / 20,2 C | 40,3 (25) C / 16,7 B | 38,2 (21) C / 23,6 C | 210–250 / 1360–2500 | 476 | 293 |

- Остальные процессы Aisana во время команды — ≈ 195 МБ (M54), значит в бюджет 850 МБ не входят turbo (≈ 925) и Parakeet (≈ 990): только «Умный» режим. При диктовке Parakeet занимал до 1668 МБ, Omnilingual до 1597.
- Turbo с настройками агента повторяет фразу на части файлов; точные повторы убирает `collapse_repeats`, неточные остаются (почти весь остаток WER fr). Возможная причина — укороченный `audio_ctx`, не проверено.
- Версии sherpa-onnx 2.0.3 для Parakeet v3 хватает (и для подсказки словами). Крейта sherpa-onnx в проекте нет: `stt_sherpa.rs` сам вызывает C API закреплённой библиотеки.
- Лицензии: whisper ggml — MIT; Parakeet TDT 0.6B v3 — CC-BY-4.0 (NVIDIA, экспорт sherpa-onnx); stt_kk_ru_fastconformer_hybrid_large — CC-BY-4.0 (NVIDIA, ONNX OpenVoiceOS); Omnilingual ASR — Apache-2.0 (Meta); FLEURS — CC-BY-4.0 (Google).
- Не мерялись: казахские дообучения whisper (large, нужна конвертация; у части нет ясной лицензии), Vosk kz (формат Kaldi), модели CC-BY-NC.

### 2026-12-12 · T56.1: замер на записях владельца не сделан — записей на ПК нет

**Факт.** `%LOCALAPPDATA%\Aisana\voice-eval\owner` пуста, файлов записей нет нигде (искал в профиле пользователя, `C:\DEV\IQON`, `D:\`). Таблицы «модель × ru/kk/en» по голосу владельца и разбора «ослышалась модель» нет.

**Сделано.**
- Модели и наборы перенесены в `C:\DEV\IQON\voice-eval-data` (вне git), пути в списках переписаны; `bench.mjs` из новой папки дал те же числа (Parakeet, Parakeet + слова, kk-ru FastConformer).
- Таблица фраз на написанных 60 фразах (`stt_commands --text`, без распознавания): ru 17/20, kk 16/20, en 18/20. Не понимает: «открой браузер», «открой настройки», «покажи рабочий стол»; «кідіртіп қой», «екі минуттан кейін су ішуді еске сал», «браузерді аш», «жұмыс үстелін көрсет»; «open the browser», «show the desktop». Это правится в правилах, не моделью.
- kk-ru FastConformer: подсказку словами скачанная модель не поддерживает — это CTC, sherpa-onnx принимает hotwords только у transducer (`modified_beam_search`). Исходная модель NVIDIA гибридная; есть ли готовый ONNX с transducer-частью — не проверено.

**Нужно от владельца:** `node tools/voice-eval/record/record.mjs` (60 фраз), затем `node tools/voice-eval/bench.mjs --work C:\DEV\IQON\voice-eval-data --owner --set owner --only whisper-small,whisper-turbo,parakeet,parakeet+words,kk-ru-fastconformer`.

### 2026-12-12 · T56.1: правила фраз, «открой браузер», подсказка словами для kk-ru

**Поправка к записи выше.** «Покажи рабочий стол», «жұмыс үстелін көрсет», «show the desktop» агент понимал и раньше (`desktop_phrases`, `guard::named`); их не видел `stt_commands`, он теперь читает фразу как агент.

**Без действия: «открой браузер», «браузерді аш», «open the browser».** Команды «открыть браузер по умолчанию» в таблицах нет ни на одном языке (`browser` — клавиши внутри открытого браузера, `open_system` браузера не знает). Фразы идут в модель (набор ждёт `open_app` Google Chrome). Новое действие не придумано. Решение архитектора: добавить цель «браузер по умолчанию» или оставить модели. Письменным текстом сейчас 57/60.

**Заметки.** Казахские числительные 2–9 и десятки читаются; «бір» (ещё и «какой-то») и «он» (русское «он») не добавлены: таблица чисел одна на все языки. «YouTube аш» (kk) ведёт в `open_app`, а «открой YouTube» / «open YouTube» — в `open_site`; не менял.

**kk-ru с подсказкой словами: готового transducer-экспорта нет** (поиск: Hugging Face, релиз `asr-models` k2-fsa; ничего не скачивалось). Есть только CTC: OpenVoiceOS (ONNX int8 126 МБ, fp32 437 МБ), TilQazyna, GGUF cstr. Оригинал `nvidia/stt_kk_ru_fastconformer_hybrid_large` — `.nemo` 438 МБ, CC-BY-4.0, гибридный (transducer + CTC): экспорт encoder/decoder/joiner возможен своей конвертацией через NeMo (Python), не проверялось.

## M56 (0.82.0): распознавание по языкам — замер и отклонения (2026-12-13)

Замер шага 5: путь агента, i3-12100, только CPU. Записи владельца — по 20 команд на язык; синтетика — 100 фраз на язык (проценты: от фраз, которые таблица вообще может понять / от всех). Модели в режимах `commands` и `ai` для ru, kk, en одни и те же, поэтому цифры общие.

| Набор | Язык | Записи владельца | Синтетика | Время | Private WS распознавания |
|---|---|---|---|---|---|
| только ru | ru | 100 % (A) | 61,9 / 39 % | 0,13 с | 208 МБ |
| только kk | kk | 25 % (C) | 59,3 / 35 % | 0,11 с | 228 МБ |
| только en | en | 95 % (B+) | 77,8 / 56 % | 0,8 с | 342 МБ |
| ru+kk+en | ru | 100 % | 61,9 / 39 % | 2,8 с | 341 МБ (пик, по одной модели) |
| ru+kk+en | kk | 15 % | 54,2 / 32 % | 2,8 с | |
| ru+kk+en | en | 85 % | 77,8 / 56 % | 1,4 с | |

Память: пик распознавания 342 МБ плюс около 195 МБ остальных процессов (замер M54) — в бюджете 850 МБ. Приложение целиком с этими моделями заново не измерялось.

Отклонения и открытое (решает архитектор или владелец):

1. **Определение языка не по первой секунде.** На первой секунде whisper small ошибался слишком часто. Фраза целиком идёт в whisper на первом из его языков с `verbose_json`; она его, только если его язык втрое вероятнее, чем ru и kk вместе. На 60 записях владельца верно выбрано распознавание: ru 20, kk 16, en 18. Правило подобрано на этих же записях — на чужом голосе не проверено.
2. **В смешанном наборе ru и kk отвечают за 2,8 с.** Одна модель в памяти: на каждую фразу выгружается kkru, грузится whisper, потом обратно. Обе модели сразу дали бы около 750 МБ на приложение и около 1,3 с — это против «одной модели» из DATA_MODEL §12.2.
3. **kk в смешанном наборе хуже, чем один** (15 % против 25 %): часть фраз уходит в whisper.
4. Оценки у de и fr — по диктовке (FLEURS), у ru, kk, en — по командам; у остальных языков замера нет, показано «не проверено».
5. Пока докачиваются новые файлы распознавания, статус — «скачивается», голос работает на прежней модели.
6. `cargo clippy` ругается на три старых места (extra.rs:502, plainclean.rs:170, host.rs) — не из этой очереди, не менялись.

### T56.6: казахские модели (только замер, ничего не встроено)

| Модель | Лицензия | Файлы | Команды владельца (20) | Синтетика | WER FLEURS | Время | Private WS |
|---|---|---|---|---|---|---|---|
| stt-kkru (сейчас) | CC-BY-4.0 | 126 МБ | 25 % | 59,3 / 35 % | 13,8 % | 0,1 с | 213 МБ |
| vosk-model-small-kz-0.42 | Apache-2.0 | 102 МБ | 40 % | 61 / 36 % | 26,9 % | 0,7 с | 220 МБ |
| vosk-model-kz-0.42 | Apache-2.0 | 2,3 ГБ | 45 % | 61 / 36 % | 16,3 % | 0,3 с | 2,5 ГБ — вне бюджета |
| qazai-whisper-base-kk q8 (полное окно, без подсказки) | Apache-2.0 | 78 МБ | 30 % | 44,1 / 26 % | 20,9 % | 0,7 с | 270 МБ |
| KRASR whisper small kk-ru (GGML m2edt), q5 | неясна: у исходной модели «other» | 181 МБ | 0 % | 0 % | > 200 % | 9 с | 367 МБ |

- Ни одна не выходит из оценки C. Лучшая в пределах бюджета — Vosk small (8 из 20 против 5 из 20; на 20 записях разница невелика, а диктовка заметно хуже). Нужна новая библиотека libvosk — это решение архитектора.
- qazai при укороченном окне звука, как у агента, понимает 5 % команд, а с подсказкой слов — 0 %: дообученные whisper не переносят эти настройки.
- KRASR в этой GGML-сборке выдаёт повторы и бессмыслицу и при полном окне.
- Не замерены: Jazira1992/kk-whisper-small (ONNX, CC-BY-SA-3.0 — нужен свой декодер), дообученные turbo (велики для `commands`), модели только в формате PyTorch (нужна конвертация).

## M56 (0.82.0): каскад распознавания — замер и отклонения (2026-12-13)

Сделано по DATA_MODEL §12.2: `stt-kkru` в памяти и слышит первым; команда ru/kk — готово; иначе та же запись идёт в `stt-small`. Замер: i3-12100, записи владельца (по 20 команд), модели прогреты.

| Язык | Верно | Время, медиана | Уложились в цель |
|---|---|---|---|
| ru | 100 % | 0,14 с | 20 из 20 (≤ 0,3 с) |
| kk | 25 % | 1,7 с | 5 из 20 (только понятые первой моделью) |
| en | 95 % | 1,6 с | 0 из 20 (≤ 1,2 с) |

Ложные команды ru/kk из английского (20 записей владельца, 100 фраз синтетики, 100 фраз FLEURS): 0. Было 1 («take a screenshot» → «текк э скриншот»: таблица пропускает перед командой до трёх любых слов), исправлено общим правилом: команда первой модели начинается со слова таблицы.

1. **en ≤ 1,2 с не выходит.** Один проход whisper small на en — 0,82 с, с вероятностями языков — 1,5 с (whisper прогоняет звук ещё раз), плюс 0,14 с первой модели. Без вероятностей было бы около 1,0 с, но тогда непонятая казахская фраза превращается в английскую команду («кдыртпой» → «Play music»); дешёвый признак по словам первой модели это не отделяет. Оставлена проверка языка. Решает архитектор или владелец.
2. **kk ≤ 0,3 с — только для понятых фраз.** `stt-kkru` понимает 25 % казахских команд владельца, остальные ждут вторую модель.
3. **Фраза не из таблицы на ru/kk** (вопрос к модели) тоже идёт через вторую модель: +1,5 с перед ответом.
4. **Диктовка** при нескольких языках — на языке всей фразы (раньше на основном); подсказка «на основном диктовка» убрана из 11 языков.

Память всего приложения (сборка 0.82.0, режим `commands`, ru+kk+en, сумма Private Working Set): в покое 283 МБ, во время команды 722 МБ (бюджет 850), через 70 с 295 МБ.

## 0.82.0, проверка владельца: загрузка, кольцо, английская речь (2026-12-13)

1. **Загрузка.** Файл `ggml-small-q5_1.bin` (0,19 ГБ, `us.aws.cdn.hf.co`): curl 17,6–19,6 МБ/с, загрузчик приложения по HTTP/2 6,7–12,1 МБ/с, по HTTP/1.1 13,6–16,3 МБ/с. Оставлен HTTP/1.1. Кроме того, статус (микрофоны, файлы, окно) читался прямо между кусками файла четыре раза в секунду; теперь отдельно. 8 минут у владельца этими замерами целиком не объясняются — проверить п. 9 MANUAL_CHECKS.
2. **Английское как русское.** (а) Диктовка: порог «втрое вероятнее ru+kk» теперь только когда среди языков есть kk; без него — «вероятнее» (на 60 записях владельца: en 19 из 20 против 18, ru ошибочно 0 из 20). С kk порог прежний: при «просто вероятнее» 4 из 20 казахских уходили в английский. (б) Отдельные английские слова внутри русской фразы модель ru/kk пишет кириллицей — это её алфавит, порогом не лечится. (в) Чтобы разобрать случаи владельца, нужен журнал: «Голос» → «Сохранять фразы».
3. **DESIGN §9, «вписан в тот же круг R»** понято так: углы фигуры лежат на круге R, стороны уходят внутрь. Уровень для формы — корень из доли между 0,04 и 0,7 (обычная речь уже заметна).
4. **Значок трея «Слушает»** (статичная картинка) оставлен прежним, скруглённым квадратом.

## 0.90.0, стабилизация: аудит и эталоны (2026-12-14)

1. **Аудит.** Исправлено только в lock-файлах, в пределах объявленных версий: `serde_json` 1.0.154 → 1.0.157 (RUSTSEC-2026-0649/0650/0659), `serde*` 1.0.229 → 1.0.230 (отозваны), `npm audit fix` без `--force` (cross-spawn 7.1.2, minimatch 11.0.13). `cargo audit` — 0 уязвимостей, 7 разрешённых предупреждений (как в T29.A п. 10).
2. **Открыто: `tar` ≤ 8.0.1 (high)** в `@capacitor/cli` 8.6.2 (`tar@7.5.24`, нужен ≥ 8.0.2). Только инструмент сборки APK, в программу не входит; `npm audit --omit=dev` — 0. Исправление — новая версия `@capacitor/cli` или `overrides` на мажорный `tar` 8: это смена версий, решение архитектора.
3. **Эталоны.** 113 эталонов из `redesign` (7ffb3b10, 2026-12-13 13:01) были нарисованы до последующих правок той же ветки (стеклянная шапка, темы §11.4, «Команды» §10.5); код после слияния совпадает с `redesign`. Перерисованы все 223 (`--update-baseline`), выборочно просмотрены.
4. **Живая проверка оболочки поверх 0.82.0.** Экран «Aisana, теперь 0.90.0» и «Обновить» — новые экраны (не заглушка); NSIS запущен `/S /NS`, код 0, в реестре 0.90.0; удалённый ярлык на рабочем столе не появился; Aisana открылась в новом виде («Команды»). Кольцо 0→100 и экран «Готово» глазами не видел: установка шла ~5 с, а мои снимки экрана не совпали с окном (масштаб 125 %).
5. **Открыто: автозапуск после «Готово».** Во втором прогоне окно установщика оказалось за другим окном: через 60 с после «NSIS exited with 0» Aisana так и не запустилась, оболочка висела. Вероятно, WebView2 тормозит `setTimeout(10 с)` в `installer/ui/src/App.tsx` для закрытого окна. Предложение: запускать по таймеру в Rust (после `setup_done{ok:true}`), а не в странице — решение архитектора.
6. **Размер оболочки:** `Aisana-Setup-0.90.0.exe` 23,8 МБ при вложении 14,6 МБ → оболочка ≈ 9,2 МБ (в T59.3 — ≤ 6 МБ). Не уменьшал.
7. **ru, обращение на «вы»:** `voice.speech_delete_shared` («уберите»), `voice.speech_delete_failed` («Попробуйте»). check-i18n русский не проверяет; в сборку 0.90.0 вошло так.

## 0.90.0, T60.F: живые проверки не сделаны — экраном пользовались (2026-12-14)

1. **Первый запуск Aisana-Setup.** Я только запустил его и снял окно. Кнопки нажимал не я: «Обновить» — через 5 с после запуска, «Повторить» — через 3 с, «Запустить» — через 2 с после «Готово». Журнал `%TEMP%\aisana-setup.log`: первая попытка — «closed 1 running process(es)», затем **NSIS exited with 2**; повтор — код 0. Aisana запустилась кнопкой (строки «launching Aisana after the countdown» в журнале нет), а не таймером.
2. **Второй запуск.** На экране приветствия поверх установщика оказался Проводник (PID 1708). Проверка PID отказалась нажимать «Обновить». Установщик (мой PID) закрыт на экране приветствия, установка не начиналась.
3. **Не проверено вживую:** автозапуск через 10 с при свёрнутом окне, мигание кнопки на панели задач, акрил панели трея над текстом, поиск «громк» в «Командах». Покрыто тестами: `count_down` (подставные часы), `backdrop::choose`, `{app}` (Rust и `commandsModel`).
4. **Открыто: код 2 у NSIS при обновлении поверх работающей Aisana.** Оболочка закрыла 1 процесс `aisana-agent.exe`, но NSIS всё равно завершился с кодом 2; повтор прошёл. Вероятно, после `TerminateProcess` файл ещё занят (дочерние процессы, WebView2). Предложение: ждать, пока `aisana-agent.exe` в папке установки станет доступен на запись (до 5 с), или повторять NSIS один раз сам — решение архитектора.


## 0.90.0, T60.P: тег v0.90.0 стоит не на коммите сборки (2026-12-14)

Тег `v0.90.0` создан с первым черновиком и указывает на `4fdec9d2` (release: v0.90.0). Файлы выпуска пересобраны после T60.F из `6f4bbfcf` (сборка 18:11, последний коммит кода). Бинарники, хеши и подписи верны; расходится только архив исходников на странице выпуска. Перенос тега — force-push, правилами запрещён. Выпуск опубликован с тегом как есть. Решение владельца: оставить или перенести тег на `6f4bbfcf` (`git tag -f v0.90.0 6f4bbfcf; git push -f origin v0.90.0`).
**Закрыто (2026-12-14):** тег не переносится (TASKS §0, правило «Тег выпуска», `4730d24e`); в описание выпуска v0.90.0 добавлена строка «Files built from 6f4bbfcf».
## M64 · T64.1: казахские команды по закрытому списку — замер (2026-12-15, в продукт ничего не встроено)
Скрипт: `tools/voice-eval/kk-closed.py` (звуки и модели — вне git, `C:\DEV\IQON\voice-eval-data`). Список из шаблонов `shared/voice/kk.json`: 2234 фразы, 244 команды; шаблоны со свободным текстом и числами не входят, программы — калькулятор, YouTube, браузер. Лицензии: модель Vosk kz small и libvosk — Apache-2.0, stt-kkru — CC-BY-4.0.

| Способ | Владелец: фразы из списка (15 из 20) | Владелец: не та команда (20) | Синтетика: из списка (34 из 100) | Синтетика: не та команда (100) | Ложные на FLEURS kk (100) |
|---|---|---|---|---|---|
| сейчас: точное совпадение (порог 0) | 3/15 (20 %) | 0 | 20/34 (59 %) | 0 | 0 |
| (а) kk-ru + расстояние, порог 0,3 | 12/15 (80 %) | 2 | 31/34 (91 %) | 5 | 0 |
| (а) то же, порог 0,4 | 13/15 (87 %) | 3 | 31/34 (91 %) | 14 | 0 |
| (б) Vosk small + грамматика, уверенность ≥ 0,7 | 14/15 (93 %) | 0 | 32/34 (94 %) | 2 | 0 |
| (б) то же, уверенность ≥ 0,9 | 13/15 (87 %) | 0 | 32/34 (94 %) | 2 | 0 |

Время на фразу (медиана): (а) 95 мс распознавание + 52 мс сопоставление (Python); (б) 135 мс вместе с построением грамматики. Размер: (а) новых файлов нет (модель 126 МБ уже есть); (б) модель 60 МБ скачать / 107 МБ на диске + libvosk и библиотеки около 52 МБ — предел «≤ 100 МБ» выполнен только для скачивания.

Оговорки:
- Пороги подобраны на тех же записях, отдельной проверочной выборки нет; записей владельца всего 20.
- FLEURS — длинные прочитанные предложения, ложные срабатывания на короткой бытовой речи не проверены. Грамматика (б) тянет любой звук к фразе из списка, поэтому это главный непроверенный риск.
- В словаре Vosk нет части слов таблицы (например «ойнат», «тыңдат», «болдырма») — такие фразы он не услышит.
- В `kk.json` нет обычных фраз владельца «музыканы қос», «жұмыс үстелін көрсет», «бүгін ауа райы қандай» — стоит добавить в таблицу при любом выборе.

Выбор способа — архитектор. По цифрам лучше (б): выше 85 % без неверных команд на записях владельца.

## M64 · T64.2: дообучение распознавания казахского — разведка (2026-12-15, ничего не скачано)
- Лицензия KSC2: на сайте ISSAI — CC BY 4.0 (коммерция разрешена; в продукте нужна фраза об использовании корпуса, https://issai.nu.edu.kz/kz-speech-corpus/), в карточке Hugging Face — MIT. Обе разрешают дообучать и раздавать веса с указанием автора.
- Объём: около 1200 часов, более 600 тыс. фраз, есть смесь казахского с русским; на Hugging Face без запроса доступа, 75 ГБ.
- Риск: часть записей — телевидение, радио, парламент; права на исходные передачи отдельно не проверены.
- Сколько часов нужно whisper small: опубликованного замера для small на KSC2 не нашёл.
- Видеокарта нужна. Ориентир Hugging Face: whisper small, 4000 шагов при пачке 16 (16 ГБ) — 5–10 часов. На RTX 2060 SUPER (8 ГБ) — пачка 8 с накоплением, дольше (оценка, не замер).
- Готовые дообученные модели уже есть: `akuzdeuov/whisper-base.kk` (Apache-2.0, по карточке WER 15,36 % на KSC2), `abilmansplus/whisper-turbo-ksc2` (MIT).
- Вывод: **можно; нужен владелец** (скачать 75 ГБ и занять видеокарту на ночь и больше). Сначала дешевле замерить готовые модели на записях владельца — возможно, своё дообучение не понадобится.

## M63 · T63.1: что заметить (не мешает)
- `windows_layout`: если часть окон не нашлась, действие считается выполненным, а «N windows not found» пишется только в журнал — исполнитель действий возвращает `Result<(), String>` и не умеет отдавать сообщение при успехе.
- Вживую проверено на одном мониторе и своём пробном окне; приложения из Store и голосовой путь «смотри → запомни как» не проверялись (проверки — в MANUAL_CHECKS).

## M64 · T64.3: whisper-base.kk — замер не доведён, конвертация заблокирована (2026-12-15)
- Лицензия по карточке kuzdeuov/whisper-base.kk (ревизия 2f0727ca): **Apache-2.0**; дообучена на KSC2 (около 1000 часов), WER 15,36 % на тесте KSC2. Скачано в C:\DEV\IQON\voice-eval-data\models\whisper-base-kk (вне git), конвертер convert-h5-to-ggml.py (whisper.cpp) и mel_filters.npz (openai/whisper) — рядом, в convert\; окружение convert-venv (torch CPU, transformers).
- **Стоп:** запуск скачанного скрипта конвертации дважды отклонён автоматической проверкой разрешений («Undermining Oversight»). Скрипт я прочитал целиком — он только читает локальную модель и пишет ggml-model.bin. Обходить (свой конвертер и т. п.) не стал. Команда: convert-venv\Scripts\python.exe -I convert\convert-h5-to-ggml.py models\whisper-base-kk convert\whisper whisper\kk, затем whisper\Release\whisper-quantize.exe whisper\kk\ggml-model.bin whisper\kk\ggml-model-q5_1.bin q5_1, затем 
ode tools/voice-eval/bench.mjs --work <work> --only whisper-base-kk --owner и python -I -X utf8 tools/voice-eval/kk-whisper.py --work <work> --model whisper-base-kk.
- Готово: запись whisper-base-kk в ench.mjs; 	ools/voice-eval/kk-whisper.py (способ (а) на записях модели, порог выбирается на одной половине и проверяется на другой, WER диктовки на FLEURS kk и фразах владельца). Скрипт проверен на сохранённых записях kk-ru — цифры сходятся с T64.1.
- Для сравнения пересчитано на текущем списке (2267 фраз, после T64.4 в нём 17 из 20 фраз владельца): (а) kk-ru, порог 0,3 — 14/17, 1 не та; (а) порог 0,4 — 15/17, 1 не та; (б) Vosk small + грамматика, уверенность ≥ 0,7 — 16/17, 0 не та, 0/100 ложных на FLEURS.
- Нужно от владельца: разрешить запуск этого скрипта конвертации (или сделать конвертацию самому и положить whisper\kk\ggml-model.bin).

**T64.3 — итог замера (2026-12-15, после разрешения конвертации; в продукт ничего не встроено).** Конвертация: convert-h5-to-ggml.py → ggml f16 → в модели 51869 слов вместо 51865 (4 лишних строки), whisper.cpp из-за этого путал служебные токены («unknown language id 100»); лишние 4 строки эмбеддинга отрезаны своим скриптом, затем q5_1 (59,7 МБ). Модель на тех же записях, способ (а), пороги: подбор на одной половине записей, проверка на другой.

| Способ | Владелец: из списка (17) | Владелец: не та | Синтетика: из списка (34) | Синтетика: не та | Ложные на FLEURS (100) |
|---|---|---|---|---|---|
| (а) kk-ru + расстояние, порог 0,3 | 14/17 (82 %) | 1 | 31/34 | 5 | 0 |
| (а) whisper-base.kk, порог 0,3 | **0/17 (0 %)** | 0 | 10/34 (29 %) | 0 | 0 |
| (а) whisper-base.kk, порог 0,4 | 0/17 | 0 | 12/34 (35 %) | 3 | 0 |
| (а) whisper-base.kk, порог подобран на части 1 (0,2) → проверка на части 2 | 0/7 | 0 | 3/16 | 0 | 0 |
| (а) whisper-base.kk, порог подобран на части 2 (0,25) → проверка на части 1 | 0/10 | 0 | 5/18 | 0 | 0 |
| (б) Vosk small + грамматика, уверенность ≥ 0,7 | **16/17 (94 %)** | **0** | 32/34 (94 %) | 2 | 0 |

Диктовка (WER, сырой, %): whisper-base.kk — FLEURS kk **20,0**, фразы владельца **149,1** (на коротких командах выдумывает длинный текст), 546 мс; kk-ru — 13,8 / 49,1 / 95 мс; Vosk small — 26,9 / 32,1 / 647 мс.

**Правило выбора (команды ≥ 90 % и 0 неверных у владельца): whisper-base.kk не проходит (0 %), Vosk (б) проходит (94 %, 0 неверных).** Выбор — Vosk (б); решение и код в продукт — архитектору отдельной задачей. Оговорка: проверена квантованная q5_1; f16 не пробовали, но разрыв (0 из 17) слишком велик, чтобы объясняться квантованием. Записей владельца 20, проверочные половины — 7 и 10 записей.

## M64 · T64.5: казахские команды через Vosk (2026-12-15, ветка kk-vosk, в main не слито)
**Лицензии (первоисточники):** библиотека vosk-api — Apache-2.0 (`COPYING` в github.com/alphacep/vosk-api); модель `vosk-model-small-kz-0.42` — Apache 2.0 (таблица на alphacephei.com/vosk/models). Свободные → записаны в `NOTICE.md` (раздел «Kazakh commands») вместе с SHA-256. Внутри архива библиотеки ещё `libstdc++-6.dll`, `libgcc_s_seh-1.dll` (исключение GCC Runtime Library) и `libwinpthread-1.dll` (MinGW-w64).

**Версии и файлы.** Готовая Windows-сборка есть только у выпуска v0.3.45 (у v0.3.50 — тег без файлов): `vosk-win64-0.3.45.zip`, 14 882 445 байт. Модель — `vosk-model-small-kz-0.42.zip`, 59 697 294 байт. Оба — в `shared/ai/manifest.json` (`kind: "vosk"`, `vosk-runtime`, `vosk-model-kz`), качаются только когда среди языков речи есть kk.

**Решение для архитектора 1 — крейт-обвязка не взята.** `vosk` на crates.io — последняя версия 0.3.1 (MIT), но она линкуется с libvosk при сборке: агент не запустился бы без библиотеки, а библиотека должна скачиваться по требованию. Сделано как у sherpa-onnx: агент сам загружает `libvosk.dll` во время работы (LoadLibrary + GetProcAddress, девять функций `vosk_api.h` 0.3.45) в отдельном процессе `--vosk-worker`; новых зависимостей в Cargo нет. Если нужен именно крейт — это отдельное решение (придётся линковать библиотеку в установщик).

**Решение для архитектора 2 — новый хост загрузки.** Модель опубликована только на `alphacephei.com` (на Hugging Face у `alphacep` её нет). В `ALLOWED_HOSTS` добавлен `alphacephei.com` (было 7 хостов, стало 8; тест на «чужие» хосты расширен); целостность по-прежнему решает SHA-256 манифеста. В DATA_MODEL §«Хосты загрузки» строка устарела — поправит архитектор. Запасной путь: зеркало файла в релизе на GitHub (лицензия позволяет) и убрать хост.

**Что сделано.** `voice/kk_grammar.rs` — грамматика из `kk.json` (все шаблоны из постоянных слов, `{v:…}` и `{app}`, плюс `desktop_phrases`; шаблоны со свободным текстом и числами не входят); `voice/vosk_engine.rs` — процесс-обёртка, порог уверенности 0,7 (среднее по словам); `Supervisor::transcribe_command_among` — только для команд (диктовка kk остаётся на kk-ru): если Vosk уверен ≥ 0,7 — его фраза и есть команда, иначе остаются слова kk-ru и фраза не понята (переспрашивается как раньше). Vosk — отдельный слот: не грузится без kk в языках (`settle_first_recognition` выгружает), выгружается по тишине, его сбой пишется в журнал и не останавливает голос. Окно: у казахского «Команды: точнее (+75 МБ)» (11 языков), размер — сумма из манифеста (14,9 + 59,7 = 74,6 МБ скачать; на диске модель ≈ 107 МБ и библиотеки ≈ 54 МБ). «Удалить» у kk убирает и модель Vosk.

**Замер через приложение** (`stt_commands --langs kk`, путь `transcribe_command_among`, таблица разбирает услышанное, release):
| Набор | только kk-ru | + Vosk |
|---|---|---|
| Записи владельца, 20 фраз (все из таблицы) | 5/20 (25 %) | **17/20 (85 %), неверных 0** |
| Синтетика kk, 100 (65 из таблицы) | 39/100 | 49/100 |

Время на фразу: 141 мс → 349 мс в среднем (с первым запуском Vosk ≈ 1,5 с на 20 фраз; в работе ≈ 270 мс). Три непонятые фразы владельца — «екі минуттан кейін су ішуді еске сал» (напоминание со временем — свободный текст), «интернеттен борщ рецептін ізде» (поиск — свободный текст), «тапсырмалар диспетчерін аш» (нет такой формы в таблице); все три — «не понято», не «неверная команда». Это 85 % против 94 % в T64.1: там считали по способу «фраза ∈ списка» (15 из 20), здесь — все 20 через таблицу, включая фразы со свободным текстом, которым закрытый список не помогает.
Не измерено: ложные срабатывания на короткой бытовой речи и на других языках при [kk, ru, en] (грамматика тянет звук к фразам списка; порог 0,7 и `[unk]` — единственная защита). Проверка с живым микрофоном владельца — в MANUAL_CHECKS после слова архитектора.

## T65.3 + T65.5 - 0.92.0 draft waits for the redesign marker (2026-12-16)

**Blocker.** `origin/redesign` has no commit with the message `redesign: ready for merge 0.92.0 #2` (the last marker is `efb7d28a`, without `#2`; the tip is `f519c209` T65.6b Moon and Glass v2). Per the instruction, nothing was merged or built.

**Done before the stop.** T65.1 (`0753b4ee` merge of `origin/kk-vosk`, `b2706863` MANUAL_CHECKS 0.92.0) and T65.2 (`0823ea32`) are on `main` and pushed.

**To continue.** When the marker appears: fetch, merge `origin/redesign` (docs conflicts: main), checks, version 0.92.0, installer and APK, draft without a tag.

**Решено 2026-12-16:** маркер `104b7aa6` (redesign: ready for merge 0.92.0 #2) появился, `origin/redesign` слит в main, сборка 0.92.0 выполнена.

## T65.7 п. 5 (2026-12-16): поворот телефона между книжной и альбомной — настройки «авто» нет
- Ожидание задачи: при ориентации «авто» или без поля пульт следует повороту телефона.
- Как сейчас (код и DATA_MODEL совпадают): `display.orientation` — только `"landscape" | "portrait"`, отсутствует = `"landscape"` (DATA_MODEL §3, §3.7: «поворот по датчику не поддерживается»). Значения «авто» нет ни в модели, ни в `validate`, ни в окне. Книжную или альбомную выбирают только в окне ПК (Вид → Ориентация), раскладка при этом пересобирается `rotateLayout` (сетка транспонируется, не поместившееся уходит на новые страницы).
- У телефона есть своё «авто» (`decka.turn.v1`, §10.9), но оно переворачивает только на 180° внутри выбранной ориентации (зарядкой влево/вправо), книжную в альбомную не меняет — по §10.9 намеренно.
- Код не менялся. Нужно решение архитектора: добавлять ли `orientation: "auto"`, и тогда — как одна раскладка выглядит в двух положениях (две сетки, транспонирование на лету без сохранения или что-то ещё).

## T68.2 п. 1 (2026-12-17): DirectML для голоса Aisana не включён — нужны лишние зависимости
- `ort` 2.0.0-rc.15 собран с `load-dynamic` и берёт `onnxruntime.dll` 1.28.2 из уже скачиваемого рантайма Piper (sherpa-onnx 2.0.3). Эта сборка только для процессора: провайдера DirectML в ней нет.
- Для видеокарты нужны ещё две библиотеки: `onnxruntime.dll` из пакета `Microsoft.ML.OnnxRuntime.DirectML` и `DirectML.dll` (отдельная загрузка, своя лицензия Microsoft, второй ONNX Runtime рядом с первым). По условию задачи («только если собирается без лишних зависимостей») не делал.
- На процессоре первый звук короткого ответа 0,55–0,78 с (p50). Если видеокарта всё же нужна — решение архитектора: добавлять ли эти две библиотеки в `tts-models`.
- Для архитектора в docs (не редактировал): версия `ort` в ARCHITECTURE; поля `replyTimbre`, `replyEnglishVoice` и значение `replyEngine: "aisana"` в DATA_MODEL; команды `reply_voice_set_timbre`, `reply_voice_set_english` в PROTOCOL.

## T69.4 (2026-12-18): FPS в Glass v3 при замедлении CPU ×4 и отсутствие эмулятора Android 8
- **Эмулятор Android 8:** в окружении отсутствует (`adb devices` пуст, `emulator.exe` не установлен) — замер на Android 8 не выполнен.
- **Chrome 360×800 (DPR 2, CPU ×4):**
  - полный Glass v3 (`reduced=0`): нажатия **30.0 fps** (< 50 fps), прокрутка/свайп **86.3 fps**;
  - режим «меньше эффектов» (`reduced=1`, подложка `rgba(255,255,255,.78)` без размытия): нажатия **149.5 fps**, свайп **136.3 fps**.
- **Предложение (DESIGN §1.4b не менялся):** при падении частоты ниже 50 к/с или на слабых устройствах отключать SVG-линзу `#aisana-lens` и `backdrop-filter: blur(24px) saturate(140%) brightness(1.08)` (автопереход в `reduced=1` `rgba(255,255,255,.78)`).

## T68.3 (2026-12-18): «два окна и два голоса» — на ПК работали две копии агента
- Причина: тестовая AisanaTest (папка aisana-test на D) осталась в автозагрузке Windows и при входе стартовала без `AISANA_CONFIG_DIR`, то есть на рабочем конфиге, рядом с установленной Aisana. Обе слушали «Айсана». В `voice.log` две сессии с разными часами, в `phrases.jsonl` почти каждая фраза дважды.
- Сделано: слово «Айсана» в одном сеансе Windows слушает только одна копия (именованный мьютекс `Local\Aisana.wake-word`); вторая пишет в окне «Another copy of Aisana on this PC listens for the name». Горячая клавиша и так достаётся только первой.
- Архитектору: внести это в ARCHITECTURE; сообщение второй копии пока только по-английски, как остальные причины состояния слова вызова. Правило «ru и kk в пределах 1,5 с, язык по большему счёту» отдельного кода не требует: детектор слова один (русская модель), повтор ближе 2,5 с отбрасывается.
- Тестовую копию запускать только с `AISANA_CONFIG_DIR` (конфиг с `autostart: false`), после прогона проверять, что в разделе Run реестра нет `AisanaTest`.

## 0.93.1 (2026-12-19): что заметил при проверке черновика (не блокирует)
- Синтетический WAV «what time is it» голосом en_GB alba (`entime.wav`) модель `whisper-small` при языках [ru, kk, en] поняла как вопрос про команду («which team…»): Aisana ответила, что не знает, какую команду имеют в виду. С `time-en.wav` из T68.5 и точным распознаванием (`accurateStt`) три раза из трёх прозвучало «It is 10:39/10:40» целиком. Какая из двух разниц (запись или модель) решает, не проверялось.
- Первая фраза, которой нужна языковая модель, в AisanaTest (диск D — HDD) ждёт загрузки около 80 с.
- Черновик на AisanaTest не устанавливался установщиком (у него тот же идентификатор, что у рабочей Aisana): `aisana-agent.exe` распакован из `Aisana-0.93.1-nsis.exe` черновика и запущен на профиле AisanaTest (`AISANA_CONFIG_DIR`). Сам установщик 0.93.1 не проверен.

## Решения архитектора 2026-12-19
- **T68.2 п. 1, DirectML:** не добавлять. Голос Aisana работает на процессоре (первый звук 0,55–0,78 с), второй ONNX Runtime и `DirectML.dll` не нужны. Закрыто.
- **T68.3, две копии агента:** мьютекс `Local\Aisana.wake-word` принят. Правило для всех агентов: AisanaTest — только с `AISANA_CONFIG_DIR` и `autostart: false`, после прогона проверять Run в реестре. Закрыто.
- **T65.7 п. 5, ориентация «авто»:** отложено до M70 (по итогам T70.1 — нужно ли это вообще обычному пользователю). Записано в DEFERRED.
- **0.93.1:** черновик, не опубликована (проверено по GitHub 2026-12-19; Latest — 0.93.0). Заметки проверки черновика — не блокеры; `entime.wav` и долгая первая загрузка модели на HDD войдут в T70.2.

## T69.4a (2026-12-19): Glass v3 без линзы и анимация только transform/opacity при нажатии
- **Chrome 360×800 (DPR 2, CPU ×4), полный режим:**
  - до (с `#aisana-lens` + `box-shadow`/`filter` при нажатии): нажатия **20.2 fps**, свайп **59.6 fps**;
  - после (без линзы, при нажатии только `transform` и `opacity`): нажатия **14.8 fps** (< 50 fps из-за программного переразмытия `backdrop-filter: blur(24px)` при масштабировании клавиш), свайп **79.9 fps**.
- **Автопереход в `reduced` (§1.4a):** `glassPerf.shouldReduce(14.8) === true` (< `MIN_FPS = 45`), автоматически включает `data-reduced="1"` (`149.5 fps` нажатия / `136.3 fps` свайп).

## T70.4 (2026-12-19): память с загруженными моделями не уменьшилась на 25 % (не блокирует)
- **Сделано:** `llama-server` с `--parallel 1`; `stt-kkru`, whisper, Vosk и `tts-worker` уходят не позже модели ИИ (`voice.unloadAfterMin`, не дольше 10 мин). `stt-kkru` предзагружается только при старте. В режиме «только команды» whisper по-прежнему уходит через 1 мин.
- **Замер** (RTX 2060 SUPER, `unloadAfterMin` = 1, отладочная сборка): после выгрузки 67 МБ private working set (до голоса 84) — первая цель достигнута. С моделями 1425 МБ (было 1340–1385) — вторая цель (≤ 1,05 ГБ) **не достигнута**: `llama-server` 731 МБ (выделено 3,9 ГБ против 4,0), `tts-worker` 413, `stt-worker` 192.
- **Флаги `llama-server`** (отдельные запуски): `-b 512 -ub 128`, `--ctx-checkpoints 0 --no-warmup`, `--no-host` — выигрыш не больше 50 МБ; `--no-mmap` не стартует за 40 с.
- **Варианты для архитектора:** лёгкая модель (2B) по умолчанию; выгружать `tts-worker` и `stt-worker` через 1 мин после ответа (−0,6 ГБ, первая фраза медленнее); принять 1,4 ГБ.
- **Цена выгрузки:** после 10 мин тишины `stt-kkru` и голос грузятся заново (раньше оставались в памяти). С одним слотом при чередовании команд и диктовки подсказка модели обрабатывается заново.

## T70.5 (2026-12-19): выброс 4,5 с — фраза во время загрузки модели (не блокирует)
- **Замер** (AisanaTest, «который час» 20 раз подряд): 1-я 1,3 с, **2-я 5,2 с**, остальные 18 — 95–125 мс.
- **Стадии 2-й фразы:** распознавание 985 мс (обычно ~100), от готового текста до `executed` ещё ~3,7 с (обычно < 10 мс). Вся фраза попала в 12 с, пока `llama-server` грузил модель (11:50:51–11:51:03 по `aisana.log`; загрузка начинается по речи первой фразы, T67.3a). После загрузки задержки нет.
- **Вывод:** фраза из таблиц ждёт из-за нагрузки от загрузки модели; что именно занято (диск, GPU, замок в агенте) — не выяснено. Очевидной малой правки нет, код не менялся. Вариант: начинать загрузку модели после ответа на таблицную фразу (тогда первая фраза «для модели» станет медленнее).

## T70.6b (2026-12-19): QR для ссылки на APK до выдачи кода сопряжения
- В `PairingTab.tsx` до выдачи кода показаны проверка одной сети и ссылка на APK (`RELEASES_URL`), но генератор QR (`qrcode`) есть только в Rust (`agent/core`), без новой IPC-команды `apk_qr` (или аналога) QR-код для ссылки на APK до `start_pairing` не рисуется. Нужно от Sonnet в `agent/core` + `src-tauri`.

## Решения архитектора 2026-12-19 (по отчёту 0.94.0)
- **T70.4:** 1,4 ГБ с загруженными моделями принимается. Главный выигрыш уже есть: модели грузятся только при голосе и уходят полностью (простой 67 МБ). Лёгкую модель по умолчанию и раннюю выгрузку не делаем, чтобы не замедлять первую фразу. Закрыто.
- **T70.5:** выброс принят как есть, код не меняем. Вернуться, если владелец заметит задержку на живом ПК. Закрыто.
- **0.93.1** отдельно не публикуется: её исправления входят в 0.94.0, а две её проверки владелец делает вместе с проверками 0.94.0.
- **T70.6a, `voice.lang`:** дописаны в PROTOCOL §9 и §3.
## T70.8 не готов: выпуск 0.94.0 ждёт (2026-12-19, исполнитель)
- T70.9 сделан и закоммичен (`93f694a2`). Маркера «redesign: ready for merge 0.94.0 fix» в ветке `redesign` нет.
- В `C:\DEV\IQON\Decka-redesign` незакоммиченные правки, последняя в 16:34: по две новые строки в `ar/de/en/es/fr.ts` и правки `BLOCKERS.md`; в остальных словарях меняются только концы строк. Карточки языков и узкое меню не менялись. Правки не трогал.
- Слияние и пересборка установщика (шаги 2–3) не делались, черновик 0.94.0 прежний.
- Ещё от T70.9: шаблоны ответов быстрого пути лежат в `agent/core/src/voice/said.rs` (11 языков), а не в `shared/src/i18n`: APK 0.94.0 не пересобирается и новых ключей не знает.

## T70.10: цифры и что не сошлось (2026-12-19, исполнитель)
Стенд: `voice_stages` с `AISANA_STAGES_WAKE=1` — настоящий детектор имени, чтение потока как в агенте, настоящее распознавание; действия не выполняются. Фразы синтезированы Piper (не живой голос). Время — от конца речи до начала действия.
- ru, kk, en, модель в памяти: из 15 фраз детектор сработал на 13; верное действие — 12. Команды таблиц: 0,52–0,86 с; `пауза` 3,0 с, `покажи рабочий стол` 2,3 с, одна казахская 2,2 с (конец фразы после 2 с тишины); `прибавь громкость` расслышано как `прибавь гром` и ушло в модель — 4,7 с.
- Распознавание и модель выгружены (`AISANA_STAGES_COLD=all`), 5 фраз ru: 1,2–1,5 с. Пауза 2 с после имени и «только имя» работают как раньше.
- Не выполнено «≤ 0,5 с»: конец фразы по T67.2 сам ждёт 0,5 с тишины. Порог не менялся — решает архитектор.
- Детектор не услышал `открой блокнот` и `play music` (сам детектор не менялся).
- en: имя перед `volume up` распознано как `I saw the` и не отрезано, фраза ушла в модель вопросом. Это при `name_check: false`; при `true` такая фраза отбрасывается.
- Отклонение от п. 1: агент получает весь буфер 1,5 с вместе с именем, а не звук с конца имени: отметки времени детектора не читаются, а имя в тексте нужно для проверки ложных срабатываний. Имя отрезается из текста.
- Изменение поведения: звук до срабатывания теперь добавляется и при `name_check: false` (раньше не добавлялся).
- Живая проверка (10 фраз) не проводилась: нужен голос владельца, а тестовая копия не слушает имя, пока запущена установленная Aisana. См. MANUAL_CHECKS 0.94.1.

## T70.11: цель замера не достигнута, сборка 0.94.1 не сделана (2026-12-19, исполнитель)

Сделано: все фразы таблиц ru, kk, en идут без модели (тест `no_phrase_of_the_tables_needs_the_model`, было 51 в модель), 30+ частых команд тоже (`the_most_frequent_commands_need_no_model`), «I saw the» добавлено в формы имени.

Замер (15 синтетических фраз, тёплый запуск): верное действие 13 из 15 (цель ≥ 14); из 13 выполненных дольше 1 с две: «пауза» 1,14 с, «volume up» 1,25 с; остальные 0,48–0,77 с.

1. «Открой блокнот» (ru) и «play music» (en): детектор имени не срабатывает, в том числе на высокой чувствительности. Пока не менять модель или ключевые слова детектора, потолок — 13 из 15. Это решение архитектора.
2. «volume up»: быстрая проба слушает только основной язык (ru → «баума ап»), английскую фразу узнаёт лишь вторая, по всем языкам.
3. «пауза»: команда узнана с первой пробы, конец по звуку виден на ~0,9 с, затем финальное распознавание слышит «pausa» и считает фразу английской (ответ «Done» вместо «Готово»). Использовать результат пробы вместо финального распознавания — изменение конвейера, не делал.

Допущения, которые стоит подтвердить: «рабочий режим» / «work mode» / «жұмыс режимі» запускают режим с именем «рабочий» / «work» / «жұмыс»; «басты бетті аш» открывает первую страницу; вопрос, дословно записанный в таблице («что в корзине»), выполняется, если действие не опасное.

## T70.11a: в живой проверке имя пропущено 2 раза из 10, черновик 0.94.1 не собран (2026-12-20, исполнитель)

Тестовая копия (сборка из main, `AISANA_CONFIG_DIR`, автозапуск не менялся), микрофон RØDE NT-USB+, чувствительность medium. Владелец подтвердил, что сказал все фразы. Детектор не трогал.

**Имя пропущено, ничего не выполнено:**
- «Айсана сделай тише» — в логе перед следующей фразой есть 3,8 с голоса и ни одного срабатывания.
- «Айсана следующий трек» — срабатывания нет; отдельного следа голоса в сводках микрофона (раз в 5 с) не видно, стоит проверить и захват звука, не только детектор.

Пробная фраза «Айсана который час» (не в счёт), судя по логу, тоже пропущена.

**Остальные 8, время от конца фразы до действия:** включи музыку 0,8 с; пауза 0,7 с (в окне продолжения, ответ по-русски); прибавь громкость 0,6 с; открой блокнот 0,7 с; покажи рабочий стол 0,7 с; play music 6,3 с (грузилась модель английского); volume up 1,2 с; what time is it 2,5 с — с третьего раза.

**Отдельно:** «what time is it» дважды распознано русским распознавателем как «тайм из ит» / «вот тайм из ит», ушло в модель и не выполнилось (имя было услышано). При основном языке ru английские фразы ждут 1–2 с конца: быстрая проба слышит только русский.

## T70.12 остановлена на п. 4: модель английского добавляет больше 300 МБ (2026-12-20, исполнитель)

Замер: `whisper-server` с `ggml-small-q5_1.bin` (вторая модель, ею слушается en), запущен отдельно с аргументами агента (`-t 8`), три распознавания одной фразы. Первая модель (ru, kk) не входит: она грузится и сейчас.

| Сборка whisper | Рабочий набор: после загрузки → после распознавания | Выделенная память процесса | Видеопамять |
|---|---|---|---|
| CUDA | 299 → 446 МБ | 1163 → 1410 МБ | 525 МБ |
| CPU | 296 → 365 МБ | 844 → 856 МБ | 0 |

Добавка выше порога 300 МБ в обоих вариантах, поэтому модель при включении голоса не грузится, по п. 4 — стоп. Код не менялся, пп. 1–3 и 5 не начаты, черновика 0.94.1 нет.

**Решает архитектор:**
1. Принять добавку и грузить обе модели при включении голоса.
2. Не грузить заранее, а начинать загрузку en в момент срабатывания имени: лишней памяти в простое нет, но первая английская фраза всё равно может ждать загрузку.
3. Модель поменьше для английских команд (память и качество не измерены).

Пока не решено, цель п. 5 «английские ≤ 1,5 с» для первой фразы не достигается (в живой проверке «play music» — 6,3 с).

**К п. 1 (по журналу вчерашней проверки):** перед двумя удачными повторами есть сводки `peak=0.0715 model=15 hits=0` и `peak=0.0644 model=40 hits=0`: голос дошёл до детектора, срабатывания не было. Значит, как минимум там теряет детектор, а не захват. Для «следующий трек» это не проверено; какая сводка к какой фразе относится, по журналу точно не сказать.

## T70.12 п. 5: имя прошло (1 пропуск из 10), английские нет; черновик 0.94.1 не собран (2026-12-20, исполнитель)

Тестовая копия (сборка из `0757e287`, без п. 4a, появившегося позже), те же 10 фраз. **Микрофон другой:** MCHOSE V9 PRO (гарнитура), а не RØDE NT-USB+; уровень низкий (пики 2–12 % шкалы), с прошлой проверкой напрямую не сравнивать.

- **Имя:** пропущено 1 из 10, «следующий трек» (повтор прошёл). Запись пропуска сохранена: голос есть (до 12 %), распознавание слышит «э на следующий трек», значит теряет детектор.
- **«play music»** — не прошло по времени: услышано «плэйс мьюзик» (такого написания нет в таблице транслита), язык ru, ушло в модель; 2 с тишины + 2,4 с = около 4,5 с. Выполнено верно.
- **«what time is it»** — с первого раза неверно: «ава таймезет» → модель → приветствие. Повтор: «What time is it?», около 0,8 с.
- **«volume up»** — около 0,6 с.
- Вероятная причина обоих промахов: вторая модель не признала речь английской (акцент, короткая фраза), и остались слова первой. Звук этих фраз не сохранялся, проверить нечем.
- Русские: в основном 0,6 с. Первая фраза после запуска («включи музыку») — 6,5 с от начала распознавания по журналу фраз (первая модель ещё грузилась). «открой блокнот» услышано «блокнок», без раннего конца (2 с).

Записи пропусков, `voice.log` и `phrases.jsonl`: `D:\aisana-test\t70-12-live\`. Из трёх записей пропуск один (`miss-…495669`); `…443708` — продолжение уже услышанной фразы (запись пропусков режет отрезок по 5 с), `…554501` — без слов.

## T70.13 готово для вида (2026-12-20, исполнитель)

Для T70.13b (ветка `redesign`, сначала взять `main`):
- `VoiceStatus.speechNotice: true` — показать плашку со строкой `voice.speech_langs_notice` (`{lang1}`, `{lang2}` — названия `speechLangs[0]` и `[1]`); кнопка «Понятно» — `voice_set({ speechNoticeSeen: true })`. Выбор языков вручную тоже убирает плашку.
- `voice_set` с тремя языками — ошибка `invalid_args: …`. В `agent/src/tabs/SpeechLanguages.tsx` ещё `MAX_SPEECH_LANGS = 3`, а `voice.speech_langs_desc` говорит «До трёх» — оба меняются в T70.13b.

## T70.12b и T70.13: живая проверка (2026-12-20, владелец, RØDE NT-USB+)

Сборка из `6afc7a63`, поставлена вместо установленной 0.94.0.
- Имя: пропущено 1 из 10 («следующий трек», повтор прошёл). Английские: «play music», «volume up», «what time is it» с первого раза, около 0,6 с (пауза 500 мс + распознавание 0,1 с). Критерий п. 4 выполнен.
- «Оксана пришла» 10 раз — ничего.
- Найдено по журналу и исправлено: повторное слабое срабатывание во время записи забирало поток звука, запись обрывалась («Microphone stopped»).
- Найдено, не менялось: в окне продолжения после «what time is it» распознано «Google.» и открыт Google (модель, `OpenApp`) — возможно, это и был пропуск «следующий трек».

Черновик 0.94.1 ждёт маркера «redesign: ready for merge 0.94.1».

## T70.14 сделана (2026-12-20, исполнитель)

- Без имени, одним словом в окне продолжения: звук, музыка, «копировать/вставить», действия с ответом, шаги подсказки, прокрутка, яркость, «назад/вперёд» в браузере. Остальное молча отбрасывается и в модель не идёт.
- «Дальше» и «назад» без подсказки в таблицах ничего не значат сами по себе; в окне продолжения они — следующий и предыдущий трек. Если нужно иначе — сказать.
- Для китайского и японского правило одного слова не действует (нет пробелов); фильтр `follow_up` действует.

## T71.3s готово для вида (2026-12-21, исполнитель)

Для ленты «Разговора» (ветка `redesign`, сначала взять `main`), всё по PROTOCOL §9 «IPC M51»:
- `voice_text({ text })` → `{ id }`; ошибки: `invalid_args: …` (пусто или > 500 символов), `busy` (идёт другая просьба или проверка/обучение голоса). Карточка появляется сразу, `source: "text"`.
- `tasks_recent()` → `TaskCard[]` (до 30, новые первыми), событие `task_changed` с одной `TaskCard`. Тип `TaskCard` — в `shared/src/ipc.ts`.
- `task_stop({ id })`: задача помощника по экрану останавливается (в том числе на паузе — карточка становится `cancelled`), обычная просьба отменяется.
- `steps`: пусто у одношаговой просьбы. У цепочки («открой … и включи …») — выполненные `done`, текущий `running`, остальные `pending` (подпись — текст ожидающей фразы); при ошибке текущий `failed`. У задачи помощника по экрану шаги идут после цепочки: `label` — короткая фраза модели («открываю Chrome»), пока модель думает — шаг `running` без подписи.
- Карточка задачи помощника остаётся `working`, пока задача идёт; пауза (мышь/клавиатура) — `paused`, подтверждение — `confirm`. `confirm.physicalOnly: true` для оплаты и пароля: голосовое «да» не принимается, работают кнопка в карточке (`voice_confirm`) и Enter.
- Ключи ответов задачи (`voice.reply.task_*`, `voice.confirm.screen_*`) уже в словарях всех 11 языков.
- Не мой тест: `agent/test/m31_1b.test.tsx` падает после T71.3 (ждёт `sidebar-group-title`, в 4-пунктовом меню групп нет) — поправить в ветке `redesign`.

## M72: предложения по IPC и настройкам (для PROTOCOL / DATA_MODEL, 2026-12-21)

Ленте «Разговор» новых команд сверх T71.3s не нужно. Для переключателя и списка нужны:
- Переключатель «Только покажи» (T72.4): сейчас — только голосом («только покажи» / «можешь нажимать»), состояние в памяти агента, после перезапуска выключено. Предлагаю `screen_show_only(): boolean` и `screen_show_only_set({ on: boolean }): void`, событие `screen_show_only_changed({ on })`; хранить в `config.json` → `voice.showOnly`.
- Список «Не трогать» (T72.5): сейчас зашит в коде (менеджеры паролей, консоли, реестр, сам Aisana; окна с «bank/банк/kaspi/halyk» в заголовке). Предлагаю `voice.dontTouch: string[]` (имена exe в нижнем регистре) в `config.json` и команды `dont_touch(): string[]`, `dont_touch_set({ list: string[] }): void`.

## M72 сделано в коде, ждёт приёмки владельца (2026-12-21, исполнитель)

Всё T72.1–T72.5 в `main` (коммиты `4a81daa4`, `cdda0f1b`); тесты — на записанных деревьях окон, живой экран не трогался. Не сделано или не проверено:
- **Скорость не замерена** (по указанию): пределы 200 мс / 2 с / 1,5 с заложены в устройство (окно читается сразу после шага, «нажми», «прокрути», «напиши», «покажи номера» идут без модели), но цифр на ПК владельца нет. Повторная передача в модель только изменившихся элементов не сделана: сервер держит общую часть запроса в кэше (`cache_prompt`), список целиком.
- **Голое «назад»** по-русски не добавлено: совпадает с «предыдущий трек» (`Ambiguous`). Работает «страница назад», «go back» не добавлено по той же причине в тестах таблиц.
- **Окна без элементов UIA**: кадр экрана в модель (mmproj) написан, но вживую не проверялся; такой щелчок всегда спрашивает «да».
- **«Не трогать»** — зашитый список; настройка — предложение выше. «Пробный прогон» = режим «Только покажи» (подсвечивает первый шаг и останавливается).
- **Подтверждение голосом**: агент не отличает голос владельца от чужого голоса из динамиков; защита — оплата и пароль только нажатием, текст окон модель получает как данные.
- **Приёмка**: 10 типовых задач на ПК владельца, включая «пауза от мыши» и «Esc дважды»; цепочка «открой Chrome и найди …» без слов «сделай за меня» всё ещё режется на две команды.
## T72.6 готово для вида (2026-12-21, исполнитель)
- IPC `assist_get()` → `{ showOnly, blockedApps }`, `assist_set({ showOnly?, blockedApps? })`, событие `assist_changed` (тот же объект) — `shared/src/ipc.ts` (`AssistInfo`), команды в `agent/src-tauri/src/commands.rs`.
- «Только покажи» — только в памяти; голосовое «только покажи / можешь нажимать» меняет то же значение и тоже шлёт `assist_changed`.
- «Не трогать» — `config.json` → `assist.blockedApps`. Нет поля — умолчание: менеджеры паролей, cmd/powershell/pwsh/WindowsTerminal/conhost/mmc, regedit. Пустой список `[]` — выбор владельца (не умолчание). Не больше 50 имён, каждое 1–64 символа без пути, повторы без учёта регистра склеиваются; иначе `invalid_args`, ничего не меняется. `aisana-agent.exe` и `aisana.exe` закрыты всегда, из списка их не убрать. Окна банков — по заголовку, правилом в коде.
- Тесты: `agent/core/tests/t72_6_assist.rs` (проверка, сохранение, перезапуск), `screentask_tests.rs` (список владельца, событие один раз).

## T72.8 готово для вида (2026-12-22, исполнитель)
- `assist_get()` → `{ showOnly, blockedApps, protectedApps: [{ exe, name }] }` (`AssistInfo` в `shared/src/ipc.ts`). `blockedApps` — только добавленное владельцем, по умолчанию `[]`; `protectedApps` — только чтение, `assist_set` их не меняет и молча отбрасывает из присланного списка. Старый конфиг: защищённые имена из `blockedApps` убираются при чтении (файл перепишется при первом сохранении).
- Защищённые зашиты в `screentask::PROTECTED` (менеджеры паролей KeePass, KeePassXC, 1Password, Bitwarden, LastPass, Dashlane, Enpass, NordPass; cmd, powershell, pwsh, WindowsTerminal, conhost, regedit, mmc) — это прежний список по умолчанию целиком, чуть шире списка в DATA_MODEL §4 (там 10 имён). Решение архитектора нужно, только если лишние убирать.
- **Отступление от задачи:** `list_window_apps()` оставлен как был (`string[]`, им пользуется PageApps), понятные имена — новая команда `list_window_apps_named(): { exe, name }[]` (описание из ресурса версии exe, иначе имя файла с заглавной буквы). Для вкладки «Помощник» брать её. PROTOCOL §9 про неё дописать архитектору.
- «Подписи Избранных действий мини-панели» уже на ключах `m32.tray_favs_*` во всех 11 языках; английские названия в списке — это имена начальных действий (T72.9 п. 1).
- Тесты: `agent/core/tests/t72_6_assist.rs` (пустой список по умолчанию, миграция), `screentask_tests.rs` (cmd закрыт всегда), `collectors::focus` (`friendly_name`).
## T72.7 готово для вида (2026-12-22, исполнитель)
- IPC (`shared/src/ipc.ts`): `voice_listen({ mode: "send" | "draft" }) → { id }`, `voice_listen_stop({ id })`, событие `voice_draft { id, text }` (тип `VoiceDraft`). Команда `voice_listen` уже была (кнопка «Повторить» островка, без аргументов) — это та же команда: без `mode` работает как раньше и возвращает `null`, с `mode` — орб поля.
- Пока идёт запись, частичный текст приходит в событии `voice-pill` (это и есть `voice_state` из PROTOCOL: `state: "listening"`, тот же `id`, растущее `heard`). Раз в 250 мс текущая запись (последние 12 с) распознаётся заново, новый текст публикуется сразу; одно распознавание за раз. **Частота ≥ 4/с держится, пока распознавание успевает за 250 мс** (на видеокарте — да; на процессоре с длинной фразой может реже — замеров на ПК владельца нет). Пока речи нет — не спрашиваем (шум даёт выдуманные слова).
- `send` — обычная голосовая просьба (карточка в ленте, быстрый путь и модель). `voice_listen_stop` для `send` — отмена («текст стал обычным»). `draft` — те же микрофон и языки речи, что у слова вызова, но слова только пишутся: ничего не понимается и не выполняется, перевод и «причёсывание» моделью выключены, карточки нет; конец — обычная пауза (ранний конец «целая команда» выключен), `voice_listen_stop` или тишина (тогда `voice_draft` с пустым `text`). Занято другой просьбой — `busy`.
- Тесты: `pipeline::tests` — `the_partial_words_come_at_least_four_times_a_second...`, `a_draft_gives_its_words_and_does_nothing...`, `a_send_is_a_spoken_request_and_stopping_it_gives_it_up`. Вся группа `voice::` — 659 прошли. Живой микрофон не пробовался.
- PROTOCOL §9 упоминает `voice_state`, а в коде событие называется `voice-pill` — архитектору поправить слово при случае.

## redesign: ready for 0.95.0 rebuild (2026-12-22)
- В `redesign` готовы: `0b7da408` (`T71.5: own assistant icon`) и `ee43f462` (`T71.5: assistant composer dock like Talk`). Снимки в `Aisana-devlog\2026-12-22\quiet\v6\`.

## T73.1 server ready (2026-12-24)
- Маркер для Antigravity: **T73.1 server ready**, коммит `79b768b7` на main. MCP-сервер «aisana-screen» (п. 1) и IPC окна готовы: `mcp_info`, `mcp_set`, `mcp_command`, `mcp_reset`, событие `mcp_changed`; карточка — `TaskCard.source: "agent"` и `agent`. Типы — `shared/src/ipc.ts`. Вида нет.
- Проверено вживую на Блокноте: согласие, read_window, screenshot, type_text, click, Esc дважды. Команды приняты установленными claude и codex с временными настройками. Конфиг Antigravity — только по официальному документу, не проверен.
- Архитектору, п. 1: PROTOCOL §11 не называет IPC для ответа на `ask_user`. Сейчас ответ — слова, набранные в «Поговорить» (`voice_text`), пока вопрос открыт; кнопка «Да» отвечает «yes».
- Архитектору, п. 2: окна «Безопасность Windows» (запрос брандмауэра, `pickerhost.exe`) нет в списке всегда защищённых: после согласия агент его читает. Добавить ли системные окна безопасности — решение безопасности, код не менялся.
- Архитектору, п. 3: Enter вне чата (форма входа, диалог), где получателя прочитать нельзя: агент получает `stale`, локальный помощник переспрашивает и не нажимает. Без вопроса Enter только в Проводнике, Excel и Блокноте.
- Архитектору, п. 4: локальный помощник (`Planned::Type`) печатает и тогда, когда фокус не в поле; у агента это запрещено (`not_found`): пробел нажал бы кнопку без вопроса.
- Команда для Codex пишет токен в переменную среды пользователя `AISANA_MCP_TOKEN`; `mcp_reset` и выключение её не удаляют (старый токен уже не действует).

## T73.6 done (2026-12-24)
- Маркер: **T73.6 done**, коммиты `ddf88e98` (нет командной строки через экран) и `dbd65195` (`task_answer`, `AISANA_MCP_TOKEN`) на main. Релиз не собирался.
- Для Antigravity: вопрос агента — `TaskCard.confirm.answer === true`, ответ — `task_answer(id, text)`; минимальное поле — `agent/src/tabs/AgentAnswer.tsx`, его можно переоформить. «Помощник» не показывает карточки без шагов (так было и раньше): вопрос `ask_user` без шагов виден только в «Разговоре».
- Не сделано: проверка «Отправить» в WhatsApp Web и Telegram (чаты не были открыты).
- Архитектору, п. 1: в защищённые добавлено больше, чем в DATA_MODEL §4 (терминалы, запускалки, Total/Double Commander, Диспетчер задач); список — `PROTECTED` в `screentask.rs`. `PickerHost.exe` защищён целиком: «Безопасность Windows» от выбора файла без привязки к языку не отличить.
- Архитектору, п. 2: в адресной строке проходит только полный путь существующей папки или системное имя; имя вложенной папки без пути получает отказ.
- Архитектору, п. 3: переименование локальным помощником без выделенного файла не выходит (F2 некуда, ответ «нет поля ввода»).
- Архитектору, п. 4, не закрыто: задачи и скрипты, набранные и запущенные в редакторе VS Code; просьбы в поле другого ИИ-агента (Enter спрашивается); перевод строки при диктовке в чат отправляет без вопроса (было раньше); терминалы JetBrains и Visual Studio не проверены.
## redesign: ready for 0.96.0 (2026-12-24)
- В `redesign` готово: `fb1a204a` (`T73.6: merge main, task_answer textarea, human agent card labels, genderless copy, Antigravity config path`).
- Проверка Antigravity CLI по https://antigravity.google/docs/mcp/: путь `~/.gemini/config/mcp_config.json`, поля `mcpServers.<name>.serverUrl` и `headers.Authorization` совпадают с тем, что отдаёт `agent/core/src/mcp.rs` (`mcp_command`).
- Снимки: `Aisana-devlog\2026-12-24\smart\v4\`.

## 0.96.0 draft ready (2026-12-24, исполнитель)
- Черновик релиза v0.96.0 (только ПК), не опубликован. Внутри T73.4–T73.7, T73.10, T74.1. Проверки: typecheck, npm test, cargo test -p aisana-core (1449, 0 ошибок), живые фразы 19/20 и 7/7.
- Архитектору, дописать в PROTOCOL: IPC `wallpaper_get`/`wallpaper_fetch`, `GET /wallpapers/{file}`; поле `ask` в `VoiceConfirmMsg` и `voice.confirm`.
- Файлы обоев (`shared/wallpapers/`) надо положить в релиз GitHub с тегом `wallpapers`; до этого скачивание других обоев даёт «нет сети».
- T73.10, что осталось уже задачи: чтение выделенного текста (перевод выделения) и снимок экрана по клавише владельца не идут через допуск к чтению; вопрос за «не просили» есть для открытия программы и ввода адреса сайта, но не для нажатия на ссылку в странице; «Фотографии», Skydive и VectorCraft помощник и агент не открывают (их exe не определяется).
- «stopping did not finish in time» (24.12 13:54): по журналу причину не определить; добавлен лог по частям.

## T73.13 (2026-12-25): пп. 1-8 в коде

- Архитектору, PROTOCOL §9: `assist_set.blockedApps` принимает, кроме имён exe, `shell:AppsFolder\<AUMID>`; `list_window_apps_named` отдаёт такие строки для приложений Store (и для уже добавленных, даже закрытых).
- Ярлык, цель которого не читается (например, ярлык на элемент Панели управления), помощник больше не открывает: «цель неизвестна → отказ».
- Живые проверки и регресс 20 + 5 на финальном коде ещё не сделаны; черновик не пересобран.
- 25.12, 21:08: живая проверка ложной паузы остановлена до первого ввода — на ПК появился чужой ввод, впереди оказался Chrome (владелец вернулся). Ни длинный текст, ни прокрутка, ни нажатия не проверены. Сценарий готов: `Aisana-devlog\2026-12-25\t73-13\mcp-pause.mjs` (`own`, затем `foreign`) с копией из отладочной сборки `f10b1d46` (нужен `npm run dev` в `agent`).
- 25.12: полный прогон на `f10b1d46` зелёный (typecheck по пакетам, `npm test`, `cargo test -p aisana-core`: lib 1228 passed, 15 ignored).
- 25.12, повторный заход: замер после 60 с тишины показал живой ввод (аппаратная мышь: перемещения на сотни пикселей, кнопки и колесо; от программ ничего; впереди Chrome). Это человек, не дрожь и не геймпад. Живые проверки не начинались.
- Дефект по коду: метка ввода `f10b1d46` (`GetLastInputInfo`) меняется от дрожи мыши на 1 пиксель, `CURSOR_SLACK` этого не спасал. Исправлено: `voice/inputwatch.rs` — низкоуровневые перехватчики только пока идёт задача, свой ввод помечен в `dwExtraInfo`, хранится лишь «был чужой ввод», клавиши не читаются; перемещение в пределах `CURSOR_SLACK` не считается. Архитектору: это добавить в ARCHITECTURE (перехватчик клавиатуры).
- Живьём перехватчики ещё не проверены (в том числе, порождает ли наш `SetCursorPos` событие). Сценарии: `Aisana-devlog\2026-12-25\t73-13\mcp-pause.mjs` (`own`, `foreign`, `jitter`), сторож `person.ps1`. Черновик не пересобран.

## T73.13 (2026-12-25, вечер): отвалившийся перехватчик, метка ввода, живые проверки

Коммиты `63597822`, `5c8dbaed`, `08b111ed` и метка медиаклавиш от голоса.

**Код.** Ввод, которого перехватчики не видели (по `GetLastInputInfo`, допуск 50 мс и ожидание опоздавшего 100 мс), считается чужим. `VK_MEDIA_STOP` и медиаклавиши по голосовой фразе несут метку. Курсор двигается помеченным `SendInput`, `SetCursorPos` только если точка не совпала. Нажатие человека во время нашей печати или щелчка больше не проглатывается. Найдено живьём: длинный текст внешнего агента обрывался после 40 знаков (T73.6, есть и в черновике от 24.12) - исправлено.

**Живые проверки.** Ложная пауза: длинный текст, пять клавиш, пять щелчков, прокрутка, остановка музыки, дрожь мыши, задача локального помощника - по 5 из 5 без паузы. Чужой ввод без метки: клавиша 5/5, мышь 5/5, задача помощника 5/5; со снятыми перехватчиками 5/5 (тест крейта `--ignored`, не в собранной программе). Курсор: 4000 точек, 0 мимо (2560x1440, 125 %). Калькулятор, Фотографии, Параметры, "Продолжить" своей карточки, скачивание обоев - прошли. Обновление поверх 0.95.0 на тестовой копии - прошло (настройки и обои сохранены). Регресс: 20 фраз 20/20; "открой папку/файл" 4/7 (см. ниже).

**"Открой папку" 4/7.** Три папки открываются, ответ верный, но новое окно Проводника остаётся позади: `bring_up` находит его сразу, `SetForegroundWindow` отвечает отказом. Черновик от 24.12 в тех же условиях даёт те же 4/7 с теми же тремя папками, без перехватчиков - тоже отказ. В 00:12 черновик 24.12 давал 7/7, финальный код в эти минуты 4/7 (два прогона); что изменилось в Windows между прогонами, не установлено.

**Без метки (действия человека, не менялись):** Ctrl+C/V по голосовой просьбе, голосовые сочетания клавиш, кнопки телефона, Alt библиотеки окон при открытии окна Aisana.

**Не проверено:** монитор с отрицательными координатами и масштаб 150 % (есть один монитор; координаты физические, математика покрыта тестом); окно администратора впереди.

**Архитектору:**
- "напиши в этом окне ..." помощник понимает как просьбу о папке Проводника и отвечает "сначала откройте папку".
- "сделай за меня: открой Параметры", когда впереди окно самой Aisana: модель открыла не ту программу и закончила "этого уже нет на экране". Обычное "открой параметры" работает.
- Открытая голосом папка может остаться позади окна: Windows не даёт вывести её вперёд процессу без недавнего ввода. Нужно ли что-то делать (например, нажимать Alt перед переключением, как это делают сценарии проверки) - решение за архитектором.

## 0.96.0 draft 2 ready (2026-12-26, исполнитель)
- Черновик v0.96.0 (только ПК) пересобран из `070f7571`, файлы заменены, не опубликован.
- typecheck по пакетам, `npm test`, `cargo test -p aisana-core` - без падений. Пункты 1 и 2 живых проверок пройдены, регресс 20/20; "открой папку/файл" 4/7 (см. выше, не регрессия).

## T73.14 done (2026-12-26, исполнитель)
- Код `571bada3`. Живые проверки этой задачи перенесены в общий заход по T73.15/T73.16.
- Гипотеза «после 200 с простоя запрет снимается» чтением не подтверждена: в реестре `ForegroundLockTimeout` = 200000, а `SystemParametersInfo` отдаёт 2147483647. Настройка не менялась, на поведении не проверялась.

## T73.15 code ready (2026-12-26, исполнитель)
Коммиты: `0792b8c9` (А), `ed6f6771` (Б), `a1105c97` (В), `eb3eda70` (открыть запущенную программу и «переключись на» - через `front.rs`). Тесты - `t7315_*`; прогнаны тесты затронутых модулей, полный прогон будет на финальном коде.

А, по пунктам отчёта Codex:
1. Поиск в Проводнике сверяет метку ввода перед каждым своим действием; метка после открытия программы не берётся заново; «Стоп» проверяется перед Delete и перед повторным запуском.
2. Общего слота для номера карточки больше нет: `claim_paused` берёт задачу прямо в обработчике. Голосовое «продолжай» - отдельно, последняя пауза.
3. За ярлыком на программу Store сверяются и exe, и AUMID. Запуск в Проводнике без известного файла - отказ.
4. Нет идентификатора файла или поля - два «неизвестных» не равны: нажатие или ввод спрашиваются заново.
5. Наблюдение за вводом и занятость экрана снимаются объектом с `Drop`. Пропущенное событие сверяется перед каждым нашим вводом (`before_ours`).

**Решения сверх задачи, архитектору:**
- Изменено старое ожидание T73.6: «не понять, что откроется» раньше спрашивали, теперь отказ (так в T73.15 п. 3).
- WhatsApp: кроме четырёх условий задачи, между окном содержимого и передним процессом в цепочке родителей допускаются только `msedgewebview2.exe`. Без этого окно Проводника (предок почти всех программ) пропускало бы чужой WebView2.
- Повторное чтение «меньше трёх элементов» действует для любого окна, не только WebView2: у пустых окон (игры, картинка) чтение дольше на 0,8 с.

## T73.16 code ready (2026-12-26, исполнитель)
Коммиты: `673dd4fe` и `768211a9`. Выключатель один: `chats::ON` в `agent/core/src/voice/chats.rs`. Разбор настоящей моделью (Qwen3.5-4B): первый набор 8/10, после правки запроса к модели на двух прежних наборах - новый набор из 10 фраз, которых нет ни в коде, ни в подсказке модели: 9/10. Единственный промах безопасный: модель изменила окончание в тексте, текст отброшен, будет вопрос «Что написать?».

**Предложения и отличия от задачи, архитектору:**
- PROTOCOL не менялся. Имена на «Кому?» стоят строкой в ответе, а не кнопками. Предложение: необязательное поле `confirm.options: string[]` для кнопок с именами.
- «Отправить?» пишет «{имя из шапки} · {программа}», а не «Отправить Асету?»: имя не склоняется кодом.
- Черновик в поле - сообщение «не трогала», а не вопрос да/нет.
- Поиск чата используется всегда, когда у программы есть поле поиска, даже если чат виден в списке.
- Telegram: на снятом дереве нет полей ввода и шапки чата (открыт был канал). Поиск и ввод в Telegram вживую не проверены; если поля не видны, ответ - «не получилось», ничего не пишется.

## T73.18 code ready (2026-12-26, исполнитель)
Коммит кода: `7b7b932d`. Один `Permit` (`agent/core/src/voice/permit.rs`): без него не собирается ни один метод `Screen`, который печатает, нажимает или открывает; сверка внутри метода, последним шагом. Согласие берётся в начале просьбы (новая просьба, «да», «продолжить») и не переснимается. Прежние разрозненные проверки убраны (остались только те, что прерывают долгое ожидание).

Главный тест `screentask_gate_tests.rs`: 24 вида дел, с перехватчиками и без; помеха (мышь, Стоп, другое окно впереди, другое содержимое окна, подменённый файл) ставится в каждой точке обращения к экрану. На старом коде: 150 нарушенных сочетаний, все четыре находки Codex пойманы. На новом: 8752 захода, 0 нарушений. Проверка самой сверки: если убрать из неё мышь, файл, содержимое или Стоп, тест падает (37, 1, 23, 37 сочетаний).
Время сверки на настоящих окнах (500 раз, `t7318_live_...`): медиана 57 мкс, p99 184 мкс, худшая 252 мкс (цель 5 мс). Один разбор окна в начале чтения: 0,8 мс.

**Что изменилось в поведении (везде выбран осторожный вариант), архитектору:**
- Окно выводится вперёд только по свежей просьбе (60 с, без нажатий после неё), иначе мигает и остаётся сзади. Нажатие «Запуск»/«Сайт» на телефоне и кнопка «Проверить» считаются просьбой. Вызов действия по HTTP API окно вперёд больше не выводит.
- Агент после ввода человека получает `paused` и читает окно заново: пережидать и продолжать молча он не стал.
- После «да» любое движение мыши или отпускание клавиши - пауза.
- Свой островок над элементом - отказ.
- Без перехватчиков ввода многошаговые дела (чат, цикл модели, поиск в папке, «здесь») не начинаются; `type_text` агента длиннее 40 знаков - отказ.
- Новый ответ `voice.reply.person_busy` («Мышь у тебя, ничего не нажала») для одиночной команды.

**Вне Permit (одиночные команды по слову, не части `Screen`):** клавиши кнопок и голоса (`actions/windows.rs`), «play», остановка музыки, своя рамка снимка, закрытие и перемещение окон в `winops`. С T73.23 вставка «напечатай/вставь» и диктовка сверяют окно: перед каждым знаком, новой строкой и Ctrl+V впереди должно быть окно, выбранное для текста (`voice/stay.rs`); мышь и другое поле того же окна не сверяются.

**Не проверено вживую:** ни одно дело на настоящем экране после этой правки (живые проверки - после Codex).

## 0.96.0 draft 3: не собран (2026-12-26, исполнитель, ночь)
**Причина:** вердикта Codex по `7b7b932d` (файл `codex-verdict-1.txt`) за 4 часа не было. Черновик на GitHub остался вторым, без T73.15-T73.18: не публиковать. Маркера «draft 3 ready» нет.

**Codex не видел (после `7b7b932d`):**
- `486dd04c` новая плашка и `5b5a5f0f` T73.17 (карточка паузы, ответ под курсором);
- `9032a5e3` открытая папка снова выходит вперёд. Вживую после ввода 5 из 7 фраз оставляли окно сзади: Проводник, открывая папку, сам сдвигает время последнего ввода, и сверка внутри `front::bring` принимала это за человека. Для вывода **своего** окна вперёд сверка теперь без метки ввода (`Permit::check_switch`); нажатия клавиш и кнопок по-прежнему отменяют, для печати, нажатий и открытия всё как было. После правки 14 из 14.

**Замечено, не исправлено:** правило «время ввода впереди перехватчиков = человек» не менялось, поэтому многошаговое дело может встать на паузу сразу после открытия окна папки (ложная пауза в осторожную сторону). Не проверено.

**WhatsApp и чаты вживую:** окно читается (376 элементов, чтение продукта 54 элемента за 277 мс; показано без фокуса и свернуто обратно). Открыт был чужой чат, чата с собой в видимом списке нет: фокус пометил бы сообщения прочитанными, поэтому «нажми отправить» в WhatsApp и проверка чатов **пропущены**. `chats::ON` оставлен включённым (проверка пропущена, а не провалена).

## T73.20: границы одного согласия на фразу (2026-12-26, исполнитель)
Выбран осторожный вариант везде, где задача не сказала иначе:
- Команда, про которую неизвестно, какое окно она откроет (ссылка без известного браузера, папка, клавиши, терминал), ждёт, что впереди встанет любое другое окно.
- Сохранённая кнопка, которая внутри фразы запускает программу, не ждётся: следующий шаг идёт в то окно, что впереди после обычной паузы.
- Без хуков ввода (не установились) фраза останавливается после первого набора.
- «Новый пустой Блокнот» Aisana гарантировать не может: Блокнот Windows 11 открывает сохранённые вкладки. Живая проверка «открой блокнот и напечатай привет» заменена своим окном (у владельца в Блокноте сохранённые вкладки); с настоящим Блокнотом - MANUAL_CHECKS 0.96.0 п.7. Решение, нужно ли открывать новую вкладку, за архитектором.

## 0.96.0 draft 3 ready (2026-12-26, исполнитель)
Собран из `8500efcf` (T73.20), цель черновика - `7fc1611b` (сверху только docs). Не опубликован: https://github.com/madiseit/aisana/releases/tag/untagged-12dcc0f43066553ab646
- SHA-256: Aisana-Setup-0.96.0.exe `37f110d44ba90a2c8f5dabd948b22ae933dd7dffe013e1f50b71e456da19451b`, Aisana-0.96.0-nsis.exe `cf2b74ca25d5b051a1fa7819f3d55a03d4c4eaa031c542de37e8f65914cfd68a`; скачанные файлы совпали.
- Обновление поверх 0.95.0 на тестовой копии: стартует, настройки и обои на месте, 2 прогона из 3. В первом прогоне через 6 с после старта 0.96.0 умер процесс WebView2, Aisana перезапустилась сама; два повтора на новых папках без этого. Причина не найдена.
- Живые проверки T73.19 и T73.20 на момент сборки не прошли: компьютер был занят. Порядок изменён (сборка раньше проверок), код тот же.

## WebView2 при первом обновлении поверх 0.95.0 (2026-12-26, исполнитель)
Дамп тестовой копии `D:\aisana-test\t7320v\webview2\EBWebView\Crashpad` (13:06:04): процесс-браузер `msedgewebview2.exe` 159.0.4402.78, `0xc0000005` в `RTSSHooks64.dll` - накладка RivaTuner Statistics Server (RTSS запущен на этом ПК), она внедряется в чужие процессы. Код Aisana ни при чём; Aisana перезапустилась сама, настройки на месте. Три повтора обновления на новых папках прошли без дампов (всего 5 из 6).
Сборка черновика 4 (f51485de, 16:11): повторилось, тот же `RTSSHooks64.dll + 0x1490AF`, через 5 с после первого запуска новой версии; Aisana запустилась заново сама (`webview process failed: kind=0`), настройки на месте. Следующие два обновления прошли. Всего 2 сбоя из 9 обновлений, оба в коде RTSS. Проверить без RTSS не смог: чужую программу не закрываю.
Что может сделать владелец: в RTSS добавить `msedgewebview2.exe` с уровнем обнаружения «None». Встречается ли это у установленной Aisana, не проверял.

## T73.21: где фраза из двух команд останавливается или не защищена (2026-12-26, исполнитель)
- Режим с двумя и более программами, Часы, Фото, Календарь, клавиши, терминал, скрипт: следующий «напечатай» или «нажми» не делается (`task_window_changed`).
- Кнопка-запуск ждёт окно своего exe, название кнопки в заголовке не считается: запуск через посредника (`Update.exe`) остановит фразу.
- «Закрой окно / программу» и «нажми» по имени окном не считаются открытием: следующий шаг идёт в то окно, что впереди после паузы, как раньше. Решение за архитектором.

## T76.3: приёмка и правила расходятся (2026-12-29, исполнитель)
В приёмке сказано: прежние строки таблиц остаются зелёными, кроме «в 3:00». Сами правила пункта меняют ещё несколько: голые 5 и 6 с названным днём или серией теперь не ставятся молча на утро, а спрашивают «утра или вечера?» (6 строк), «после обеда» больше не остаётся в тексте напоминания (1 строка). Сделано по правилам, строки в `timetable_tests.rs` обновлены. Решение за архитектором, если имелось в виду другое.
Сделано сверх текста задачи, чтобы примеры из него разбирались: «в 6 зарядка» и английское «every Monday at 5» читаются правилами (раньше уходили модели). «Через день» без числа оставлено модели: это может значить «раз в два дня».

## T76.5 п. 1: пустой список устройств считается «неизвестно» (2026-12-29, исполнитель)
`audio::outputs()` отдаёт пустой список и при сбое, и когда устройств нет. Чтобы уложиться в один файл, пустой список считается «неизвестно». Следствие: на ПК, где гарнитура - единственный звуковой выход (ни динамиков, ни разъёмов на плате, ни монитора со звуком), её отключение не замечается, и повторное подключение расписание не запустит. Такого ПК у нас нет. Если это важно, нужно, чтобы `audio.rs` отличал сбой от пустого списка (второй файл).

## T76.5 п. 3 не сделан: нужно два файла логики (2026-12-29, исполнитель)
По правилу задачи пункт с двумя файлами логики уходит сюда. Нужно: 1) `voice/host/schedules.rs`, шаг `Step::Mode`: искать режим только по точному имени (сейчас `modes::find` берёт похожий, сходство от 0.6), а если его нет, пропускать шаг и идти дальше; 2) `agent/src/tabs/SchedulesTab.tsx`: по аналогии с `findMissingAppStep` показывать в карточке «режим удалён» (плюс строка в 11 словарях).
Пока не сделано: после удаления режима расписание может молча запустить другой, с похожим названием, и открыть его программы. Обе правки маленькие; могу сделать обе, если разрешить два файла.

**Решение архитектора (2026-12-29) по трём записям выше.** T76.3: сделано верно, строки таблицы обновлены правильно. T76.5 п. 1: оставить как есть. T76.5 п. 3: два файла разрешены, делать (TASKS.md, M76).

## T77.1: слово «стоп» в части языков есть только в списке конца разговора (2026-12-30, исполнитель)
Сделано по тексту задачи: останавливает идущую задачу фраза, в которой есть хотя бы одно слово из списка остановки (`guide_controls.stop`). В es, pt, de, hi, ja, kk, fr, zh, ar часть обычных слов («para», «stop», «pare», «रुको», «स्टॉप», «ストップ», «やめて», «arrête», «停», «قف», «стоп» в kk) есть только в `end_words`: во время задачи они по-прежнему заканчивают разговор, а задачу не останавливают. В ru и en такого нет. Решить: добавить эти слова в отдельный список остановки по языкам или оставить.

## T77.3: что значит «не дальше года» (2026-12-30, исполнитель)
Раньше предел был ровно 365 дней с этой минуты. Тогда «через год в 9», сказанное в 8 утра, и любое «через год» через 29 февраля получали бы отказ, а задача требует эту дату и время. Сделано: напоминание на дату ставится на любое время той же даты следующего года (для минут и дней недели предел прежний). Граница в тесте `assistant.rs` передвинута с 25.11.2027 14:31 на 26.11.2027 00:00. Если в DATA_MODEL предел описан как 365 дней, это долг документа.
Ещё: «по понедельникам и средам» хранится как два обычных еженедельных напоминания (формат файла не менялся); отмена удаляет их по одному.

**Решения архитектора 2026-12-30.** T77.1: слова добавить в `guide_controls.stop`, см. T77.7. T77.3: предел «то же число следующего года, любое время» принят; два еженедельных напоминания для «по понедельникам и средам» приняты.

## T77.5: действие, которое стоит шагом в цепочке, по-прежнему нельзя удалить (2026-12-30, исполнитель)
Ссылки кнопок и жестов на удалённое действие стали предупреждением, как велит задача. Шаги цепочек в задаче не названы: при загрузке и восстановлении такой шаг — тоже предупреждение, но удалить действие, которое сейчас используется цепочкой, окно не даёт, как и раньше (иначе цепочка молча перестала бы работать: подтверждение удаления считает только кнопки). Если нужно разрешить и это, скажите.

## T77.6: что добавилось сверх документов (2026-12-30, исполнитель)
Новая команда окна `take_file_notices(): string[]` (имена файлов, отложенных как `.broken`; повторный вызов вернёт пусто) — в PROTOCOL §IPC её нет. Список ждёт показа в `broken-notices.txt` в папке настроек. Объединение после занятого файла идёт «тремя сторонами»: то, что изменилось с момента неудачного чтения, накладывается на содержимое файла; записи списков сопоставляются по `id` или `name`. Голосовые настройки (`voice.json`) отдельным тестом на занятый файл не покрыты: читаются и пишутся тем же кодом.

## T77.7: что решено при исполнении (2026-12-30, исполнитель)
- «Без идущей задачи смысл этих слов не меняется»: добавленные слова записаны ещё и в новый список `task_only` в `shared/voice/<язык>.json`; без задачи на них не действует правило «стоп поверх ответа» (T29.8).
- «Не, стоп» останавливает только с паузой на письме (запятая, точка): без неё это «не стоп», и задача идёт, как велит п. 2. Так же «नहीं रुको» без запятой не останавливает, а «नहीं, रुको» останавливает.
- В `negations` китайского добавлены «不要» и «不用» (иначе «不要停止» остановило бы), в `no` английского — «no need».

## 0.98.1: гид по экрану голосом не остановить (2026-12-30, исполнитель)
Живая проверка на тестовой копии нашла: пока идёт гид («покажи как …») или запись рецепта («запомни как …»), запрос держит состояние `Executing`. Набранное «Айсана, стоп» получало `busy` (так было и в 0.98.0); исправлено: набранные «стоп», «дальше», «назад», «готово» теперь идут прямо в гид.
Не сделано: голосом гид так же не остановить — горячая клавиша и слово вызова в состоянии `Executing` ничего не делают; работают только кнопки на карточке гида (и Esc, который закрывает плашку, но сам гид не останавливает). Задачи «сделай за меня» это не касается: они идут в фоне, и «стоп» их слышит. Нужно решение: разрешать ли начинать новый запрос голосом, пока идёт гид (это правка машины состояний). Правило T27.5 «во время гида слова дальше/назад/стоп — его управление» сейчас голосом недостижимо.

## T78.3: модель по требованию не проходит порог по скорости, правка не оставлена (2026-12-31, исполнитель)
Замер `voice_stages` на этом ПК (Qwen3.5-4B, модель выгружена перед каждой фразой, 3 вопроса × 3 прохода, время от конца речи до начала выполнения):
| | понимание | всего |
|---|---|---|
| как сейчас (модель грузится с первого звука речи) | 2,1 с | 5,1–5,4 с |
| модель грузится, только когда фраза идёт в модель | 4,5–5,0 с | 7,6–8,1 с |

Первый ответ медленнее на 2,7 с при пороге 1,5 с, поэтому по п. 3 задачи поведение не менялось.
Память процессов голоса после ответа модели (рабочий набор / выделено): `llama-server` 3425 / 4057 МБ, `whisper-server` 471 / 1374 МБ, сам процесс с первой ступенью распознавания 246 / 234 МБ. Цель «команды без модели ≤ 600 МБ на всё» без выгрузки второй ступени (whisper) не достигается и при ленивой модели. Память приложения и его окон на тестовой копии после этого не мерялась: правки нет.
Что можно решить: (а) оставить как есть; (б) принять +2,7 с первого ответа ради памяти; (в) настройкой «беречь память» — грузить по требованию только у тех, кто её включил. Для замера в примере `voice_stages` есть `AISANA_STAGES_LAZY=1`.

**Решения архитектора 2026-12-30 (утро).** T77.5: действие, занятое шагом цепочки, удалять по-прежнему нельзя — принято. T77.6: `take_file_notices` внесена в PROTOCOL; соединение «тремя сторонами» принято. T77.7: `task_only`, «не, стоп» с паузой, добавленные отрицания — принято. Гид голосом → T78.10. T78.3: вариант (а), поведение не меняем, настройки «беречь память» нет.

## T78.6a, T78.9, T78.10: что решено при исполнении (2026-12-30, исполнитель)
**Таймер на острове (T78.6a).**
- `set` пропускается, если в этот момент остров был занят чем угодно; `last` показывается, если занятое закончилось внутри последних 10 с.
- `done` ждёт конца вопроса или ответа, но только пока таймер есть в списке (60 с по PROTOCOL). Вопрос висит дольше минуты — конец таймера на острове не покажется, остаётся обычное сообщение.
- Кнопка закрытия закрывает остров сразу, даже под мышью. Поверх полноэкранных программ остров для таймера открывается так же.
- Пока не слит T78.6b, на `main` раскрытый остров таймера пустой: `mode: expanded` приходит без `voice`, а вида ещё нет.

**Подсказка голосом (T78.10).**
- Пока Aisana слушает, отвечает и ждёт продолжения, карточка и подсветка подсказки убраны; потом возвращаются на тот же шаг. Если кнопка шага к этому времени пропала из окна, карточка возвращается без подсветки.
- Esc закрывает сначала то, что поверх подсказки (ответ, вопрос, слушание); второй Esc останавливает саму подсказку. Пока идёт задача «сделай за меня», Esc принадлежит задаче.
- Запись «запомни как» принимает только «готово» и «стоп». На любую другую просьбу Aisana отвечает, что сначала нужно закончить запись: иначе в рецепт попали бы чужие щелчки. «Запомни как» во время подсказки отвечает, что подсказка уже идёт.
- Подключённому агенту (MCP) во время подсказки по-прежнему отказ; задача «сделай за меня» подсказку заменяет.

**Резервная копия (T78.9).**
- Вопрос — та же карточка восстановления: «Заменить то, что сейчас на этом ПК, данными из копии?», числа из копии и нынешние, «Применить» или «Отмена». Отдельного выбора «кнопки вернуть, а напоминания оставить» нет. Нужен ли он — решение архитектора.
- Прошедшее не звонит: разовое напоминание с прошедшим временем возвращается как выполненное, повторяющееся — со следующей датой, прошедшие будильники и таймеры пропускаются. Если в копии живых будильников (таймеров) не осталось, нынешние не трогаются. Пустые напоминания, списки, расписания или память в копии заменяют нынешние: число 0 видно в вопросе.
- «Другой ПК» узнаётся по хешу номера установки Windows (`manifest.json`, поле `pc`, 16 знаков; сам номер по нему не восстановить). Копия 0.98 и старше этого поля не имеет, но и расписаний в ней нет.
- В расписании новое поле `check` (файл и `Automation`): восстановлено с другого ПК, выключено; снимается сохранением или включением. В `BackupPreview` новое поле `data`.
- Файл, занятый другой программой в момент сохранения, теперь останавливает сохранение с ошибкой: раньше `voice.json`, `modes.json` и `dictation.json` молча выпадали из копии.
- Формат остался версии 1: копию 0.99 откроет и 0.98, но новые данные она не увидит.

**Живая проверка M78 (тестовая копия, набранный текст, без звука).** Прошло всё из задачи, но сначала нашлись три ошибки, они исправлены в f1275440:
- Esc не слушался никто, если голос не установлен или выключен: поток горячих клавиш создавался только вместе с сочетанием голоса. Так же не работал Esc и для обычной набранной просьбы. Теперь поток есть всегда.
- «Сколько осталось» не понималось: фраза считалась вопросом о мире, а над открытой папкой Проводника уходила в поиск файлов.
- В отладочной сборке набранная просьба переполняла стек потока окон (1 МБ). `voice_text`, `task_answer` и `voice_choose` теперь `async`. В сборке 0.98.1 запас есть: она работает и с 384 КБ, падает с 256 КБ. Для 0.98.1 это не блокирующее.

**Наложение RivaTuner (RTSS) роняет страницу окна.** На этом ПК запущен RTSS, и в нескольких запусках копии процесс WebView2 падал внутри `RTSSHooks64.dll` (0xc0000005; разобраны три дампа, все три внутри этого модуля). `--disable-gpu` не помог. Программа при этом не закрывается. Код Aisana в падении не участвует, но у людей с RTSS окно может закрыться само. Проверить с RTSS на 0.98.1 и решить, нужна ли подсказка в FAQ, — вопрос архитектору.

**Для вида (второй агент):** строка «Резервная копия» стала длинной, пять–шесть строк рядом с кнопками, просится короче или под кнопки. В приветствии нового профиля при окне 1212 px видна горизонтальная полоса прокрутки (шаги 1 и 2); было ли это до 0.99, не проверялось.

**Долг документов:** DATA_MODEL — состав `.aisana`, `pc`, `automations.json` → `check`; PROTOCOL — `BackupPreview.data`, `Automation.check`, `GuideStepEvent.recording`.

**CI `visual` на слиянии b9fc8e7d:** 219 из 227 снимков совпали. Восемь `editor-*` расходятся на 1,0–1,7 %: на эталонах старое английское предупреждение о кнопке, а T77.4 перевёл его. Код верный. С T78.9 к ним добавились два `m32-tray-favs-*` (1,0 и 1,4 %): в строке «Резервная копия» больше слов, это ожидаемо, эталоны нужно перерисовать. Новые эталоны `editor-*` уже в `visual-099` (b961416e), вместе с T78.6b; эту часть ветки я не сливал.

**Решения архитектора 2026-12-30 (день).** T78.6a, T78.10, T78.9 приняты, включая второй Esc для подсказки и формат версии 1. Выбора частей при восстановлении не будет: перед заменой есть вопрос с числами и страховочная копия. RivaTuner → T78.11, для 0.98.1 не блокирует. Черновик 0.98.1 № 1 не выпускается, см. T77.8–T77.10. Долг документов по T78.9 закрыт для `Automation.check`; тип `BackupPreview.data` и поле `GuideStepEvent.recording` описаны комментариями в `shared/src`, это считается достаточным.

## 0.99.0: T78.14a, T78.11, T78.12 (исполнитель, 2026-12-30)

**Старая ошибка, найденная на T78.11, — решить, берём ли в 0.98.1.** Команда `tray_open_settings` (шестерёнка мини-панели трея) была синхронной и строила окно прямо в обработчике сообщения страницы: окно настроек оставалось белым, а поток окон зависал. Так же ведёт себя release-сборка 0.98.1 из черновика 2 (проверено на тестовой копии тем же вызовом со страницы островка; из самой мини-панели не щёлкал). Исправлено отдельным коммитом 7818cc73, его можно перенести в `fix-0981` одним cherry-pick.

**T78.14a, решения по ходу.**
- После скачивания умных ответов лучшая модель распознавания умного режима (не ru/kk) сама не качается: её предлагает прежняя строка обновления распознавания.
- Ошибка скачивания умных ответов показывается в `VoiceStatus.error`, состояние голоса не меняется.
- Выбор режима команд во время скачивания ставит скачивание на паузу.
- Программа модели (`llama-runtime`) перешла из части «распознавание» в часть «умные ответы».
- На чистом ПК, где ничего не скачано, в статусе остаётся выбранный режим (ai).
- Смена лёгкой или расширенной модели в умном режиме: пока новая качается, работают команды.
- Пока T78.14b не слит, окно на отказ `not_downloaded` покажет это слово как есть.
- Только в отладочной сборке и только с `AISANA_CONFIG_DIR`: `AISANA_AI_MANIFEST` подменяет список файлов на локальный (для проверки без гигабайтов; пригодится и для снимков T78.14b).

**T78.12, решения по ходу.**
- Вопрос задаётся для разовых напоминаний. Повтор без часа («напоминай по пятницам …») идёт, как раньше.
- «Через месяц в пятницу»: первая пятница в эту дату или после неё (если дата сама пятница, берётся она).
- Как раньше, модели оставлены: число после «в», которое может быть часом или счётом («в пятницу в 9 отчёт»), календарная дата («5 декабря»), вопрос («что у меня завтра»), «через пару часов».
- «Завтра вечером» без часа тоже спрашивает; ответ «в 7» тогда значит 19:00. Ответ одним словом: «утром» 9:00, «в обед» 13:00, «вечером» 19:00.
- Кнопки всегда три, и на сегодня тоже: прошедшее время не ставится, вопрос повторяется один раз.
- Другие языки не трогались: дни в них правилами не разбираются.
- Новая строка `sched.say_no_reminder_time` (11 словарей).
- Замечено, не менялось: «через полторы недели» отвечает, что так далеко поставить нельзя.

**Решения архитектора 2026-12-30 (после части 2).** Белое окно из мини-панели берём в 0.98.1 (T77.11, черновик 3): правка в одну строку, другого синхронного места, где строится окно, в `fix-0981` нет. T78.11, T78.12, T78.14a и решения по ходу приняты, в том числе «вечером» = 19:00 и вопрос о времени вместо модели. «Через полторы недели» → T78.15. Настоящее скачивание умных ответов проверяется один раз на тестовой копии перед черновиком 0.99.0.

**T78.15, решения по ходу (2026-12-30).** «Через полторы минуты» = 2 минуты: напоминание не срабатывает раньше срока (решение архитектора, первый вариант был 1 минута). «Через час с половиной» и «через 2 часа с половиной» раньше читались без половины, теперь 90 и 150 минут. Таймер «на полторы минуты» — 90 секунд на всех языках. «Через полтора дня в 9» (и задержка, и час) оставлено модели: вместе они не складываются.

**RivaTuner: что падает (разбор четырёх дампов 30.12, 13:52–13:55; решения нет, код не менялся).**
- Падает общий процесс WebView2 (`msedgewebview2.exe` 159.0.4402.78, тип `browser`), не сама Aisana и не страница одного окна. Все четыре: `0xc0000005` в `RTSSHooks64.dll + 0x1490af`, через 3–4 с после старта этого процесса. Это тестовая копия исполнителя (`live0981`, живые проверки до сборки черновика 3), не установленная Aisana и не копия проверяющего: у него за 20 с лишним запусков с RivaTuner вылетов не было.
- Aisana при этом жива, но без общего процесса пусты все её окна, поэтому `watch_browser` → `tray::recover` запускает заново всю программу. По журналу копии это четыре отдельных запуска: в каждом первый старт упал, перезапуск прошёл (остановка 51–207 мс), второго падения подряд не было.
- Установленная Aisana: в журнале 7 таких перезапусков с 29.11 по 18.12, после 18.12 ни одного. Дампов от них нет, поэтому причина (RivaTuner или другое) не доказана.
- Остаётся: всё, что в файлах (кнопки, напоминания, списки, расписания, будильники, таймеры, память); приглушённая громкость возвращается при выходе. Правка «Пульта» пишется через 0,6 с, пропасть могут только последние полсекунды.
- Теряется: идущая задача на экране, подсказка по шагам и запись рецепта, вопрос с кнопками, текущая диктовка, нить разговора, несохранённое расписание в редакторе. Скачивание останавливается, скачанное остаётся, продолжать надо кнопкой. Телефон переподключается. При автозапуске (`--minimized`) открытое окно настроек само не возвращается. Это по коду, живьём не проверялось.
- Слабое место: если общий процесс упадёт снова раньше чем через 5 минут после перезапуска, Aisana больше не перезапускается (`may_recover`), окна остаются пустыми, а об этом сказано только в журнале.
- Предлагаемая мера, по порядку: 1) на втором падении показать уведомление Windows «Окна Aisana закрыла другая программа» и, если запущен RTSS, совет поставить для `msedgewebview2.exe` уровень «None»; плюс строка в FAQ; 2) позже, отдельной задачей: пересоздавать только окна, не перезапуская программу, тогда задача, подсказка и скачивание не прервутся. Ждёт решения архитектора.

**Решения архитектора 2026-12-30 (вечер).** 0.98.1 отдельно не выходит (слово владельца): её исправления и T77.12–T77.14 входят в 0.99.0. RivaTuner: предложение 1 принято (T78.16, после 0.99.0), предложение 2 (пересоздавать только окна, не всю программу) — в DEFERRED. «Через полторы минуты» = 2 минуты принято.

**Вердикт по 0.98.1, черновик 3 (30.12): «Пока нельзя».** Обе причины есть и в main, то есть попали бы и в 0.99.0: 1) `names_a_day` в `timephrase.rs` ищет «завтра», «через», месяц во всей фразе, и повтор «по будням» становится разовым; 2) `updateDisplay` в `SettingsTab.tsx` пишет поверх раскладки весь вид, запомненный страницей, а не одно изменённое поле. Черновик 0.99.0 не собирался, код этих мест не менялся. Решение: T77.12 и T77.13.

## 2026-12-31 · T78.20, п. 5: падения WebView2 — разобраны все дампы тестовых копий (исполнитель)

Новых запусков не было: читались готовые дампы и журналы в `D:\aisana-test`.

- 32 дампа с 29.11 по 31.12, в том числе от сборки 0.99.0 (30.12 22:59) и пробы умного режима (31.12 00:26–00:36). Во всех `0xc0000005` внутри `RTSSHooks64.dll` (RivaTuner Statistics Server): 29 раз по смещению `+0x1490af`, 3 раза по `+0x3b1d0` и `+0x3a7fd`. Другого модуля с падением нет ни в одном.
- Общее по журналам: строка `webview process failed: kind=0` (умер процесс-браузер WebView2) появляется через 4–36 с после запуска копии, обычно сразу после первого кадра окна настроек. У копии, проработавшей дольше, падений не найдено.
- Кода Aisana в месте падения нет, изменять в нём нечего. `--disable-gpu` пробовали раньше, не помогает. Исключить `msedgewebview2.exe` из накладки можно только в самом RTSS (уровень обнаружения «None»).
- Что остаётся нашим: уведомление при втором падении подряд и строка в FAQ (T78.16).

## 2026-12-31 · T78.16: что работает, когда окна закрылись (исполнитель)

- Из кода, вживую не проверялось: сервер телефона и выполнение голосовых команд живут в Rust и от окон не зависят. Но ответы вслух читает окно острова (`voice_speak_reply` вызывает `IslandApp.tsx`), так что в этом состоянии ответ на вопрос не виден и не слышен. Поэтому, как велит задача, фразы «Голос и кнопки на телефоне работают» в уведомлении нет.
- «Щелчок открывает окно заново» сделано как перезапуск всей программы с открытием окна настроек: способа поднять WebView2 внутри того же запуска сейчас нет (пересоздание только окон — в DEFERRED). Незаконченное скачивание после этого продолжают кнопкой.
- Уведомление идёт от имени установленной копии (идентификатор на ярлыке). Копия без ярлыка (тестовая, из папки сборки) его не покажет.

## 2026-12-31 · T78.20, T79.1: чего нет в документах (исполнитель)

- `VoiceStatus.smart.paused` (начатое, но не законченное скачивание умных ответов) добавлено в `shared/src/ipc.ts`; в PROTOCOL §11 его нет.
- T79.1, «Скачать»: протокол разрешает только 2–5 вариантов под ответом, поэтому кнопок две — «Скачать» и «Не сейчас». «Скачать» открывает «Настройки → Голос», само скачивание начинают там. Подсказка «Скажи или нажми» под этими кнопками скрыта.
- T79.1: у английского интерфейса с английским текстом перевод «на последний выбранный язык, иначе английский» при отсутствии выбора возвращает английский. Сделано по задаче буквально.

**Решения архитектора 2026-12-31.** `smart.paused` принят, внесён в PROTOCOL §11. Две кнопки «Скачать» и «Не сейчас» приняты, но «Скачать» сразу начинает скачивание. Перевод на язык самого текста → вопрос «На какой язык перевести?» (T79.1, п. 4). Уведомление T78.16 без фразы о голосе и с перезапуском всей программы принято. RivaTuner: в коде больше ничего не делать.

## 2026-12-31 · T80.1–T80.4 в ветке `smart-1`: что решить (исполнитель)

- T80.1, «готово только если нужное видно на экране»: модель вместе с «готово» присылает цитаты (`seen`), и они должны быть в списке элементов окна. Ответ на вопрос без дел на ПК и «готово» после снимка окна (его словами не проверить) принимаются без цитат.
- T80.2: соединение открывается заранее, когда Aisana начала слушать. Отдельной подцепки на открытие «Разговора» нет: окна настроек в это задание не входили.
- T80.3, «умный режим выключен → один раз тихое предложение включить» не сделано: образец включается только переменной `AISANA_SMART=1`, строки в настройках ещё нет (T80.5).
- T80.4: слова «подожди», «продолжай», «стоп», «нет, другое» пока записаны в коде (`smart::control`), а не в таблицах фраз: понимаются ru, en, kk, из остальных языков только слово «продолжай».
- T80.4: новая просьба, которая не похожа на эти слова, пока задача идёт, считается её изменением; обычный вопрос получает «Уже выполняю задачу».

**Решения архитектора 2026-12-31 (T80.1–T80.4).** Цитаты `seen` приняты; без них «готово» допустимо только для ответа на вопрос и после снимка окна, тогда говорить «Сделала, проверь» вместо «Готово». Открытие «Разговора» тоже открывает соединение заранее. Предложение включить умный режим — вместе со строкой настроек (T80.5). Слова «подожди», «продолжай», «стоп», «нет, другое» перенести в таблицы фраз на 11 языках до приёмки. Новая просьба во время задачи считается её изменением: принято; простые команды (громкость, музыка, таймер) выполняются сразу и задачу не меняют.

## T80.5 (подключение, часть Rust) и T79.3 — 2026-12-31, ветка smart-1

Сделано и ждёт решения, если решено неверно:

- «Предложить включить один раз»: отметка «уже предлагала» — пустой файл `smart-offered` в папке настроек (в DATA_MODEL его нет). Предложение звучит только вместо «Не поняла»; задачи на экране при выключенном режиме идут местным помощником, там оно не звучит.
- Выбран Claude, а `claude.exe` не найден → ответ «войдите в Claude Code снова». Модель в настройке, записанная для другого поставщика, не используется: берётся модель по умолчанию.
- Окно «Текст», `errorKey`: лимит плана → `voice.reply.smart_limit`; нужен новый вход → `smart_sign_in` (ChatGPT) или `smart_failed` (Claude). Ответ не годится как замена → `didnt_get`.
- `text_tool_replace` с неизвестным `id` отвечает `invalid_args` (по PROTOCOL неизвестный `id` игнорируется, но ответа «ничего не сделано» у команды нет). `text_tool_copy` с неизвестным `id` молчит.
- «Переведи…» и «объясни…» на странице уходят в окно «Текст» только после того, как окно хоть раз спросило `text_tool_get`: пока окно не подключено, всё как раньше.
- Фраза «открой окно текста» занята окном слов песни; для окна «Текст» — «открой работу с текстом», «работа с текстом», «окно работы с текстом».
- Осталось для подключения (нужен коммит «ready for wiring»): кнопки «Перевести» и «Объяснить» на островке; правка исходного текста с клавиатуры (сейчас островок не берёт фокус, `island.rs`); Esc и возврат фокуса.

Живые проверки aisana-smart-2 (часть 1) не начаты: 31.12 с 13:06 запущены установленная Aisana и RivaTuner, а сохранённого входа в ChatGPT на этом ПК нет (в диспетчере учётных данных Windows нет записей Aisana). Нужно: закрыть обе программы и запустить `C:\DEV\IQON\aisana-smart-2\login.ps1`.

**Решения архитектора 2027-01-01.** Принято: файл `smart-offered`, модель по умолчанию при смене поставщика, `errorKey` окна «Текст», `invalid_args` у `text_tool_replace`, фразы «открой работу с текстом». Исправить: выбран Claude, а программа не найдена → «Claude Code не найден», а не «войдите снова». T78.18 не закрыта: на `20a90926`, коммите с исправлением, `visual` снова упала на `editor-portrait-glass` (0,63 %); общий итог CI зелёный и при упавшей `visual`, поэтому смотреть итог самого задания.

## T80 (живые проверки и подключение) — 2027-01-01, ветка smart-1

**Решено 2027-01-01:** TASKS T80.8 (пп. 1, 2, 3, 5 и замечания), PROTOCOL §11 (п. 4).

Нужно решение:

1. Вопросы умной задачи («нажать Enter?») подтверждаются только кнопкой. Голосовое или набранное «да» не подтверждает, а уходит задаче как уточнение («Учла»). Оставить, принимать «да», или отвечать «нажми кнопку»?
2. «Открой блокнот и напиши там: привет» при уже открытом Блокноте переключается на него. В проверке модель сама открыла новую вкладку, но это не гарантировано: текст может попасть в открытый документ человека. Требовать новую вкладку?
3. Задача 8 («выбери город Алматы и поставь галочку согласен», список в Chrome) не выходит ни разу из двух: галочка ставится, город не выбирается, нажимается кнопка «Показать итог», о которой не просили, затем вопрос про Enter. Чинить отдельной задачей?
4. Для PROTOCOL §11: команда `island_keyboard({ on })` (островок берёт клавиатуру, пока в его поле печатают), поля `IslandEvent.smartTask` и `IslandEvent.textTool`. Кнопки «Перевести» и «Объяснить» островка (подсказки при выделенном тексте) теперь открывают окно «Текст».
5. «Таймер во время диктовки»: в инструкции нет ожидаемого результата. Сейчас набранное во время диктовки «поставь таймер на минуту» печатается как текст.

Замечания без решения: Ctrl+Alt+Space у образца занят другой программой (вероятно, приложением Claude); модель сначала пробует открыть «calc.exe», которого нет в списке программ, и теряет около 3 с; у поля «Уточнить» в светлой теме не видно рамки (вид — второму агенту).

## T80.8, T80.9 (подключение) — 2027-01-01, ветка smart-1

К сведению архитектора, для PROTOCOL §11; код уже такой:

1. Команда `island_smart_done({ id })`: островок закончил показывать строку задачи с этим `id`.
2. Поля события островка: `pointer?: boolean` (мышь над панелью островка, пока в нём умная задача) и `smartSaid?: boolean` (итог этой задачи уже сказан строкой, второй карточки нет).
3. Вопросы умной задачи раньше до островка не доходили (их показывал только «Разговор»): агент теперь сам кладёт их в событие как обычный вопрос `confirm` с `source: "pc"`.
4. Вопрос умной задачи не открывает микрофон сам: «да» голосом — после имени или по клавише голоса.

## T80.8 пп. 10–13 — 2027-01-01, ветка smart-1

К сведению архитектора: решения, которых не было в задании. Код уже такой.

1. «Кнопка без имени» — имя без букв и цифр (пусто, значок шрифта, «+»). У шага `click` и `point` появилось необязательное поле `text`: что это за кнопка по месту или виду. Крестик «×» к таким не относится.
2. «Всплывающее окно самого браузера» — всё вне страницы (над элементом нет `Document`): всплывающие окна, полосы, вкладки, заголовок. Там «Закрыть» нажимается только по просьбе или когда окно лежит на поле, названном в просьбе.
3. Вопрос обычной команды: набранные «да», «нет» и слово кнопки отвечают; другие набранные слова закрывают вопрос и идут новой просьбой. Голосом посторонние слова, как раньше, пропускаются: микрофон ждёт ответа и слышит фон.
4. Четвёртое нажатие `Backspace`/`Delete` подряд в тексте умной задаче не даётся: «по букве не стирать».
5. `voice.reply.smart_check` на всех 11 языках: «Готово. Результат прочитать не удалось.»

## T80.7 (вердикт 2027-01-01, мои пункты) — ветка smart-1

К сведению архитектора: решения, которых не было в задании. Код уже такой.

1. Пароли: ограничения действуют на инструменты агента (умная задача и MCP). Обычный помощник на экране после кнопки по-прежнему печатает в поле пароля. Вопрос «что на экране» (`capture_for_model`) проверки на пароль не имеет: решить, нужна ли.
2. Окно, где раз было поле пароля, остаётся закрытым для снимков, пока не сменился заголовок. Если нельзя узнать, есть ли поле (ошибка или 3 с), снимка нет.
3. «Просьба только прочитать» определяется по словам и с запасом: есть слова чтения и нет слов действия. Такой задаче даны чтение, снимок, прокрутка, ожидание и вопрос.
4. Вопрос «Открыть …?» (программа не названа, уже второй взгляд на окно; адрес не сказан) принимает и «да» голосом. Адрес должен быть сказан целиком: «открой ютуб» и `youtube.com` в адресной строке дадут вопрос.
5. Оплата: на окне с суммой к оплате или номером карты любая неизвестная кнопка («Изменить» тоже) только кнопкой на карточке. Действует и для MCP.
6. Остановка: синхронное перечитывание окна внутри шага может задержать её на время чтения.
7. П. 2 вердикта (текст вопроса модели попадает в разрешения, `smart/mod.rs`) — половина Codex. Пока не исправлено, «да» на вопрос модели добавляет её слова к просьбе и ослабляет пункты 3 и 4.

## T80.7 (изменение 2027-01-01, вечер: пункты Codex) — ветка smart-1

К сведению архитектора: решения, которых не было в задании. Код уже такой.

1. Раннее завершение: цитата-доказательство не должна быть в окне ни до задачи, ни перед последним изменением, программа та же, и задача что-то изменила (нажатие, выбор, ввод, Enter, удаление). Иначе обычный путь: ещё один запрос модели.
2. «Названный сайт»: таблица известных сайтов (названный из таблицы открывается только на своих доменах); незнакомый — главное слово домена (русскими и казахскими буквами тоже) рядом со словом «открой», «зайди», «open» и т. п., домены com, kz, ru, org, net. Хвост адреса: до 12 знаков без `? # = & %` или весь назван в просьбе. Такая просьба называет и браузер.
3. Журнал: вид отказа, HTTP-статус и код из списка. Точного ответа сервера (D-67) в журнале больше нет; неизвестная причина отказа видна только по статусу.
4. Имена, значения и заголовок окна в описании для модели — в кавычках с экранированием; в инструкции модели формат `="value"`.
5. П. 8 без кода: снимок для «что на экране» уходит только модели на этом ПК (`127.0.0.1`), облачный снимок бывает только в умной задаче и уже проверяется.
6. Добавлено сверх задания: значение поля, которое по словам парольное (пароль показан), не уходит модели и при чтении окна.
7. Коммит Codex `7c1a32a4` (ветка `smart-bench`, замер T80.10) не брал: он не из T80.7.

## T80.13 (живые проверки) — 2027-01-01, ветка smart-1

Проверено на отдельной копии, просьбы набраны текстом. Голосом («стоп», «да») не проверено.

Исправлено сверх задания (иначе пункты не проходили):

1. Калькулятор при холодном запуске: задача заканчивалась «заблокировано» (2 и 4 раза из 4). Пока приложение из Store запускается, его внутреннее окно `Windows.UI.Core.CoreWindow` скрыто; оно выводилось вперёд, и впереди не оставалось никакого окна. Скрытое такое окно больше не берётся (`voice/winops.rs`).
2. Вопрос по картинке: ответ модели после снимка или прокрутки заменялся на «Результат прочитать не удалось». Теперь задача без единого действия считается отвеченным вопросом (`smart/run.rs`), и это же сказано модели одной строкой (`smart/plan.rs`). Проверка «готово только по окну» для задач с действиями не менялась.

Замечено, не исправлено — решить архитектору:

1. Всплывающее окно браузера впереди (пузырь закладки) — задача читает только его и пишет в его поле, а не в поле страницы (в отчёте названо верно, какое поле).
2. В новом профиле Edge первым нажатием была «Ясно» — такой кнопки на учебной странице нет, вероятно подсказка самого Edge (не подтверждено).
3. Оплата: два вопроса подряд — сначала свой вопрос модели, потом карточка ПК.
4. Строка шага обрезает имя до двух слов: «Согласен с».
5. Восстановленные вкладки Блокнота: их названия видны в списке элементов и уходят модели вместе с окном.
6. Один раз отладочный порт WebView2 тестовой копии перестал отвечать; окна работали, перезапуск помог. Причина не выяснена.

## T80.15 (вердикт по e2ed0a0e) — 2027-01-02, ветка smart-1

Решено при исполнении (архитектору на подтверждение, не мешает выпуску):

- **П6.** У окна браузера список не бывает пустым из-за панели самого браузера, поэтому добавлен второй признак: если Windows перечислила поля окна, но самой страницы (Document) среди них нет, снимок и распознавание текста с картинки не делаются («нельзя узнать»).
- **Н3.** Кроме фраз вердикта «только прочитать» узнаётся по «сделай краткий пересказ», «найди дату/сумму/срок», «что мне нужно …»: эти слова не считаются просьбой что-то сделать.
- **Н1.** Слово без пробелов с косой чертой — адрес («AC/DC» даст вопрос); «1.5» одно — поиск. Домен с похожими буквами другого алфавита в вопросе показан как есть.
- **Н2.** Путь после сайта из таблицы свободен, только если он короткий и без точки (`google.com/amp/s/a.kz` — переход на чужой сайт — спрашивается).
- **Н1, обходы.** В строке адреса браузера умной задаче не даны стрелки вверх/вниз, Tab и PageUp/Down (по подсказкам под строкой можно было уйти на адрес без вопроса), кнопка Firefox «Перейти по адресу», «select» в поле новой вкладки.
- **Оплата.** На окне с оплатой первый вопрос модели «оплатить?» не доходит до пользователя: ПК отвечает ей, что спросит сам. Повторный вопрос проходит.

Замечено, но не входит в пункты (не закрыто):

- «Параметры» открываются без вопроса (по тексту задачи), и переключатель в них нажимается без вопроса, если просьба не «только прочитать».
- Ссылка на странице нажимается без вопроса об адресе, и в том числе первая в результатах поиска после «открой сайт …» (см. вердикт). Ссылки вида `tg://`, `ms-settings:` дальше спрашивает сам браузер.
- Агент через MCP (Claude Code) вопроса об адресе не получает: у него своё согласие на сеанс; схемы кроме http/https для него тоже не печатаются.

## T80.18 (вердикт по e4036356) — 2027-01-02, ветка smart-1

Обходы своих правок, найденные и закрытые:

- **Д1.** Ползунок и переключатель в «Параметрах» меняются и стрелками, Home/End, PageUp/Down: эти клавиши тоже под вопросом. Слова «Включить», «Открыть», «Change» и подобные сами по себе элемент не называют («включи калькулятор» не разрешает кнопку «Включить сейчас»).
- **Д2.** U+2024 и U+FE52 читаются как точка; остальные невидимые знаки имени узла отбрасываются до разбора.
- **Д4.** Enter в поле «Адрес доставки» на странице не задавал и обычного вопроса формы (имя поля принималось за поиск): теперь задаёт. Список на странице с именем «Адрес…» больше не отклоняется в «select» как строка адреса.

Решено при исполнении (архитектору на подтверждение, не мешает выпуску):

- Если не удалось узнать, внутри ли поле страницы: подсказки и стрелки под строкой адреса закрыты, как раньше; Enter при оплате проходит без карточки, только когда класс поля — `Omnibox` или `urlbar`.
- На окне с оплатой Enter в поле поиска на странице (и в поле поиска программы, не браузера) тоже ждёт карточку: без неё проходит только строка адреса и документ.

Замечено, не закрыто:

- Поле на странице новой вкладки — часть страницы: подсказки под ним нажимаются (ввод и Enter туда по-прежнему с вопросом об адресе).
- Д1 стережёт только `systemsettings.exe`: «Панель управления» (открывается с вопросом) и прокрутка колесом над ползунком не под воротами.

## T80.19 (GigaAM v4 для всех) — 2027-01-02, ветка smart-1

Решено при исполнении (архитектору на подтверждение, не мешает выпуску):

- **Прежняя `stt-kkru` скачивается и новому человеку с русским.** Без неё «файла нет или не открылся — прежняя модель» выполнить нечем. Цена: +132 МБ к загрузке. Если запасная не нужна, это одна строка (`sherpa_entries`) и правило для `speech_on_disk`.
- **Загрузка GigaAM у того, у кого голос уже есть, идёт отдельно** (как умные ответы): `state` остаётся `ready`, голос работает, в окне видны ход и «Пауза».
- **Предложение закрывается** крестиком в «Разговоре» (запоминается в окне); в настройках голоса остаётся.
- **Строка предложения называет русский** (`voice.recognition_offer`). Когда в `GIGAAM_LANGS` добавится `en`, строку надо заменить.

Предложение правки `docs/DATA_MODEL.md` §12.2 (сам документ не менялся). В таблице распознавания для `ru`:

> | ru | **GigaAM v4** (MIT, int8, экспорт sherpa-onnx, ≈ 247 МБ, четыре файла, ревизия `963201ca`), в том же рабочем процессе, что и `stt-kkru`. `stt-kkru` остаётся на диске: слушает вместо GigaAM, если её файла нет или она не открылась. | `stt-kkru` + `stt-gigaam-*` |
> Языки GigaAM — список `GIGAAM_LANGS` (сейчас `ru`). Казахский не выбран — слушает одна GigaAM; выбран — первой `stt-kkru`, а фразу без казахских букв распознаёт заново GigaAM. Новому человеку модель входит в «Скачать голос»; установленному голосу предлагается и сама не скачивается.

И в `docs/PROTOCOL.md` §11, в `VoiceStatus`: `recognitionUpgradeBytes?: number` (сколько ещё скачать, когда не хватает только GigaAM) и `recognitionUpgradeProgress?: { done, total, langs }` (эта загрузка идёт).

Замечено, не в задаче (не менялось):

- «Скачать заново» повреждённой модели отвечает `The voice package list is incomplete`, когда выбран `ru` или `kk`: `redownload()` ждёт ровно четыре файла (так было и до этой задачи).

## T80.20 (команды — `stt-kkru`, свободная речь — GigaAM) — 2027-01-02, ветка smart-1

Замер (`stt_commands --rows`, CPU, i3-12100, записи владельца только читались): при `ru,kk` — ru 20/20, 0 неверных, медиана 157 мс; kk 18/20, 1 неверная, 1 пропуск, медиана 191 мс. Все 20 русских команд за один прогон.

Решено при исполнении (архитектору на подтверждение):

1. **Vosk при `ru`+`kk` спрашивается о любой фразе, которая не команда.** Без этого kk был 5/20: `stt-kkru` пишет 14 фраз без казахских букв, и Vosk их не получал. Так же было и без GigaAM (как в 0.99.0); прежние 17/20 получены при одном `kk`. Каскад с whisper уже делает так.
2. **Фраза Vosk считается, только если она целиком в закрытом списке (D-57).** На 100 русских фразах FLEURS Vosk с уверенностью ≥ 0,7 изменил 95, выдав строки из казахских слов списка (ни одной целой фразы; одна разобралась как `press_button`). Это касалось и выпущенного каскада `ru`+`kk`+`en`. После правки подмен 0 из 30.
3. **GigaAM ничего не услышала, а `stt-kkru` услышала** → остаются слова `stt-kkru`.
4. **Что считается известным ответом:** «да/нет» на карточке и на вопросе без свободных слов; при кнопках выбора и «утром или вечером» — ответ из 1–2 слов. Остальные вопросы («что написать?», «кому?», «во сколько?») — свободная речь, GigaAM сразу.
5. **Повреждённый файл.** sherpa-onnx пишет `Protobuf parsing failed`, эта строка раньше не считалась повреждённой моделью, кнопки «Скачать заново» не было. Повреждённый файл GigaAM (проверка SHA-256) удаляется сам и предлагается скачать снова. Порча в середине весов не видна: модель открывается.

**Вопрос, не мешает выпуску.** Команды таблиц со свободным текстом («напиши …», «найди …», «напомни …») — тоже команды, поэтому их слова берутся из `stt-kkru` (у неё 11,5 % ошибок против 4,9 %). Пример из замера: «борщ» в поиске услышан как «борыш». Отправлять такие в GigaAM: +0,2–1 с на такую команду.

Предложение правки `docs/DATA_MODEL.md` §12.2 (сам документ не менялся):

> Языки GigaAM — `GIGAAM_LANGS` (`ru`). Первой всегда слышит `stt-kkru`; команда таблиц выполняется по её словам. Не команда: при выбранном `kk` — Vosk (только целая фраза списка), затем, если нет казахских букв, GigaAM. Тишина (`stt-kkru` пусто) в GigaAM не идёт. Диктовка, заметки встречи и свободный ответ — сразу GigaAM (при `kk` сначала `stt-kkru`). Прогонов на фразу: команда 1; русская не-команда 2, с `kk` или `en` 3.

## T80.22 (черновик 1.0.0) — 2027-01-02

Черновик из `ba5e2a27` (CI зелёный), не опубликован: https://github.com/madiseit/aisana/releases/tag/untagged-774ed16ba46d65182b01 . `Aisana-Setup-1.0.0.exe` SHA-256 `e86e98c89a992ba83457233505bca2a2383944d43f814ede15df0dd0fbda5fd0`, `Aisana-1.0.0-nsis.exe` `baaba3ccfacd94ac536fb624bc4bfe02d6df0d383ccb12c0213690ae2d1f7c3a`.

Проверки один раз: typecheck, npm test, check-i18n, `cargo test --workspace` (1938 passed, 0 failed), `npm audit` 0.

Живая проверка (выпускные `aisana-agent.exe` из nsis, свои папки):
- Обновление: копия `%APPDATA%\Aisana` (у владельца установлена 0.97.0), запуск 0.99.0, затем 1.0.0 на тех же данных. Все 11 JSON совпали ключ в ключ (кнопки, раскладка, настройки, голос, напоминания, память, пары). С установленными файлами голоса (только чтение): голос `ready`, умные ответы `ready`, GigaAM предлагается («Скачать · 0,25 ГБ»), сама не скачивается.
- Чистый первый запуск: один экран (язык, «Скачать голос · 3,2 ГБ», «Позже»), предупреждений в журнале нет.
- Умный режим виден без переменных окружения. Задача умного режима вживую не выполнялась (тратит подписку и берёт мышь) — проба владельца.

Замечено: копия со своим `USERPROFILE` не видит установленную папку `ai` (своя пустая); с настоящим профилем — читает установленную.

**Открыто, решить архитектору: бюджет памяти `commands` (850 МБ) превышен** (пункт 5 T80.19 и T80.20 выполнен только для одного русского). Private Working Set всех процессов, МБ, режим `commands`, свободная русская фраза (худший случай), распознавание на процессоре, отладочная сборка (DLL распознавания те же):

| языки | покой | во время команды |
|---|---|---|
| ru, без GigaAM | 191 | 491 |
| ru, с GigaAM | 178 | **803** |
| ru+en, без GigaAM (как 0.99.0) | 361 | **908** |
| ru+en, с GigaAM | 611 | **1215** |
| ru+kk, с GigaAM | 190 | **993** |

Рабочий процесс распознавания: 278 МБ без GigaAM, 432 после загрузки с ней, 597 после первой свободной фразы, и столько же держит дальше (поэтому и «через 70 с ≤ покой + 50» не выполняется: `stt-kkru` по замыслу каскада не выгружается). ru+en превышал бюджет и без GigaAM (whisper small на процессоре ≈ 415); ru+kk добавляет Vosk ≈ 180 в агенте. Режима `ai` бюджет не касается (у владельца `ai`).

Варианты: (а) в `commands` не держать GigaAM: команды всё равно слышит `stt-kkru`, а не-команда там получает «нужен умный режим» — грузить GigaAM только для диктовки, заметок и свободного ответа (ru вернётся к 491); (б) поднять бюджет; (в) выгружать GigaAM после каждой свободной фразы (+1–2 с на следующую). Без решения ничего не менялось.
