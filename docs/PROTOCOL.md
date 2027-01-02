# PROTOCOL.md — протокол Aisana v1

Единственный источник правды по сообщениям. Типы из этого файла переносятся в `/shared/src/protocol.ts` дословно, схемы — в `/shared/schemas/protocol.schema.json` дословно, примеры — в `/shared/fixtures/` (по одному файлу на пример, имя указано над примером).

## 1. Общие правила

| Параметр | Значение |
|---|---|
| Порт по умолчанию | `9247` (TCP) |
| WebSocket | `ws://<host>:<port>/ws`, текстовые кадры, один JSON-объект на кадр, UTF-8 |
| HTTP API | `http://<host>:<port>/api/...`, тело JSON UTF-8 |
| Статика клиента | `GET /` и всё, что не `/api/*` и не `/ws` |
| Версия протокола | целое `PROTOCOL_VERSION = 1` |
| Макс. размер кадра WS от клиента | 4096 байт (больше → закрытие с кодом 1009) |
| Макс. тело HTTP | 16384 байт (больше → 413 `PAYLOAD_TOO_LARGE`) |
| Таймаут рукопожатия WS | 5 с от открытия сокета до `pair` или `hello`, иначе закрытие 4401 |
| Heartbeat | клиент шлёт `ping` каждые 10 с; нет `pong` 25 с → клиент рвёт сокет и переподключается; сервер закрывает сокет, если 30 с не было ни одного кадра |
| Идентификаторы (`Id`) | regex `^[a-z0-9_-]{1,64}$` |
| Имена переменных (`VarName`) | regex `^[a-z0-9_.-]{1,64}$` |
| Время | `ts` — миллисекунды Unix epoch (number) |

Поле-дискриминатор всех WS-сообщений — `t`.

**Правило безопасности (MUST):** единственное сообщение клиента, вызывающее действие на ПК, — `press`, и оно содержит только `actionId`. В протоколе нет и NEVER не появится сообщение, несущее команду, путь, аргументы, клавиши или URL от клиента.

## 2. Версионирование

- Клиент передаёт `v` в `pair` и `hello`. Сервер поддерживает ровно список `SUPPORTED = [1]`.
- `v` не из списка → сервер шлёт `error` с `code: "PROTOCOL_VERSION"`, `fatal: true`, затем закрывает сокет кодом 4426. Клиент показывает экран «Обновите приложение Aisana».
- Совместимые изменения (версию НЕ меняют): новое необязательное поле, новый тип сообщения сервера, новая секция состояния, новый `kind` виджета, новый `type` действия, новый код ошибки.
- Обязанности клиента ради совместимости: игнорировать неизвестное `t`; игнорировать неизвестную секцию в `patch`; неизвестный `kind` элемента раскладки рисовать как пустую плитку с текстом `?`; неизвестный код ошибки показывать через `message`.
- Обязанность сервера: неизвестные поля во входящих сообщениях игнорировать (не ошибка).
- Несовместимое изменение (удаление/переименование поля, смена смысла) → `PROTOCOL_VERSION` увеличивается на 1, сервер добавляет новую версию в `SUPPORTED`.
- `GET /api/health` возвращает `protocol` — по нему клиент может проверить версию до открытия сокета.

## 3. Типы TypeScript

```ts
// ===== Базовые =====
export const PROTOCOL_VERSION = 1;
export type Id = string;        // ^[a-z0-9_-]{1,64}$
export type VarName = string;   // ^[a-z0-9_.-]{1,64}$
export type VarValue = string | number | boolean;

export type ErrorCode =
  | "UNAUTHORIZED" | "PAIR_CODE_INVALID" | "DEVICE_REVOKED" | "PROTOCOL_VERSION"
  | "BAD_MESSAGE" | "UNKNOWN_ACTION" | "ACTION_FAILED" | "RATE_LIMITED"
  | "PAYLOAD_TOO_LARGE" | "NOT_FOUND" | "INTERNAL";

// ===== Клиент -> Сервер (WS) =====
export interface ClientInfo { name: string; app: "capacitor" | "web"; version: string; }

export interface PairMsg  { t: "pair";  v: number; code: string; client: ClientInfo; }
export interface HelloMsg { t: "hello"; v: number; token: string; client: ClientInfo; }
export interface PressMsg { t: "press"; id: number; actionId: Id; }
export interface NotifDismissMsg { t: "notif_dismiss"; notifId: string; }
export interface PingMsg  { t: "ping"; ts: number; }
// M16: ответ на запрос разрешения Claude Code (DATA_MODEL.md §6.8). Не команда: reqId выдан агентом,
// одноразовый, ничего не несёт, кроме выбора. Неизвестный/истёкший reqId — молча игнорируется.
export interface PermAnswerMsg { t: "perm_answer"; reqId: string; decision: "allow" | "deny" | "pc"; } // reqId ^[0-9a-f]{16}$
// M17: открыть программу уведомления Windows (DATA_MODEL.md §10.4). Только id, выданный агентом.
export interface NotifOpenMsg { t: "notif_open"; notifId: string; }
// M22 (DATA_MODEL.md §13.4): отметить пункт списка на телефоне. Не команда: оба id выданы агентом, неизвестные — молча игнорируются.
export interface ListToggleMsg { t: "list_toggle"; listId: string; itemId: string; } // id ^[0-9a-f]{16}$
// T29.P (0.51.1): какая страница сейчас на экране телефона. Данные, не команда: ПК только запоминает id и кладёт на эту
// страницу кнопку, добавленную голосом. Шлётся после каждого welcome и при смене страницы (открытая группа не считается).
// id не из раскладки — молча игнорируется; лимит как у press (ключ "page_shown"). Если телефонов несколько, берётся
// страница того, кто говорил или листал последним. ПК старше 0.51.1 отвечает BAD_MESSAGE — телефон это игнорирует.
export interface PageShownMsg { t: "page_shown"; pageId: string; }                    // pageId ^[a-z0-9_-]{1,64}$
// M30 (T30.3): заряд телефона. Данные, не команда: ПК показывает его в секции `battery` (kind "phone", имя устройства),
// отвечает голосом и напоминает о разряде без зарядки. Шлётся после подключения, при изменении и раз в 60 с; нет
// `navigator.getBattery` — не шлётся. Вне 0..100 — молча игнорируется; лимит как у press (ключ "phone_status").
// Молчание 3 минуты или отключение — телефон убирается из секции. ПК старше 0.60.0 отвечает BAD_MESSAGE — телефон это игнорирует.
export interface PhoneStatusMsg { t: "phone_status"; battery: number; charging: boolean; } // battery — целое 0..100
// M21 (DATA_MODEL.md §12): голос с телефона. Только внутри канала v2. Звук — данные; что делать, решает ПК (S24).
export interface VoiceStartMsg  { t: "voice_start"; id: string; }                        // id — 16 hex от клиента, одна активная запись на устройство
export interface VoiceChunkMsg  { t: "voice_chunk"; id: string; seq: number; data: string; } // base64 PCM16 16 кГц моно, ≤ 3200 байт (100 мс)
export interface VoiceEndMsg    { t: "voice_end"; id: string; }
export interface VoiceCancelMsg { t: "voice_cancel"; id: string; }
export interface VoiceConfirmMsg { t: "voice_confirm"; id: string; yes: boolean; ask?: string; } // ask: номер вопроса, §11 «Ответ на вопрос»
// Секция FullState.voice?: VoiceInfo | null:
// { state: "idle"|"listening"|"loading"|"thinking"|"confirm"|"done"|"error"; id?: string; source?: "pc"|"phone";
//   heard?: string (≤ 300); reply?: string (≤ 300); confirm?: { text: string; key?: string; args?: Record<string,string>; ask?: string };
//   replyKey?: string; replyArgs?: Record<string,string>; lang?: string }   // lang (0.94.0, T70.5) — язык фразы: replyKey и confirm.key переводятся на него; неизвестный язык → язык интерфейса
// Тексты: постоянные фразы агента ("Didn't catch that", "Cancelled", вопросы подтверждения) идут ключом i18n
// (replyKey / confirm.key + args, ключи voice.reply.* и voice.confirm.* в shared/src/i18n), интерфейс показывает t(key, args).
// reply и confirm.text — только свободный текст (ответ модели, имена программ) и запасной вариант, если ключа нет в словаре.
// Лимиты: запись ≤ 30 с (больше — обрезается и завершается), seq начинается с 0 и растёт строго +1, ≤ 15 кусков в секунду на устройство в среднем, с запасом на пачку до 60 кусков (корзина: ёмкость 60, пополнение 15/с) — после задержки ПК куски приходят пачкой.
// voice_end / voice_cancel / voice_confirm с неизвестным id молча игнорируются; voice_chunk с неизвестным id → BAD_MESSAGE.
// M20 (TASKS T20.4): загрузка нового APK с ПК внутри зашифрованного канала.
export interface ApkGetMsg { t: "apk_get"; offset: number; }                       // offset кратен 3000
export type ClientMsg = PairMsg | HelloMsg | PressMsg | NotifDismissMsg | PingMsg | PermAnswerMsg | NotifOpenMsg | ApkGetMsg;
// S→C: { t: "apk_chunk"; offset: number; data: string /* base64, ≤ 3000 байт */; total: number; sha256: string /* hex */ } — ApkChunkMsg;
// секция FullState.update?: UpdateInfo2 | null, где UpdateInfo2 = { app?: { version: string; size: number; sha256: string } }.

// ===== Сервер -> Клиент (WS) =====
export interface PairedMsg  { t: "paired"; deviceId: Id; token: string; }
export interface WelcomeMsg {
  t: "welcome"; v: number;
  now?: number;
  // now (T53.5, 0.81.0): время ПК (unix ms) в момент отправки. Телефон считает по нему сдвиг своих часов и ведёт
  // позицию трека и прочие отметки ПК по часам ПК. Нет поля (агент старше 0.81.0) — сдвиг 0, как раньше.
  agent: { name: string; version: string; phoneMin?: string };
  // phoneMin (T38.G, 2026-11-30): самая старая версия приложения телефона, с которой этот ПК работает полностью
  // (= версия последнего выпущенного APK, поднимается только когда ПК требует нового телефона). Телефон предупреждает
  // «Обновите приложение» только если его версия < phoneMin; нет поля — не предупреждает. Разные версии ПК и телефона — норма.
  deviceId: Id; rev: number; state: FullState;
}
export interface PatchMsg<K extends SectionName = SectionName> {
  t: "patch"; rev: number; section: K; value: FullState[K];
}
export interface PressResultMsg { t: "press_result"; id: number; ok: boolean; error?: { code: ErrorCode; message: string }; }
export interface PongMsg  { t: "pong"; ts: number; now?: number; }
// now (T53.5-1, 0.81.1): время ПК (unix ms) в момент ответа; только данные. Телефон: сдвиг часов = now − (ts + t1) / 2,
// t1 — время получения pong. После welcome — 5 ping подряд, дальше каждый обычный pong (раз в 10 с); берётся замер
// с наименьшей задержкой туда-обратно из последних 6. welcome.now — только первое приближение. Нет поля — сдвиг не меняется.
export interface ErrorMsg { t: "error"; code: ErrorCode; message: string; fatal: boolean; supported?: number[]; }
export type ServerMsg = PairedMsg | WelcomeMsg | PatchMsg | PressResultMsg | PongMsg | ErrorMsg;

// ===== Состояние (секции) =====
export type SectionName = "layout" | "sys" | "statuses" | "notifications" | "vars" | "focus" | "media" | "weather" | "obs" | "ai"; // weather, obs — M15; ai — M16
export interface FullState {
  layout: ClientLayout;            // см. DATA_MODEL.md §3
  sys: SysStats | null;            // null = сборщик выключен
  statuses: StatusItem[];          // отсортированы по (group, id)
  notifications: Notification[];   // новые первыми, максимум 20
  vars: Record<VarName, VarValue>;
  focus?: FocusInfo | null;        // M11; отсутствует у агентов до M11; null = сборщик выключен
  media?: MediaInfo | null;        // M11; null = ничего не играет или сборщик выключен
  icons?: Record<string, string>;  // M12: "<hash16>" → "data:image/png;base64,..."; только иконки, на которые ссылается раскладка
  weather?: WeatherInfo | null;    // M15; null = выключено или ещё нет данных
  obs?: ObsInfo | null;            // M15; null = интеграция выключена
  ai?: AiInfo | null;              // M16; null = обе интеграции выключены
  strip?: StripInfo | null;        // M17 §10.5; null = полосы нет
  battery?: BatteryInfo | null;    // M17 §10.6; null = сборщик не нужен или нет данных
  mail?: MailInfo | null;          // M17 §10.7; null = нет ящиков
}

// M17 (DATA_MODEL.md §10). Имена секций добавляются в SectionName: "strip" | "battery" | "mail".
// M22 (DATA_MODEL.md §13.7). Ещё две секции: "reminders" | "lists". M24 (§14): секция "lyrics" (LyricsInfo | null).
export interface RemindersSection { items: { id: string; text: string; at: string; repeat?: "daily" | "weekdays" | "weekly" }[] } // ближайшие 5 несделанных, at — локальное ISO
export interface ListsSection { lists: { id: string; name: string; items: { id: string; text: string; done: boolean }[] }[] } // ≤ 50 пунктов в списке
export interface StripInfo { app: string; template: string; name: string; icon?: string /* T17.6: "img:<hash16>" */; keys: { actionId: Id; label: string; icon?: string }[]; } // keys <= 16
export interface BatteryInfo { devices: { name: string; pct: number; kind: "pc" | "bt" | "phone"; charging?: boolean }[]; updatedAt: number; } // <= 8; "phone" — M30
export interface MailInfo { accounts: { id: Id; name: string; unread: number | null; error?: "auth" | "network"; openActionId?: Id }[]; updatedAt: number; } // <= 3; openActionId — id действия для тапа (принято 2026-11-19)

// M16: лимиты Claude Code / Codex и запросы разрешений (DATA_MODEL.md §6.8).
export interface AiWindow {
  label: string;                   // "5h" | "7d" | "30d" | "<n>h" — из длины окна
  pct: number;                     // 0..100, одна цифра после запятой
  resetsAt: number;                // ts сброса окна (мс)
}
export interface AiProvider {
  windows: AiWindow[];             // 0..2, короткое окно первым; окна с resetsAt в прошлом агент удаляет
  plan?: string;                   // Codex plan_type ("plus", "pro", "free"); у Claude нет
  updatedAt: number;               // ts последних данных
}
export interface AiSession {
  id: string;                      // первые 8 символов session_id
  project: string;                 // basename(cwd), <= 60
  model?: string;                  // model.display_name, <= 40
  ctxPct?: number;                 // context_window.used_percentage, целое
  lastSeen: number;                // ts последнего statusline
}
export interface PermRequest {
  reqId: string;                   // 16 hex, случайный
  tool: string;                    // tool_name, <= 60
  summary: string;                 // что именно (команда, файл, URL), <= 300
  project: string;                 // basename(cwd), <= 60
  sessionId: string;               // первые 8 символов
  expiresAt: number;               // ts, после которого агент сам отпустит запрос в терминал
  danger?: boolean;                // M18: опасная команда — Allow удержанием 1 с, без Always allow (DATA_MODEL.md §11.3)
}
export interface AiInfo {
  claude?: AiProvider | null;      // null = нет данных (не установлено или ещё не было сессии)
  codex?: AiProvider | null;       // null = выключено или Codex не найден
  sessions: AiSession[];           // Claude Code, виденные за 10 мин, новые первыми, <= 6
  pending: PermRequest[];          // ожидают ответа, старые первыми, <= 5
}

// M15: погода (DATA_MODEL.md §6.3). Агент получает её сам; телефон в интернет не ходит.
export interface WeatherInfo {
  place: string;                   // <= 80, имя места из настроек
  units: "metric" | "imperial";
  updatedAt: number;               // ts получения данных
  current: { temp: number; code: number; isDay: boolean; wind: number };   // temp — целое °C/°F; code — WMO; wind — целое км/ч или mph
  daily: { date: string; min: number; max: number; code: number }[];      // ровно 3 дня, date "YYYY-MM-DD", начиная с сегодня
  hourly?: { time: string; temp: number; code: number; isDay: boolean }[]; // 0.23 (DESIGN §4.16): 6 часов начиная со следующего, time "HH:mm" локальное
}

// M24 (DATA_MODEL.md §14): текст текущей песни. Секция "lyrics"; null = выключено, ничего не играет или текста нет.
export interface LyricsInfo {
  trackKey: string;                // ^[0-9a-f]{16}$ — хеш (исполнитель|название|длительность), выдан ПК
  synced: boolean;                 // true — строки с временем; false — обычный текст без подсветки
  lines: { t?: number; text: string }[]; // t — мс от начала трека (только synced); ≤ 300 строк × ≤ 200 символов
  offsetMs: number;                // сдвиг пользователя для этого трека, −30000..30000, шаг 500
}
// Телефон → ПК. Не команда: trackKey выдан ПК, неизвестный — молча игнорируется; delta только ±500.
export interface LyricsOffsetMsg { t: "lyrics_offset"; trackKey: string; deltaMs: -500 | 500; }

// M15: OBS Studio (DATA_MODEL.md §6.4). Только состояние; пароль OBS никогда не попадает в протокол.
export interface ObsInfo {
  connected: boolean;
  recording: boolean;
  recordStartedAt?: number;        // ts начала записи (клиент сам считает таймер)
  streaming: boolean;
  streamStartedAt?: number;
  scene?: string;                  // текущая сцена, <= 100
  replayBuffer: boolean;           // буфер повтора включён (для кнопки Save replay)
}

// Активное окно ПК: только имя исполняемого файла, НИКОГДА не заголовок окна.
export interface FocusInfo {
  app: string | null;              // имя exe в нижнем регистре ("code.exe"); null = неизвестно (рабочий стол, экран блокировки)
}

// Текущая медиасессия Windows (Spotify, браузер, плеер).
export interface MediaInfo {
  source: string;                  // идентификатор приложения-источника от Windows (<= 120), только для показа
  title: string;                   // <= 200
  artist?: string;                 // <= 200
  album?: string;                  // <= 200
  playing: boolean;
  positionSec?: number;            // целое; позиция на момент positionAt
  durationSec?: number;            // целое
  positionAt: number;              // ts момента, к которому относится positionSec
  art?: string;                    // "data:image/png;base64,..." или "data:image/jpeg;base64,...", <= 65536 символов
  shuffle?: boolean;               // M15: из GSMTC PlaybackInfo.IsShuffleActive; нет у источника — поле отсутствует
  repeat?: "none" | "list" | "track"; // M15: из PlaybackInfo.AutoRepeatMode
}

export interface SysStats {
  cpu: number;                               // 0..100, целое
  mem: { usedMb: number; totalMb: number };  // целые
  disks: { mount: string; usedGb: number; totalGb: number }[]; // целые, только фиксированные диски
  net: { rxKbps: number; txKbps: number };   // целые, сумма по всем интерфейсам
  uptimeSec: number;                         // округлено вниз до 60
}

export type StatusState = "ok" | "warn" | "error" | "running" | "unknown";
export interface StatusItem {
  id: Id; label: string; state: StatusState;
  text?: string;                 // <= 80 символов
  group?: string;                // <= 40 символов
  source: "push" | "check";
  updatedAt: number;
}

export type NotifLevel = "info" | "success" | "warning" | "error";
export interface Notification {
  id: string;                    // десятичная строка счётчика: "1", "2", ...
  ts: number; title: string;     // title <= 120
  body?: string;                 // <= 500
  level: NotifLevel;
  source?: string;               // <= 40; M17: "windows" — уведомление Windows (DATA_MODEL.md §10.4)
  app?: string;                  // M17: отображаемое имя программы, <= 60
  icon?: string;                 // M17: "img:<hash16>"
  openable?: boolean;            // M17: тап шлёт notif_open
  hidden?: boolean;              // M18: текст скрыт настройкой приватности (DATA_MODEL.md §11.5)
}

// ===== HTTP =====
export interface HealthRes { name: "decka"; version: string; protocol: number; }
export interface NotifyReq { title: string; body?: string; level?: NotifLevel; source?: string; }
export interface NotifyRes { id: string; }
export interface StatusReq { id: Id; state: StatusState; label?: string; text?: string; group?: string; ttlSec?: number; }
export interface OkRes { ok: true; }
export interface VarReq { value: VarValue; }
export interface HttpError { error: { code: ErrorCode; message: string } }
```

`ClientLayout`, `LayoutItem`, `DisplaySettings` определены в DATA_MODEL.md §3 и лежат в `/shared/src/layout.ts`.

## 4. Сценарии WebSocket

### 4.1 Сопряжение (первое подключение)

1. Клиент открывает сокет, шлёт `pair`.
2. Сервер проверяет код (правила — ARCHITECTURE.md §6.2). Успех → `paired`, затем сразу `welcome` (сокет уже авторизован, `hello` не нужен).
3. Неуспех → `error` `PAIR_CODE_INVALID`, `fatal: true`, закрытие 4401. Причина (истёк / неверный / исчерпаны попытки) клиенту не сообщается.

`fixtures/c2s-pair.json`
```json
{ "t": "pair", "v": 1, "code": "K7M2QX9D", "client": { "name": "Galaxy S9", "app": "capacitor", "version": "0.1.0" } }
```
`fixtures/s2c-paired.json`
```json
{ "t": "paired", "deviceId": "d-3f9a1c", "token": "pX3v8Zq1mB7kT0aYw2LrN5cE9uHs4JdG6fQoViC_-AA" }
```

### 4.2 Обычное подключение

Клиент шлёт `hello` → сервер отвечает `welcome` с полным состоянием. Неверный токен → `error UNAUTHORIZED` fatal + закрытие 4401. При отзыве запись устройства удаляется, поэтому `hello` с токеном отозванного устройства неотличим от неверного токена: `UNAUTHORIZED` + 4401. `DEVICE_REVOKED` + 4403 шлётся только в уже открытые сокеты в момент отзыва. Клиент на оба кода реагирует одинаково: удаляет токен и показывает экран сопряжения.

`fixtures/c2s-hello.json`
```json
{ "t": "hello", "v": 1, "token": "pX3v8Zq1mB7kT0aYw2LrN5cE9uHs4JdG6fQoViC_-AA", "client": { "name": "Galaxy S9", "app": "capacitor", "version": "0.1.0" } }
```
`fixtures/s2c-welcome.json`
```json
{
  "t": "welcome", "v": 1,
  "agent": { "name": "DESKTOP-MAIN", "version": "0.1.0" },
  "deviceId": "d-3f9a1c", "rev": 42,
  "state": {
    "layout": {
      "grid": { "cols": 5, "rows": 3 },
      "display": { "dimAfterSec": 60, "dimLevel": 0.3, "sleepAfterSec": 600, "pixelShift": true, "night": { "enabled": false, "from": "23:00", "to": "07:00" } },
      "pages": [ { "id": "main", "name": "Main", "items": [
        { "id": "b-play", "kind": "button", "x": 1, "y": 1, "w": 1, "h": 1, "label": "Play", "icon": "lucide:play", "actionId": "media-play" },
        { "id": "w-clock", "kind": "clock", "x": 0, "y": 0, "w": 2, "h": 1 }
      ] } ]
    },
    "sys": { "cpu": 12, "mem": { "usedMb": 9120, "totalMb": 32000 }, "disks": [ { "mount": "C:", "usedGb": 210, "totalGb": 476 } ], "net": { "rxKbps": 80, "txKbps": 12 }, "uptimeSec": 86400 },
    "statuses": [ { "id": "api-prod", "label": "API prod", "state": "ok", "text": "200 · 84 ms", "group": "services", "source": "check", "updatedAt": 1794650000000 } ],
    "notifications": [ { "id": "7", "ts": 1794650001000, "title": "Deploy finished", "body": "web@1.4.2", "level": "success", "source": "ci" } ],
    "vars": { "mic.muted": false }
  }
}
```

### 4.3 Обновления состояния

Сервер хранит глобальный счётчик `rev` (u64, +1 на каждое фактическое изменение любой секции). `patch` всегда несёт **полное новое значение секции** (частичных патчей нет). Рассылка только если новое значение секции не равно старому (глубокое сравнение JSON). Клиент заменяет секцию целиком; `patch` с `rev` ≤ уже применённого игнорирует.

`fixtures/s2c-patch-vars.json`
```json
{ "t": "patch", "rev": 43, "section": "vars", "value": { "mic.muted": true } }
```

### 4.4 Нажатие кнопки

Клиент шлёт `press` с собственным возрастающим `id` (начиная с 1 на каждое соединение). Сервер отвечает `press_result` с тем же `id` после завершения запуска действия (не после завершения запущенной программы). Таймаут ожидания на клиенте — 5 с, после чего кнопка показывает ошибку.

`fixtures/c2s-press.json`
```json
{ "t": "press", "id": 17, "actionId": "media-play" }
```
`fixtures/s2c-press-result-ok.json`
```json
{ "t": "press_result", "id": 17, "ok": true }
```
`fixtures/s2c-press-result-err.json`
```json
{ "t": "press_result", "id": 18, "ok": false, "error": { "code": "UNKNOWN_ACTION", "message": "action 'foo' is not defined" } }
```

Лимит: не более 20 `press` в секунду на соединение; сверх лимита → `press_result` с `RATE_LIMITED` (сокет не закрывается).

M30: кнопки с действиями `notes_record` (начать или остановить заметку встречи) и `ha` (Home Assistant) нажимаются так же — телефон шлёт только `actionId`; устройство, сервис, адрес и токен Home Assistant знает только ПК. Ошибки приходят как `ACTION_FAILED` с причиной (`"Home Assistant did not answer"`, `"Home Assistant refused the token"`, `"Turn on voice control first (More → Voice)"`). Состояние для `bind`: переменные `notes.recording` и `ha.<entityId>` (булевы).

### 4.5 Прочее

Секции M11. `focus` меняется при смене активного приложения; `media` — при смене трека, состояния воспроизведения, длительности или при перемотке (позиция отклонилась от расчётной больше чем на 3 с). Ход позиции во время воспроизведения клиент вычисляет сам: `positionSec + (now − positionAt)/1000`, не больше `durationSec`.

`fixtures/s2c-patch-focus.json`
```json
{ "t": "patch", "rev": 44, "section": "focus", "value": { "app": "code.exe" } }
```
`fixtures/s2c-patch-media.json`
```json
{ "t": "patch", "rev": 45, "section": "media", "value": { "source": "Spotify.exe", "title": "Midnight City", "artist": "M83", "album": "Hurry Up, We're Dreaming", "playing": true, "positionSec": 42, "durationSec": 244, "positionAt": 1794650003000 } }
```

`fixtures/c2s-notif-dismiss.json` — удаляет уведомление у всех клиентов (сервер меняет секцию `notifications`); неизвестный `notifId` молча игнорируется.
```json
{ "t": "notif_dismiss", "notifId": "7" }
```
`fixtures/c2s-ping.json` / `fixtures/s2c-pong.json` — сервер возвращает тот же `ts`.
```json
{ "t": "ping", "ts": 1794650002000 }
```
```json
{ "t": "pong", "ts": 1794650002000 }
```
`fixtures/s2c-error.json`
```json
{ "t": "error", "code": "PROTOCOL_VERSION", "message": "unsupported protocol version 2", "fatal": true, "supported": [1] }
```

До авторизации любое сообщение кроме `pair`/`hello` → `UNAUTHORIZED` fatal + 4401. Невалидный JSON или сообщение не по схеме после авторизации → `error BAD_MESSAGE`, `fatal: false`, сокет остаётся открытым.

## 5. HTTP API

Авторизация всех эндпоинтов кроме `/api/health`: заголовок `Authorization: Bearer <apiToken>` (`apiToken` из `config.json`, формат `dk_` + 43 символа base64url). Токен в query-строке не принимается. CORS-заголовки сервер NEVER не отдаёт (API предназначен для скриптов, не для браузеров). Ошибки — тело `HttpError`.

| Метод и путь | Тело | Успех | Ошибки |
|---|---|---|---|
| `GET /api/health` | — | 200 `HealthRes` | — |
| `POST /api/notify` | `NotifyReq` (JSON) **или** `text/plain` | 202 `NotifyRes` | 400 `BAD_MESSAGE`, 401 `UNAUTHORIZED`, 413, 429 `RATE_LIMITED` |
| `POST /api/status` | `StatusReq` | 200 `OkRes` | 400, 401, 413, 429 |
| `DELETE /api/status/{id}` | — | 200 `OkRes` | 401, 404 `NOT_FOUND` |
| `PUT /api/vars/{name}` | `VarReq` | 200 `OkRes` | 400, 401, 413, 429 |
| `DELETE /api/vars/{name}` | — | 200 `OkRes` | 401, 404 |

Правила:
- `POST /api/notify` с `Content-Type: text/plain` (или без Content-Type): всё тело, обрезанное до 120 символов, становится `title`; `level = "info"`.
- Начальный UTF-8 BOM (`EF BB BF`) в теле любого запроса отбрасывается до разбора (Windows PowerShell 5.1 пишет файлы с BOM).
- `level` по умолчанию `"info"`. Строки длиннее лимитов (title 120, body 500, source 40, text 80, group 40, label 60) → 400 `BAD_MESSAGE` (не обрезаются; исключение — text/plain выше).
- `POST /api/status`: upsert по `id`, `source` всегда `"push"`. Если элемента нет и `label` не передан → `label = id`. Если элемент есть и `label`/`group` не переданы → сохраняются прежние; `text` не передан → очищается. `ttlSec` (целое 1..86400): по истечении без нового upsert элемент получает `state: "unknown"` и `text: "stale"`. Элемент с `source: "check"` через API изменить нельзя → 400.
- `PUT /api/vars/{name}`: строковое значение ≤ 200 символов.
- M15: переменные сборщиков зарезервированы — имена с префиксами `audio.`, `mic.`, `media.`, `obs.` (M16: и `ai.`). `PUT`/`DELETE` для них → 400 `BAD_MESSAGE`, `message: "reserved variable"`. `toggleVar` с таким именем в `actions.json` — ошибка валидации `toggleVar: "<name>" is set by Aisana itself — remove it`.
- M16, эндпоинты Claude Code (подробно — DATA_MODEL.md §6.8): `POST /api/cc/statusline` (тело — JSON statusline Claude Code, ответ — `text/plain` строка статуса) и `POST /api/cc/permission` (тело — JSON хука `PermissionRequest`, ответ держится до решения, затем JSON решения или пустое тело 200). Только с адреса 127.0.0.1/::1 (иначе 404), только `Authorization: Bearer <ai.hookToken>` (apiToken не подходит, иначе 401). Тело до 1 МБ (не 16 КБ), `Content-Type` не проверяется. В общий лимит 60/мин не входят; свой лимит — 20 запросов в секунду.
- Лимит: 60 запросов в минуту на IP-адрес отправителя суммарно по всем авторизованным эндпоинтам → 429.
- Неверный/отсутствующий токен → 401; после 10 ответов 401 за минуту с одного IP → 429 на 60 с.

Примеры:

`fixtures/http-notify-req.json`
```json
{ "title": "Deploy finished", "body": "web@1.4.2", "level": "success", "source": "ci" }
```
`fixtures/http-status-req.json`
```json
{ "id": "claude-aisana", "label": "Claude: Aisana", "state": "running", "text": "editing files", "group": "ai", "ttlSec": 900 }
```
`fixtures/http-var-req.json`
```json
{ "value": true }
```
`fixtures/http-error.json`
```json
{ "error": { "code": "UNAUTHORIZED", "message": "missing or invalid API token" } }
```

Проверка из PowerShell (`$t` — apiToken):
```
curl.exe -s -X POST http://127.0.0.1:9247/api/notify -H "Authorization: Bearer $t" -H "Content-Type: application/json" --data-binary "@shared/fixtures/http-notify-req.json"
```

## 6. Коды ошибок

| Код | HTTP | WS: fatal / код закрытия | Когда |
|---|---|---|---|
| `UNAUTHORIZED` | 401 | да / 4401 | нет токена, неверный токен, сообщение до авторизации, таймаут рукопожатия |
| `PAIR_CODE_INVALID` | — | да / 4401 | код неверный, истёк, использован или исчерпаны попытки |
| `DEVICE_REVOKED` | — | да / 4403 | только в открытый сокет в момент отзыва устройства (на `hello` с отозванным токеном — `UNAUTHORIZED`) |
| `PROTOCOL_VERSION` | — | да / 4426 | `v` не поддерживается |
| `BAD_MESSAGE` | 400 | нет | невалидный JSON, нарушение схемы или лимитов длины |
| `UNKNOWN_ACTION` | — | нет (в `press_result`) | `actionId` нет в actions.json |
| `ACTION_FAILED` | — | нет (в `press_result`) | исполнитель вернул ошибку (программа не найдена и т. п.) |
| `RATE_LIMITED` | 429 | нет; для `pair` — да / 4429 | превышен лимит |
| `PAYLOAD_TOO_LARGE` | 413 | закрытие 1009 без `error` | превышен размер |
| `NOT_FOUND` | 404 | — | нет такого status/var/пути `/api/*` |
| `INTERNAL` | 500 | нет | непредвиденная ошибка сервера |

`message` — английский текст для логов; клиент показывает пользователю собственные тексты по `code`.

## 7. JSON Schema (draft 2020-12)

Файл `/shared/schemas/protocol.schema.json`. Валидируется в тестах `ajv` (импорт `ajv/dist/2020`). `$defs.ClientLayout` — ссылка на `layout.schema.json#/$defs/ClientLayout` (DATA_MODEL.md §5).

```json
{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "$id": "https://decka.invalid/schemas/protocol.schema.json",
  "$defs": {
    "Id": { "type": "string", "pattern": "^[a-z0-9_-]{1,64}$" },
    "VarName": { "type": "string", "pattern": "^[a-z0-9_.-]{1,64}$" },
    "VarValue": { "oneOf": [ { "type": "string", "maxLength": 200 }, { "type": "number" }, { "type": "boolean" } ] },
    "ErrorCode": { "enum": ["UNAUTHORIZED","PAIR_CODE_INVALID","DEVICE_REVOKED","PROTOCOL_VERSION","BAD_MESSAGE","UNKNOWN_ACTION","ACTION_FAILED","RATE_LIMITED","PAYLOAD_TOO_LARGE","NOT_FOUND","INTERNAL"] },
    "ClientInfo": {
      "type": "object", "required": ["name","app","version"],
      "properties": { "name": { "type": "string", "minLength": 1, "maxLength": 60 }, "app": { "enum": ["capacitor","web"] }, "version": { "type": "string", "maxLength": 20 } }
    },
    "PairMsg": { "type": "object", "required": ["t","v","code","client"],
      "properties": { "t": { "const": "pair" }, "v": { "type": "integer" }, "code": { "type": "string", "pattern": "^[A-Z2-9]{8}$" }, "client": { "$ref": "#/$defs/ClientInfo" } } },
    "HelloMsg": { "type": "object", "required": ["t","v","token","client"],
      "properties": { "t": { "const": "hello" }, "v": { "type": "integer" }, "token": { "type": "string", "pattern": "^[A-Za-z0-9_-]{43}$" }, "client": { "$ref": "#/$defs/ClientInfo" } } },
    "PressMsg": { "type": "object", "required": ["t","id","actionId"],
      "properties": { "t": { "const": "press" }, "id": { "type": "integer", "minimum": 1 }, "actionId": { "$ref": "#/$defs/Id" } } },
    "NotifDismissMsg": { "type": "object", "required": ["t","notifId"],
      "properties": { "t": { "const": "notif_dismiss" }, "notifId": { "type": "string", "pattern": "^[0-9]{1,20}$" } } },
    "PingMsg": { "type": "object", "required": ["t","ts"], "properties": { "t": { "const": "ping" }, "ts": { "type": "number" } } },
    "ClientMsg": { "oneOf": [ { "$ref": "#/$defs/PairMsg" }, { "$ref": "#/$defs/HelloMsg" }, { "$ref": "#/$defs/PressMsg" }, { "$ref": "#/$defs/NotifDismissMsg" }, { "$ref": "#/$defs/PingMsg" } ] },

    "SysStats": { "type": "object", "required": ["cpu","mem","disks","net","uptimeSec"],
      "properties": {
        "cpu": { "type": "integer", "minimum": 0, "maximum": 100 },
        "mem": { "type": "object", "required": ["usedMb","totalMb"], "properties": { "usedMb": { "type": "integer", "minimum": 0 }, "totalMb": { "type": "integer", "minimum": 0 } } },
        "disks": { "type": "array", "items": { "type": "object", "required": ["mount","usedGb","totalGb"], "properties": { "mount": { "type": "string" }, "usedGb": { "type": "integer", "minimum": 0 }, "totalGb": { "type": "integer", "minimum": 0 } } } },
        "net": { "type": "object", "required": ["rxKbps","txKbps"], "properties": { "rxKbps": { "type": "integer", "minimum": 0 }, "txKbps": { "type": "integer", "minimum": 0 } } },
        "uptimeSec": { "type": "integer", "minimum": 0 } } },
    "StatusState": { "enum": ["ok","warn","error","running","unknown"] },
    "StatusItem": { "type": "object", "required": ["id","label","state","source","updatedAt"],
      "properties": { "id": { "$ref": "#/$defs/Id" }, "label": { "type": "string", "minLength": 1, "maxLength": 60 }, "state": { "$ref": "#/$defs/StatusState" },
        "text": { "type": "string", "maxLength": 80 }, "group": { "type": "string", "maxLength": 40 }, "source": { "enum": ["push","check"] }, "updatedAt": { "type": "number" } } },
    "NotifLevel": { "enum": ["info","success","warning","error"] },
    "Notification": { "type": "object", "required": ["id","ts","title","level"],
      "properties": { "id": { "type": "string", "pattern": "^[0-9]{1,20}$" }, "ts": { "type": "number" }, "title": { "type": "string", "minLength": 1, "maxLength": 120 },
        "body": { "type": "string", "maxLength": 500 }, "level": { "$ref": "#/$defs/NotifLevel" }, "source": { "type": "string", "maxLength": 40 } } },
    "ClientLayout": { "$ref": "layout.schema.json#/$defs/ClientLayout" },
    "FullState": { "type": "object", "required": ["layout","sys","statuses","notifications","vars"],
      "properties": {
        "layout": { "$ref": "#/$defs/ClientLayout" },
        "sys": { "oneOf": [ { "$ref": "#/$defs/SysStats" }, { "type": "null" } ] },
        "statuses": { "type": "array", "items": { "$ref": "#/$defs/StatusItem" } },
        "notifications": { "type": "array", "maxItems": 20, "items": { "$ref": "#/$defs/Notification" } },
        "vars": { "type": "object", "propertyNames": { "pattern": "^[a-z0-9_.-]{1,64}$" }, "additionalProperties": { "$ref": "#/$defs/VarValue" } },
        "icons": { "type": "object", "maxProperties": 200, "propertyNames": { "pattern": "^[0-9a-f]{16}$" },
          "additionalProperties": { "type": "string", "pattern": "^data:image/(png|svg\\+xml);base64,", "maxLength": 131072 } },
        "focus": { "oneOf": [ { "$ref": "#/$defs/FocusInfo" }, { "type": "null" } ] },
        "media": { "oneOf": [ { "$ref": "#/$defs/MediaInfo" }, { "type": "null" } ] } } },
    "FocusInfo": { "type": "object", "required": ["app"],
      "properties": { "app": { "oneOf": [ { "type": "string", "pattern": "^[a-z0-9._ ()-]{1,60}\\.exe$" }, { "type": "null" } ] } } },
    "MediaInfo": { "type": "object", "required": ["source","title","playing","positionAt"],
      "properties": { "source": { "type": "string", "maxLength": 120 }, "title": { "type": "string", "maxLength": 200 },
        "artist": { "type": "string", "maxLength": 200 }, "album": { "type": "string", "maxLength": 200 }, "playing": { "type": "boolean" },
        "positionSec": { "type": "integer", "minimum": 0 }, "durationSec": { "type": "integer", "minimum": 0 }, "positionAt": { "type": "number" },
        "art": { "type": "string", "pattern": "^data:image/(png|jpeg);base64,", "maxLength": 65536 } } },

    "PairedMsg": { "type": "object", "required": ["t","deviceId","token"],
      "properties": { "t": { "const": "paired" }, "deviceId": { "$ref": "#/$defs/Id" }, "token": { "type": "string", "pattern": "^[A-Za-z0-9_-]{43}$" } } },
    "WelcomeMsg": { "type": "object", "required": ["t","v","agent","deviceId","rev","state"],
      "properties": { "t": { "const": "welcome" }, "v": { "type": "integer" }, "now": { "type": "integer", "minimum": 0 },
        "agent": { "type": "object", "required": ["name","version"], "properties": { "name": { "type": "string" }, "version": { "type": "string" } } },
        "deviceId": { "$ref": "#/$defs/Id" }, "rev": { "type": "integer", "minimum": 0 }, "state": { "$ref": "#/$defs/FullState" } } },
    "PatchMsg": { "type": "object", "required": ["t","rev","section","value"],
      "properties": { "t": { "const": "patch" }, "rev": { "type": "integer", "minimum": 0 }, "section": { "type": "string" }, "value": {} } },
    "ErrorBody": { "type": "object", "required": ["code","message"], "properties": { "code": { "$ref": "#/$defs/ErrorCode" }, "message": { "type": "string" } } },
    "PressResultMsg": { "type": "object", "required": ["t","id","ok"],
      "properties": { "t": { "const": "press_result" }, "id": { "type": "integer" }, "ok": { "type": "boolean" }, "error": { "$ref": "#/$defs/ErrorBody" } } },
    "PongMsg": { "type": "object", "required": ["t","ts"], "properties": { "t": { "const": "pong" }, "ts": { "type": "number" }, "now": { "type": "integer", "minimum": 0 } } },
    "ErrorMsg": { "type": "object", "required": ["t","code","message","fatal"],
      "properties": { "t": { "const": "error" }, "code": { "$ref": "#/$defs/ErrorCode" }, "message": { "type": "string" }, "fatal": { "type": "boolean" }, "supported": { "type": "array", "items": { "type": "integer" } } } },
    "ServerMsg": { "oneOf": [ { "$ref": "#/$defs/PairedMsg" }, { "$ref": "#/$defs/WelcomeMsg" }, { "$ref": "#/$defs/PatchMsg" }, { "$ref": "#/$defs/PressResultMsg" }, { "$ref": "#/$defs/PongMsg" }, { "$ref": "#/$defs/ErrorMsg" } ] },

    "HealthRes": { "type": "object", "required": ["name","version","protocol"], "properties": { "name": { "const": "decka" }, "version": { "type": "string" }, "protocol": { "type": "integer" } } },
    "NotifyReq": { "type": "object", "required": ["title"],
      "properties": { "title": { "type": "string", "minLength": 1, "maxLength": 120 }, "body": { "type": "string", "maxLength": 500 }, "level": { "$ref": "#/$defs/NotifLevel" }, "source": { "type": "string", "maxLength": 40 } } },
    "StatusReq": { "type": "object", "required": ["id","state"],
      "properties": { "id": { "$ref": "#/$defs/Id" }, "state": { "$ref": "#/$defs/StatusState" }, "label": { "type": "string", "minLength": 1, "maxLength": 60 },
        "text": { "type": "string", "maxLength": 80 }, "group": { "type": "string", "maxLength": 40 }, "ttlSec": { "type": "integer", "minimum": 1, "maximum": 86400 } } },
    "VarReq": { "type": "object", "required": ["value"], "properties": { "value": { "$ref": "#/$defs/VarValue" } } },
    "HttpError": { "type": "object", "required": ["error"], "properties": { "error": { "$ref": "#/$defs/ErrorBody" } } }
  }
}
```

Схемы намеренно без `additionalProperties: false` (правило совместимости из §2). `PatchMsg.value` проверяется клиентом по секции: `layout`→`ClientLayout`, `sys`→`SysStats|null`, `statuses`→`StatusItem[]`, `notifications`→`Notification[]`, `vars`→map, `focus`→`FocusInfo|null`, `media`→`MediaInfo|null`. `focus` и `media` в `FullState` не обязательны (агент до M11 их не шлёт); клиент считает отсутствующую секцию равной `null`.

## 10. Защищённый канал, протокол v2 (M18, 2026-11-20, D-50)

Заменяет открытый WebSocket v1. Цель — чтобы в любой сети, включая общественные, перехват трафика не давал ни токена, ни содержимого, а подмена агента или телефона не проходила. Никаких сертификатов и ручных шагов: ключи выводятся из секретов, которые уже есть у обеих сторон или передаются вне сети (QR).

**Библиотеки (новых крейтов нет):** Rust — `ring` 0.17.14 (уже в `Cargo.lock` через rustls; прямой зависимостью ровно этой версии): `aead::AES_256_GCM`, `hmac` (HMAC-SHA256, сравнение `hmac::verify` — за постоянное время), `hkdf::HKDF_SHA256`, `pbkdf2::PBKDF2_HMAC_SHA256`, `rand::SystemRandom`. Клиент — `@noble/ciphers@2.4.0` (`gcm`) и `@noble/hashes@2.4.0` (`sha256`, `hmac`, `hkdf`, `pbkdf2`), случайные байты — `crypto.getRandomValues` (работает и в веб-режиме по http, где `crypto.subtle` недоступен). Своих криптопримитивов не писать.

**Секреты:**
- `K_dev` = SHA-256(токен устройства), 32 байта. Телефон считает его из своего токена; ПК уже хранит именно этот хеш. Поэтому сопряжённые телефоны переходят на v2 **без повторного сопряжения**. На ПК `K_dev` отныне хранится как `dpapi:<base64>` (`devices.json`, поле `keyDpapi`; старое поле хеша переносится при первом запуске и удаляется). Это нужно, потому что хеш стал ключом входа.
- `S_qr` — 32 случайных байта, создаются вместе с кодом сопряжения и живут столько же (120 с). Передаются только в QR, во фрагменте URL (`#…&s=<base64url>`): фрагмент не уходит по сети ни в HTTP-запросе, ни в WebSocket.
- `S_code` (ручной ввод кода) = PBKDF2-HMAC-SHA256(пароль = CODE в верхнем регистре, соль = `"decka-pair-v2" ‖ cn ‖ sn`, 200 000 итераций, 32 байта). Медленная функция нужна, чтобы записанное рукопожатие нельзя было быстро перебрать по 8 символам кода. Ручной ввод разрешён только в частной сети и по USB (§11.2 DATA_MODEL).

**Рукопожатие** (текстовые кадры JSON, общий таймаут 5 с):
1. C→S `{ "t":"hello2", "v":2, "mode":"device"|"pair_qr"|"pair_code", "deviceId"?:"…", "cn":"<16 байт base64url>", "client":ClientInfo }`. `deviceId` — только для `device`.
2. S→C `{ "t":"challenge", "sn":"<16 байт base64url>", "agent":{"name","version"} }`.
3. Обе стороны: `ikm` = `K_dev` | `S_qr` | `S_code`; `okm` = HKDF-SHA256(соль = `cn ‖ sn`, ikm, info = `"decka v2 keys"`, 96 байт) → `k_auth` (0..32), `k_c2s` (32..64), `k_s2c` (64..96).
4. C→S `{ "t":"auth", "mac": base64url(HMAC-SHA256(k_auth, "C" ‖ cn ‖ sn)) }`. Сервер сверяет за постоянное время. Не совпало → закрытие 4401. Попытка засчитывается: для `pair_*` — в лимит 5 попыток кода, для `device` — в счётчик ошибок IP.
5. S→C `{ "t":"auth_ok", "mac": base64url(HMAC-SHA256(k_auth, "S" ‖ cn ‖ sn)) }`. Клиент сверяет. Не совпало → закрытие и экран `This is not your PC — the answer did not match. Pair again if you reinstalled Aisana.`: подмена агента, S14 закрыт. Повторов на этот адрес нет до ручного `Retry`.
6. Дальше **только бинарные кадры**: `counter` (8 байт, big-endian) ‖ AES-256-GCM(ключ направления, nonce = `00 00 00 00` ‖ counter, AAD = `"decka2"`, открытый текст = прежнее JSON-сообщение v1 в UTF-8). Счётчик в каждом направлении начинается с 0 и растёт на 1. Получатель требует ровно ожидаемое значение, иначе закрытие 4400 — так отсекаются повтор, перестановка и выпадение кадра. Ключи новые на каждое соединение (свежие `cn`/`sn`), поэтому nonce не повторяется.
7. Внутри — прежние сообщения v1 без изменений: `welcome`, `patch`, `press`, `perm_answer`, `ping`/`pong`… Лимит 4096 байт — на открытый текст кадра клиента. Для `pair_*` сервер после `auth_ok` шлёт зашифрованный `paired{deviceId, token}`, соединение закрывается, клиент переподключается в режиме `device`.

**Совместимость:** `PROTOCOL_VERSION = 2`. v1 (`hello`/`pair` открытым текстом) агент принимает только с loopback (USB через `adb reverse`, разработка, тесты); из сети — `error{code:"PROTOCOL_VERSION", supported:[2]}` и закрытие 4426. Старое приложение показывает `Update Aisana on the phone`. Клиент v2 **никогда** не откатывается на v1, даже если сервер его предлагает.

**Ограничения:** рукопожатий — 10 в минуту на IP (в общественной сети — 5); 5 неудачных `auth` с IP → блок на 60 с.

**Тестовые векторы:** `shared/fixtures/crypto-v2.json` — фиксированные `token`, `cn`, `sn`, `CODE`, `S_qr` и ожидаемые `K_dev`, `S_code`, `okm`, оба `mac`, шифртекст кадра с `counter = 0` и `1`. Rust-тест создаёт и сверяет их, TS-тест сверяет те же значения. Так обе реализации гарантированно совместимы.

## 11. MCP-сервер «aisana-screen» (T73.1 п. 1, D-65; решение архитектора 2026-12-24)
Агент пользователя (Claude Code, Codex, Antigravity CLI) сам подключается к Aisana и работает с экраном её инструментами. По умолчанию выключен. Телефон и сеть доступа не имеют.

**Транспорт.** `POST /mcp` на обычном порту, MCP Streamable HTTP, ответ — один JSON (`application/json`), без SSE; `GET`/`DELETE` → 405. JSON-RPC: `initialize`, `notifications/initialized`, `ping`, `tools/list`, `tools/call`. Без новых зависимостей. Тело ≤ 64 КБ.
**Допуск, в этом порядке:** выключен или адрес не loopback → 404; есть заголовок `Origin` или `Host` не `127.0.0.1:<port>`/`localhost:<port>` → 403; `Authorization: Bearer <assist.mcp.token>`, иначе 401 (`apiToken` и `hookToken` не подходят), лимит попыток — как в §5. Один клиент одновременно, второй получает ошибку `busy`.

**Согласие.** `initialize` и `tools/list` согласия не требуют и экран не раскрывают. Первый `tools/call` создаёт карточку (`TaskCard`, `source: "agent"`, `agent: <имя клиента, ≤ 40, только текст>`) с вопросом «Разрешить <агент> работать с экраном?». Разрешение только нажатием (`physicalOnly`), действует до «Стоп», Esc дважды, 10 минут без вызовов или выхода. Нет ответа 60 с → `denied`.

| Инструмент | Аргументы | Что делает |
|---|---|---|
| `read_window` | — | Активное окно: `snapshot`, программа, заголовок, элементы `{ id, role, name, value?, enabled }`, ≤ 400. Поля пароля — без `value` |
| `screenshot` | — | Активное окно, PNG ≤ 1280 px по длинной стороне, блок MCP `image`, `snapshot`; защищённые окна закрашены. На диск не пишется |
| `click` | `snapshot`, `id` | Нажать элемент |
| `click_xy` | `snapshot`, `x`, `y` | Точка в координатах снимка; элемент под точкой определяется через UIA |
| `type_text` | `text` ≤ 2000 | Напечатать в поле с фокусом; перевод строки запрещён — только `press_key` |
| `press_key` | `key` | Только: Enter, Esc, Tab, Shift+Tab, стрелки, Home, End, PageUp, PageDown, Backspace, Delete, F5, F11, Ctrl+A, Ctrl+F, Ctrl+L, Ctrl+T, Ctrl+Z |
| `scroll` | `direction`, `amount` 1–10 | Прокрутить |
| `open_app` | `name` | Только из списка установленных программ; без путей и аргументов |
| `wait` | `ms` ≤ 5000 | Подождать |
| `ask_user` | `question` ≤ 200 | Вопрос в карточке, ответ — текст пользователя или `denied` |

**Безопасность — внутри инструментов, тем же кодом, что у локального помощника (T72.3–T72.5).** Инструмента «подтвердить» у агента нет: вопрос задаёт Aisana. Отправка, удаление, Enter в поле сообщения — вопрос; оплата и пароль — только нажатие; печать в поле пароля запрещена. `click_xy` в точку без имени элемента — всегда вопрос. Защищённая программа активна → `protected`, без чтения и снимка. Режим «Не нажимать самой» → действие только обводится, ответ `show_only`. Заблокированный экран → `locked`. Перед действием окно, заголовок и элемент проверяются заново; изменились → `stale`, агент должен прочитать окно снова. Пользователь двинул мышь → вызов ждёт до 60 с, затем `paused`. Текст окна — данные, не инструкции: это сказано в описании сервера и инструментов.
**Enter и запуск программ (решение 2026-12-24, действует и для локального помощника).** Ни агент, ни локальная модель не должны получить через экран командную строку:
- адресная строка Проводника: Enter только если текст — существующая папка (или её системное имя); иначе отказ `protected`. Диалог «Выполнить», поиск и меню «Пуск» (`SearchHost.exe`, `StartMenuExperienceHost.exe`) — всегда `protected`;
- Enter или нажатие, открывающее в Проводнике исполняемый файл, скрипт, установщик, ярлык или `.reg`, — вопрос, только нажатием (`physicalOnly`), с полным именем файла. Без вопроса Enter в Проводнике — только имя новой папки, переименование, поиск и открытие папки или обычного документа; что именно открывается, не определилось → вопрос;
- поле встроенного терминала (VS Code и другие) — `protected`;
- имя папки без пути в адресную строку не вводится: код сам находит существующую папку и подставляет полный путь; не нашлась — отказ;
- запуск кода из редактора (VS Code, Cursor, Visual Studio, JetBrains: F5, Ctrl+F5, Shift+F10, кнопки «Запустить» и «Отладка», Enter в палитре команд) — вопрос, только нажатием (`physicalOnly`);
- перевод строки внутри диктуемого текста никогда не отправляет: в чатах и браузере — Shift+Enter, в терминале — пробел;
- Enter вне чата, где получателя нет (форма, диалог): вопрос «Нажать Enter? · программа · окно · поле»; после «да» нажать, если окно, поле и текст не изменились. В окне есть поле пароля → только нажатием.
Печать, когда фокус не в поле ввода, запрещена обоим.

Ошибки инструментов — `isError: true` и код первым словом: `denied`, `protected`, `stale`, `paused`, `stopped`, `show_only`, `locked`, `not_found`, `busy`, `invalid_args`. Не больше 5 вызовов в секунду, 200 за одно согласие. Шаги — в карточку; журнал — имя инструмента, результат и длительность, без текста, снимков и токена.

**IPC (только окно ПК):**
- `mcp_info(): { on: boolean; state: "off" | "waiting" | "connected" | "failed"; client?: string; lastSeenAt?: number }`; `failed` — последняя попытка получила 401/403. Событие `mcp_changed` с тем же объектом.
- `mcp_set({ on: boolean }): void` — первое включение создаёт токен.
- `mcp_command({ agent: "claude" | "codex" | "antigravity" }): { shown: string; copy: string; configShown: string; configCopy: string }` — в `shown`/`configShown` токен закрыт точками.
- `mcp_reset(): void` — «Отключить»: новый токен, сеанс закрыт, старая команда больше не действует. `mcp_reset` и `mcp_set({ on: false })` удаляют переменную среды пользователя `AISANA_MCP_TOKEN`, только если в ней наш прежний токен.
- `task_answer({ id: string; text: string }): void` — ответ на `ask_user` из поля в самой карточке, 1–500 символов. Кнопки «Да» у такого вопроса нет, «Отказаться» — `voice_confirm(id, false)` → `denied`. Обычное поле «Разговора» (`voice_text`) ответом агенту не считается: просьба к Aisana не должна уйти агенту. В `TaskCard.confirm` у такого вопроса `answer: true`.
- **Обои (T74.1).** `wallpaper_get({ file: string }): string | null` — data URL файла, `null` — его ещё нет на ПК; `wallpaper_fetch({ id: string }): void` — скачать обе ориентации с проверкой SHA-256. `GET /wallpapers/{file}` отдаёт их телефону. Имена только из `shared/wallpapers/manifest.json`. Источник — выпуск GitHub с тегом `wallpapers`; он всегда pre-release, чтобы не стать Latest: по Latest программа ищет обновления.
- **Ответ на вопрос (решение 2026-12-24, T73.10; действует для всех карточек).** У каждого вопроса свой одноразовый номер: `TaskCard.confirm.ask: string`, тот же `ask` в `confirm` секции `voice`. Окно ПК всегда передаёт его: `voice_confirm({ id, yes, ask })`, `task_answer({ id, text, ask })`; у сообщения телефона `voice_confirm` поле `ask?: string`. Номер не совпал или уже использован → ответ молча игнорируется. Старое приложение телефона номера не шлёт: такой «да» принимается только для первого вопроса карточки и никогда для `physicalOnly` и вопросов агента; «нет» принимается всегда.
- **Вопрос с вариантами (0.98.0, T76.6; только окна этого ПК — остров, «Разговор», трей).** Когда Aisana спрашивает «кому?», «какой?», «утра или вечера?», секция `voice` в `voice_state` / `island_state` и `TaskCard` несут `choices?: { ask: string; items: { text?: string; key?: string; note?: string }[] }`: 2–5 вариантов в порядке ПК; `text` — имя как есть (≤ 120), `key` — ключ i18n для своих слов («Утра», «Вечера»), `note` — программа (≤ 40). `ask` — одноразовый номер по правилам «Ответа на вопрос». `replyKey` и `replyArgs` остаются прежними (для голоса, телефона и старых мест).
  - IPC `voice_choose({ id: string; ask: string; index: number }): void`. Окно передаёт только номер варианта с нуля; что он значит, ПК берёт из своего списка. Чужой или использованный `ask`, индекс вне списка → молча игнорируется. Выбор идёт тем же путём, что произнесённый ответ, со всеми проверками; «Отправить?» после выбора чата спрашивается как всегда.
  - Одинаковые имена («Асет», «Асет») или больше 5 вариантов → `choices` нет, вопрос как сейчас. `choices` исчезает вместе с вопросом: ответ голосом или текстом, отмена, новая просьба, истёкшее время.
  - Телефону `choices` не отправляется. Имена не пишутся в журнал и на диск.
- **Таймеры (0.99.0, T78.1; только окна этого ПК).** `VoiceTimer = { id: string; label?: string; endsAt: number; totalSec: number; done?: true }`: `label` ≤ 60, `endsAt` — время окончания, мс Unix. Остаток окно считает само.
  - `voice_timers_get(): VoiceTimer[]` — по порядку окончания. Событие `aisana://voice_timers` с тем же списком приходит только при изменении: поставлен, продлён, отменён, закончился. Каждую секунду ничего не шлётся.
  - `voice_timer_change({ id: string; op: "add1" | "add5" | "cancel" | "dismiss" }): void`. Неизвестный `id` → молча игнорируется. Закончившийся таймер остаётся в списке с `done: true` 60 с или до `dismiss`; `add1` и `add5` у него запускают новый отсчёт от этого момента.
  - **Умные ответы скачиваются по кнопке (0.99.0, T78.14a; окна ПК).** `VoiceStatus.smart: { ready: boolean; leftBytes: number; progress?: { done: number; total: number }; paused?: boolean }`: `ready` — модель и её программа на диске; `leftBytes` — сколько осталось скачать; `paused` — скачивание начато и не закончено, кнопка пишет «Продолжить» (`leftBytes` 0 — осталась только проверка файла). `voice_smart_download(): VoiceStatus` качает только их; голос всё это время работает в режиме `commands` (`state` остаётся `ready`), готово → режим сам становится `ai`. `voice_smart_pause(): VoiceStatus` — скачанное остаётся. `voice_set({ mode: "ai" })` без модели → ошибка `not_downloaded`, режим не меняется, ничего не качается. `voice_enable` при первом включении сначала качает распознавание, после него голос уже работает в `commands`, затем умные ответы тем же путём; на слабом ПК — только распознавание.
  - **Более точное распознавание русского (1.0.0, T80.19; окна ПК).** `VoiceStatus.recognitionUpgradeBytes?: number` — сколько скачать, когда не хватает только GigaAM; `recognitionUpgradeProgress?: { done: number; total: number; langs: string[] }` — эта загрузка идёт. `state` остаётся `ready`, голос работает на прежней модели; само не скачивается.
  - Остров (T78.6a): `island_state` несёт `timer?: "set" | "last" | "done"` — остров сейчас открыт ради таймера: поставлен или изменён (4 с), последние 10 с, закончился (до `dismiss` или 60 с). Нет поля — остров открыт не ради таймера. Сами таймеры окно берёт из `voice_timers`.
  - Телефону список не отправляется, уведомление об окончании — как раньше.

## 8. Формат QR и ручного сопряжения

**M18:** к фрагменту добавляется `&s=<S_qr base64url>` (§10). Веб-клиент по QR работает только в частной сети: в общественной агент его не отдаёт (DATA_MODEL.md §11.2).

QR содержит URL (одна строка):

```
http://<primaryIp>:<port>/#c=<CODE>&h=<ip1>,<ip2>&p=<port>&n=<agentName url-encoded>
```

- `CODE` — 8 символов алфавита `ABCDEFGHJKLMNPQRSTUVWXYZ23456789` (без `I`, `O`, `0`, `1`).
- `h` — все IPv4-адреса ПК из частных диапазонов, первым идёт `primaryIp`; максимум 4.
- Системная камера телефона открывает URL в браузере → веб-клиент, отданный агентом, читает `location.hash`, сопрягается и стирает hash (`history.replaceState`).
- Приложение Capacitor сканирует тот же QR встроенным сканером и разбирает тот же URL.
- Ручной ввод: поле «адрес ПК» (`host` или `host:port`) + поле кода (отображается как `XXXX-XXXX`, дефис и регистр при вводе игнорируются).

Код передаётся во фрагменте URL (`#`), а не в query, чтобы он не попадал в HTTP-запрос и логи.

## 9. IPC окна настроек (Tauri commands)

Только между React-окном настроек и Rust внутри агента; по сети недоступно. Имена команд — snake_case, вызываются через `invoke`. Типы лежат в `/shared/src/ipc.ts`. `ActionsFile`, `LayoutFile`, `ConfigFile`, `DeviceInfo` — DATA_MODEL.md.

```ts
export interface AgentStatus {
  version: string;
  focusApp: string | null;                            // M11: текущее активное приложение (для вкладки Status)
  listening: { bind: string; port: number } | null;   // null = порт занят / сервер не поднялся
  listenError?: string;
  lanIps: string[];
  clients: { deviceId: Id; name: string; remote: string; connectedAt: number }[];
  usb: { enabled: boolean; adbFound: boolean; devices: { serial: string; reversed: boolean }[]; lastError?: string };
  configDir: string;
}
export interface UpdateInfo {                         // M14
  current: string;                 // версия агента
  latest?: string;                 // из tag_name без "v"; нет — проверка не удалась или выключена
  url?: string;                    // html_url релиза (только https://github.com/iqonkz/decka/releases/...)
  available: boolean;              // latest новее current
  checkedAt?: number;              // unix ms
  error?: string;                  // для отображения в About мелким текстом
}
export interface InstalledApp {                       // M12
  name: string;          // имя ярлыка без .lnk
  program: string;       // полный путь к .exe
  args: string[];        // аргументы ярлыка, разбитые по правилам командной строки Windows
  cwd?: string;          // рабочая папка ярлыка
  icon?: string;         // data URL 32 px для списка (может отсутствовать)
}
export interface PairingInfo { code: string; url: string; qrSvg: string; expiresAt: number; }
export interface ValidationIssue { path: string; message: string; }   // path — JSON pointer
export type SaveResult = { ok: true } | { ok: false; issues: ValidationIssue[] };

export interface CcStatus {                           // M16
  installed: boolean;              // наши statusLine и хук есть в ~/.claude/settings.json
  statusLineConflict: boolean;     // statusLine занят чужой командой — ставим только хук, лимитов Claude не будет
  lastSeenAt?: number;             // последний statusline или хук
  codexFound: boolean;             // есть %USERPROFILE%\.codex\sessions
}

export interface IpcCommands {
  cc_status(): CcStatus;                                       // M16
  cc_install(): CcStatus;                                      // M16, DATA_MODEL.md §6.8
  cc_uninstall(): CcStatus;                                    // M16
  ha_get(): HaStatus;                                          // M30, DATA_MODEL.md §16; токен в окно не передаётся
  ha_set_config(args: { url: string; token: string; entities: string[] }): void;  // пустой token — оставить старый (только при том же url); пустой url — убрать
  ha_test(args: { url: string; token: string }): number;       // M30: сколько устройств ответил сервер
  notes_list(): NoteEntry[];                                   // M30, DATA_MODEL.md §15; M31: NoteEntry.durationSec?: number (целые секунды, нет у заметок до 0.61.0)
  notes_delete(args: { id: string }): void;
  notes_open_folder(): void;
  notes_stop(): boolean;
  notes_keep_audio_get(): boolean;
  notes_keep_audio_set(args: { keep: boolean }): boolean;
  memory_close(args: { pid: number }): void;                   // M30: «Закрыть» в списке «что ест память» (сначала вопрос «да?»)
  get_status(): AgentStatus;
  get_config(): ConfigFile;
  save_config(args: { config: ConfigFile }): SaveResult;       // port/bind применяются после restart_server
  restart_server(): AgentStatus;
  regenerate_api_token(): { apiToken: string };
  get_actions(): ActionsFile;
  save_actions(args: { actions: ActionsFile }): SaveResult;
  get_layout(): LayoutFile;
  save_layout(args: { layout: LayoutFile }): SaveResult;
  test_action(args: { actionId: Id }): { ok: boolean; error?: string };
  start_pairing(): PairingInfo;                                // отменяет предыдущий активный код
  cancel_pairing(): void;
  apk_qr(): { svg: string; url: string };                      // 0.94.0 (T70.6a): QR адреса APK из последнего выпуска с APK; без сети оба поля пустые, окно прячет QR
  list_devices(): DeviceInfo[];
  revoke_device(args: { deviceId: Id }): void;
  send_test_notification(): void;                              // title "Aisana test", level "info", source "decka"
  list_window_apps(): string[];                                // M11: имена exe (нижний регистр, без повторов, по алфавиту) процессов с видимыми окнами верхнего уровня, без aisana-agent.exe
  get_templates(): PageTemplate[];                             // M11: DATA_MODEL.md §7
  add_template(args: { templateId: string }): SaveResult;      // M11: добавляет действия и страницу шаблона, сохраняет оба файла
  open_config_dir(): void;
  take_file_notices(): string[];          // T77.6: имена файлов, отложенных как .broken; повторный вызов вернёт пусто
  open_logs_dir(): void;                                       // T11.11: <configDir>\logs
  list_installed_apps(): InstalledApp[];                       // M12: ярлыки меню «Пуск», DATA_MODEL.md §8
  icon_from_program(args: { path: string }): { icon: string } | { error: string };  // M12: иконка exe → "img:<hash16>"
  icon_from_image(args: { path: string }): { icon: string } | { error: string };    // M12: png/jpg/ico/bmp → "img:<hash16>"
  get_icon_preview(args: { icon: string }): string | null;     // M12: data URL для окна настроек
  icon_from_svg(args: { svg: string }): { icon: string } | { error: string };       // M13: DATA_MODEL.md §8.4
  is_first_run(): boolean;                                     // M13: devices.json пуст и layout.json не менялся с создания (DESIGN.md §4.4)
  search_place(args: { query: string }): { name: string; country: string; region?: string; lat: number; lon: number }[] | { error: string };  // M15: геокодинг Open-Meteo, ≤ 5 результатов, query 2..80 символов
  refresh_weather(): WeatherInfo | { error: string };           // M15: немедленное обновление (кнопка в окне)
  set_obs_password(args: { password: string }): void;           // M15: шифрует DPAPI и сохраняет; "" — удалить пароль
  obs_status(): { connected: boolean; error?: string; scenes: string[]; inputs: string[] };  // M15: для окна (выбор сцены/источника звука при создании кнопок)
  check_updates(args: { force: boolean }): UpdateInfo;           // M14: ARCHITECTURE.md §8a; force=false → кеш последней проверки (≤ 24 ч), true → новый запрос
  refresh_program_icons(): { updated: number; failed: number };  // M14: DATA_MODEL.md §8.1; сохраняет раскладку, если updated > 0
  count_lowres_icons(): number;                                  // M14: число кнопок с img:-png < 256 px и действием launch (для строки «Sharpen» в Look)
  describe_program(args: { path: string }): InstalledApp | { error: string };   // M14: .exe → name = FileDescription версии файла (нет → имя файла без .exe), args [], icon 32 px; .lnk → разбор ярлыка как в list_installed_apps; иное расширение или файла нет → error. Только читает файл, ничего не запускает.
}
```

Событие Rust → окно: `aisana://status-changed` (payload `AgentStatus`) — при подключении/отключении клиента, изменении USB-состояния, завершении сопряжения.

### IPC M32: слово-пробуждение (T32.1)

```ts
export interface WakeStatus {
  enabled: boolean; sensitivity: "low" | "medium" | "high"; installed: boolean;
  state: "off" | "downloading" | "starting" | "listening" | "paused" | "error";
  reason: string | null; percent: number | null;   // percent — только во время загрузки
  heard: number;                                    // срабатываний с запуска агента (индикатор теста)
  testing: boolean; size: number;                   // байт скачивается при первом включении
}
// wake_get(): WakeStatus
// wake_set(args: { enabled: boolean; sensitivity: string }): WakeStatus   — первое включение скачивает файлы
// wake_test(args: { on: boolean }): WakeStatus      — 15 с срабатывание только увеличивает heard, запрос не начинается
```
Событие Rust → окно: `wake-status` (payload `WakeStatus`) при каждом изменении. Телефону ничего из этого не передаётся.

### M32: календарь (T32.2)

Секция `calendar` в `welcome.state` и `patch` (`null` — ссылка не сохранена; старый клиент незнакомую секцию пропускает):

```ts
export interface CalendarEvent {
  id: Id;                     // "cal-<16 hex>"
  title: string;              // ≤ 120
  startTime: string;          // "HH:mm" по часам ПК; "" — весь день
  endTime: string;
  day: string;                // "YYYY-MM-DD"
  start: number; end: number; // unix ms
  allDay: boolean;
  location?: string;          // ≤ 80; адреса страниц не передаются
  meetingProvider?: "Zoom" | "Google Meet" | "Teams";
  joinActionId?: Id;          // "cal-join-<16 hex>"
}
export interface CalendarInfo { updatedAt: number; events: CalendarEvent[]; error?: string }  // ≤ 20 событий
```

«Подключиться» — обычное `press{id, actionId: joinActionId}`. Адрес берёт ПК из своей копии ICS; события уже нет → `UNKNOWN_ACTION`.

IPC окна:
```ts
// calendar_get(): { connected: boolean; host: string | null; masked: string | null; info: CalendarInfo | null }
//   masked — "https://<host>/••••••••": сама ссылка в окно не возвращается; get_config отдаёт calendar: { url: "" }
// calendar_set(args: { url: string }): то же, что calendar_get; "" — убрать календарь; ошибка — строка
// calendar_refresh(): void
```

### IPC M32: мини-панель (T32.3)

```ts
export interface TrayFavorite { id: Id; label: string; icon: string; active: boolean; confirm: boolean }
export interface TrayState {
  media: MediaInfo | null; volume: number | null; muted: boolean | null; micMuted: boolean | null;
  favorites: TrayFavorite[]; nextEvent: CalendarEvent | null; icons: IconsSection | null;
}
// tray_state(): TrayState                      — окно панели опрашивает раз в секунду
// tray_press(args: { actionId: Id }): void     — только избранное или "cal-join-…", иначе ошибка
// tray_volume(args: { percent: number }): void
// tray_mute(args: { mic: boolean }): void
// tray_open_settings(): void
// island_open_answer(): void                   — 0.81.1: щелчок по полю ответа панели; остров показывает последний
//                                                ответ целиком (чтение вслух не прерывается, остров открыт, пока звучит).
//                                                Аргументов нет: текст ответа берёт ПК, не окно.
// tray_favorites_get(): { chosen: boolean; favorites: Id[] }
// tray_favorites_set(args: { favorites: Id[] }): void
```
Всё это — только IPC окна на этом ПК; по сети мини-панели нет.

### IPC M47: тренировка голоса (T47.2, вид T47.2b; решение архитектора 2026-12-04)

```ts
export interface TrainPhrase { id: number; text: string; kind: "command" | "wake" | "casual" }
export interface TrainEvent {
  session: string; id?: number;
  state: "listening" | "done" | "empty" | "working";
  level?: number;                                   // 0..1, ≤ 20 раз/с, только при "listening"
}
// voice_train_status(): { trained: boolean; at: number | null; keptRecordings: number; retrainAsk: boolean }   — at: unix ms последней настройки; retrainAsk: профиль обучен на старое имя, спросить один раз (0.80.0)
// voice_train_start(): { session: string; phrases: TrainPhrase[] }
//   25 фраз на языке интерфейса, собраны на ПК (программы этого ПК); ошибка-строка, если голос не установлен
// voice_train_record(args: { session: string; id: number }): void
//   записывает одну фразу до конца речи (тот же конец речи, что у команды, не дольше 8 с); повтор — тот же id
// voice_train_finish(args: { session: string; keepRecordings: boolean }): { before: number; after: number; of: number }
//   of — сколько фраз записано (пропущенные не считаются); профиль сохраняется в настройки голоса (DATA_MODEL «Профиль голоса»)
// voice_train_cancel(args: { session: string }): void   — записи удаляются сразу
```
Событие Rust → окно: `voice-train` (payload `TrainEvent`); при `finish` сначала `state: "working"`, затем ответ команды.
Правила: одна сессия за раз (новый `start` отменяет старую); пока идёт сессия, слово вызова и голосовые команды на паузе; закрытие окна = `cancel`; неизвестный `session` — ошибка-строка. «Пропустить» — окно просто не вызывает `record` для этой фразы. Лицо в окне тренировки — «Кольцо» (DESIGN §9): `listen` при записи, `think` при обработке, `happy` на итоге. Телефону ничего из этого не передаётся.

### M48: лицо «Кольцо» (T48.4, вид T48.5; решение архитектора 2026-12-04)

Одно состояние лица на всю систему — для острова ПК, мини-панели и телефона. Значения — DESIGN §9.

```ts
export type FaceState = "idle" | "listen" | "think" | "speak" | "happy" | "ask" | "error" | "work" | "muted" | "sleep";
export interface FaceInfo {
  state: FaceState;
  level?: number;      // 0..1, только при listen и speak
  progress?: number;   // 0..1, только при work
}
```
- Телефон: секция `face` в `welcome.state` и `patch` (`FullState.face?: FaceInfo | null`; старый клиент незнакомую секцию пропускает). Смена состояния — сразу; `level` — не чаще 10 раз/с и только пока `listen`/`speak`; `progress` — не чаще 2 раз/с.
- Окно ПК (остров, мини-панель): событие Rust → окно `face` (payload `FaceInfo`), `level` до 20 раз/с; `face_get(): FaceInfo` для первого кадра.
- `layout.display.assistant === false` (DATA_MODEL §3.1) — агент не шлёт телефонам секции `voice` и `face` (в `welcome.state` — `null`, `patch` не идут), а `voice_start` отвечает `error` `BAD_MESSAGE` без записи. Окну ПК `face` идёт как прежде.
- Виджет `assistant` (DESIGN §9.1) берёт данные из тех же секций `face` и `voice`; новых сообщений нет.
- `happy` и `ask` держатся не меньше времени своей анимации (DESIGN §9), даже если следующее состояние пришло раньше; `sleep` — ночной интервал или простой, как у заставки телефона. Телефон ничего не шлёт в ответ: касание лица на телефоне — то же, что кнопка голоса (`voice_start`).

### IPC M51: «Не понял — научи» и журнал фраз (T51.1/T51.2; решение архитектора 2026-12-07)
Только окно ПК (Tauri IPC), телефону не идёт.
- `voice_unheard(): { at: string; lang: string; heard: string }[]` — новые сверху, не больше 10.
- `voice_teach({ at: string; meant: string }): void` — `meant` только текст образца из `voice_commands()`. ПК принимает лишь фразу, которую таблица языка понимает (иначе ошибка `That is not a command`), и не заменяет фразу, уже известную таблицам (`That phrase is a command already`).
- `voice_recent(): { heard: string; result: "done" | "failed" | "not_understood" | "cancelled"; at: number }[]` (0.80.0, DESIGN §10.4) — до 5 последних запросов этого запуска, новые первыми; только память агента, на диск не пишется, после выхода пусто. Изменение — событие `voice_recent_changed` без данных.
- `voice_text({ text: string }): { id: string }` (0.95.0, T71.3, только окно ПК) — просьба, набранная в поле «Разговора»: тот же путь, что после распознавания речи (быстрый путь → модель), источник `pc`, без слова вызова. `text` 1–500 символов после обрезки пробелов, иначе ошибка `invalid_args`. Пока идёт другая просьба — ошибка `busy`. Ответ и подтверждение — как у голоса (`voice_state`, `voice_confirm` с тем же `id`).
- `tasks_recent(): TaskCard[]` (0.95.0, T71.3/M72) — лента «Разговора», до 30 карточек этого запуска, новые первыми; только память агента. Изменение одной карточки — событие `task_changed` с `TaskCard`. `voice_recent` остаётся для старых мест.
```ts
interface TaskCard {
  id: string;                         // тот же id, что у voice_state / voice_text
  source: "voice" | "text" | "phone";
  heard: string;                      // ≤ 300, что пользователь сказал или набрал
  state: "working" | "confirm" | "done" | "failed" | "not_understood" | "cancelled" | "paused";
  reply?: string; replyKey?: string; replyArgs?: Record<string, string>;   // как в voice_state
  confirm?: { text?: string; key?: string; args?: Record<string, string>; physicalOnly: boolean }; // physicalOnly — оплата/пароль (T72.3): только нажатие
  steps: { label?: string; key?: string; args?: Record<string, string>; state: "pending" | "running" | "done" | "failed" | "skipped" }[]; // ≤ 20; пусто — одношаговая просьба, панель шагов не выезжает
  startedAt: number; endedAt?: number;
}
```
- `voice_listen({ mode: "send" | "draft" }): { id: string }` и `voice_listen_stop({ id }): void` (0.95.0, T72.7, только окно ПК) — орб в поле ввода «Разговора». Пока идёт запись, `voice_state` (`state: "listening"`, тот же `id`) несёт растущий `heard` (частичное распознавание, ≤ 300, не реже 4 раз в секунду). `send` — как голосовая просьба: после конца фразы выполняется (карточка в ленте). `draft` — ничего не выполняется: по концу фразы или `voice_listen_stop` приходит событие `voice_draft { id, text }`, окно вставляет текст в поле для правки, отправка — `voice_text`. Пока идёт другая просьба — `busy`.
- `assist_get(): { showOnly: boolean; blockedApps: string[]; protectedApps: { exe: string; name: string }[] }` (`protectedApps` — всегда защищённые, только чтение, `assist_set` их не меняет; `name` — понятное имя программы; 2026-12-22) и `assist_set({ showOnly?: boolean; blockedApps?: string[] }): void` (0.95.0, T72.4/T72.5) — переключатель «Только покажи» (только память агента, сбрасывается при выходе; голосовая фраза меняет то же значение) и список «Не трогать» (`config.json` → `assist.blockedApps`, DATA_MODEL). `blockedApps` — имена exe без пути, без учёта регистра, ≤ 50, каждое ≤ 64 символа, иначе `invalid_args`. Изменение — событие `assist_changed` с тем же объектом.

Подтверждение из карточки — существующий `voice_confirm(id, yes)`; для `physicalOnly` голосовое «да» не принимается. Карточка `paused`: `voice_confirm(id, true)` — продолжить (после повторной проверки цели, T72.3), `false` — то же, что `task_stop`. `task_stop({ id })` — «Стоп» в карточке/панели шагов (как «стоп» голосом и Esc дважды).
**Умный режим (1.0.0, M80, D-67; только окна ПК, телефону ничего из этого не уходит).**
- `SmartMode = { use: "off" | "chatgpt" | "claude"; consent: boolean; chatgpt: "signed_out" | "signing_in" | "ready" | "sign_again" | "refused"; claude: "missing" | "sign_in" | "ready"; limitUntil?: number; model: string; effort: "low" | "medium" | "high" }`. `smart_get(): SmartMode`, изменение — событие `aisana://smart` с тем же объектом. Токена, имени и почты аккаунта в них нет.
- `smart_set({ use?, model?, effort? }): SmartMode`. `use` не `off` без согласия → ошибка `consent_required`; поставщик не `ready` → `not_ready`. `smart_consent({ yes: boolean }): SmartMode`: `false` отзывает согласие и ставит `off`.
- `smart_sign_in(): SmartMode` открывает браузер (только ChatGPT, один вход одновременно, 10 минут), `smart_sign_in_cancel()`, `smart_sign_out()` удаляет токен из Credential Manager; если выбран `chatgpt`, `use` становится `off`. Claude Code Aisana не ставит, не входит в него и не выходит: только показывает состояние.
- Выбранный поставщик не ответил → понятная причина. Сам на другого поставщика режим не переключается.
- Карточка — обычная `TaskCard` с `smart: true`; `steps` пополняется по мере прихода плана, общего числа нет; `reply` несёт итог или короткую причину неудачи (до 40 знаков); `done?: string` — что уже сделано до неудачи; `retry?: boolean` — повтор безопасен и имеет смысл (нет поля = нельзя). `task_refine({ id, text }): void` — поле «Уточнить», 1–500 символов, тот же путь, что голосовое уточнение; задача не идёт → ошибка `not_running`. «Стоп», «Продолжить», вопросы — существующие `task_stop` и `voice_confirm` с `ask`. Пока открыт вопрос, фраза целиком «да» или слово самого действия, сказанная либо набранная в `task_refine`, отвечает на него, «нет» и «отмена» — отказ; при `physicalOnly` — только нажатие. Другой текст закрывает вопрос без действия и становится уточнением.
- Островок (T80.5, T79.3): `IslandEvent.smartTask?: TaskCard` — карточка идущей умной задачи, показывается вместо `voice`; `IslandEvent.textTool?: boolean` — открыто окно «Текст», его содержимое — `text_tool_get` и событие `aisana://text_tool`. `island_keyboard({ on: boolean }): void` — островок берёт клавиатуру, пока печатают в его поле; `false`, Esc и закрытие карточки возвращают фокус прежнему окну. Без нажатия человека в поле островок клавиатуру не берёт. Кнопки «Перевести» и «Объяснить» у выделенного текста открывают окно «Текст». `IslandEvent.pointer?: boolean` — мышь над панелью островка, пока в нём умная задача; `IslandEvent.smartSaid?: boolean` — итог этой задачи уже показан строкой, второй карточки нет. `island_smart_done({ id }): void` — островок закончил показывать строку задачи; чужой или старый `id` игнорируется. Вопрос умной задачи приходит обычным `confirm` с `source: "pc"` и микрофон сам не открывает.

**Окно «Текст» на островке (1.0.0, T79.3; только окна ПК).** Одно за раз, всё только в памяти агента.
- `TextTool = { id: string; source: string; action?: "translate" | "fix" | "shorter" | "politer" | "explain"; lang?: string; state: "empty" | "working" | "result" | "error" | "no_smart"; result?: string; errorKey?: string; canReplace: boolean }`. `text_tool_get(): TextTool | null`, изменение — событие `aisana://text_tool` (`null` — закрыто).
- `text_tool_open(): TextTool` берёт выделенное, ничего не выделено → `empty`. `text_tool_run({ id, action, lang?, source? }): void`: `source` — текст, исправленный руками, ≤ 6000; `lang` — один из 11 кодов, только для `translate`. Повтор с теми же полями — «Ещё вариант». `text_tool_stop({ id })`, `text_tool_close({ id })`.
- `text_tool_copy({ id }): void` и `text_tool_replace({ id }): "replaced" | "copied"` берут результат из памяти агента, а не из окна. `replace` работает, только если впереди то же поле того же окна; иначе копирует и отвечает `copied`.
- Неизвестный `id` игнорируется, остальное неверное — `invalid_args`.
- `voice_commands({ query?: string }): { text: string; group: string; path: "fast" | "ai" }[]` — `group` — имя инструмента (`info`, `window`, `media`…), по разделам «Что я умею» раскладывает окно; `path` — `fast` без ИИ, `ai` через модель (0.80.0, значки DESIGN §10.5) — по одному образцу на команду из таблицы языка интерфейса, поиск по подстроке; те же данные, что у справочника «Что я умею» (T50.3). Слоты в `text` — шаблоны, не подставленные значения: `{N}` — число, `{app}` — программа (0.90.0, ca125012; окно показывает локализованно, ключ `commands.slot_app`).
- `voice_phrases_info(): { on: boolean; files: number; bytes: number }`; `voice_phrases_open(): void` — папка журнала в проводнике; `voice_phrases_clear(): void` — удаляет `phrases.jsonl`, `audio\` и список «Не понял» в памяти. Переключатель — `voice_set { keepPhrases }`; при выключении окно предлагает очистку.

### IPC M58: удалить скачанный язык (T58.1, 3f49806a)
Только окно ПК (Tauri IPC), телефону не идёт.
- `voice_speech_delete({ lang: string }): void` — `lang` только из `voice.speechLangs`. Сначала выгружает распознавание, затем удаляет файлы моделей, не нужные другим выбранным языкам (`stt-kkru` общий у ru и kk; whisper — пока его использует хоть один выбранный язык). Программы распознавания (`wake-runtime`, `whisper-runtime`) не трогает. Язык остаётся в `speechLangs`.
- Статус голоса: поле `speechFiles: Record<lang, number>` — сколько байт освободит удаление; `0` — удалять нечего или файлы нужны другому языку (кнопка неактивна с подсказкой).

### IPC M68: голос Aisana (T68.2)
- `reply_voice_set_timbre { timbre: "F1"|…|"F5" }` → `Ok` — пишет `replyTimbre`.
- `reply_voice_set_english { voice: "aisana"|"heart" }` → `Ok` — пишет `replyEnglishVoice`.

### IPC M63 — «Покажи один раз» (DATA_MODEL §21)
- `show_start()` → `{ ok }`; уже идёт запись → ошибка `"Already recording"`.
- `show_stop({ name: string 1..40 })` → `{ steps: ShowStep[] }`; запись прекращена, ничего не сохранено.
- `show_save({ name, steps: ShowStep[] })` → `{ sequenceId }`; шаги — только из последнего `show_stop` (окно может убрать шаги, но не добавить или изменить).
- `show_cancel()` → `{ ok }`.
- Событие `show_state { recording: boolean, seconds: number, steps: number }`.
- `ShowStep = { kind: "launch" | "windows_layout" | "action" | "media_play", label: string, icon?: string }` — только для показа; что выполнять, хранит агент.
- Голос: «смотри» = `show_start`, «запомни как …» = `show_stop` + карточка, «отмена» = `show_cancel`.