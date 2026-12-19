# Testing

## 1. Automatic tests

```powershell
npm run typecheck
npm test
cargo test -p aisana-core
```

`npm test` runs vitest in `shared`, `client` and `agent`; `cargo test -p aisana-core` runs unit and integration tests of the agent core (WebSocket, HTTP API, actions with `RecordingRunner`, USB loop against a fake adb). CI (`.github/workflows/ci.yml`) runs the same commands plus `npm run build -w client`, `npm run build:ui` and `cargo build -p aisana-agent`.

## 2. The headless agent and `ws-smoke.mjs`

`aisana-headless` is the agent without a window. Arguments: `--port <n>`, `--config-dir <path>`, `--client-dist <path>`, `--pair-code <CODE>`, `--dry-run` (no real actions), `--version`.

**H-BUILD**
```powershell
cargo build -p aisana-core --bin aisana-headless
```
**H-START** (port 19247, clean config, pairing code `TESTCDE2`, no real actions)
```powershell
New-Item -ItemType Directory -Force .tmp | Out-Null
Remove-Item -Recurse -Force .tmp\cfg -ErrorAction SilentlyContinue
$h = Start-Process -FilePath target\debug\aisana-headless.exe -ArgumentList '--port','19247','--config-dir','.tmp\cfg','--pair-code','TESTCDE2','--dry-run','--client-dist','client\dist' -PassThru -NoNewWindow -RedirectStandardOutput .tmp\headless.log
Start-Sleep -Seconds 2
```
**H-STOP**
```powershell
Stop-Process -Id $h.Id -Force
```
**H-TOKEN** (pair and get a device token; after H-START)
```powershell
$tok = (node tools/ws-smoke.mjs pair 127.0.0.1:19247 TESTCDE2 | ConvertFrom-Json).token
```
**H-API** (read the API token; after H-START)
```powershell
$api = (Get-Content .tmp\cfg\config.json -Raw | ConvertFrom-Json).apiToken
```

`tools/ws-smoke.mjs` (Node 22+, no dependencies) prints one JSON line and exits; on a server `error` or after 5 s it prints to stderr and exits with 1:

| Command | Result |
|---|---|
| `pair <host:port> <code>` | `{"deviceId","token"}` |
| `state <host:port> <token>` | `welcome.state` |
| `press <host:port> <token> <actionId>` | the `press_result` object |
| `watch <host:port> <token> <seconds>` | every `patch` received in that time, one per line |
| `raw <host:port> <file.json> [token]` | with a token: `hello` first; then sends the file as one frame and prints the first non-`patch` answer |
| `voice <host:port> <token> <file.wav>` | sends the sound as the phone does (16 kHz mono WAV) and prints each state of the request; exit 0 on `done`, 1 on an error, 2 on a question (answered no) |

Pass JSON through files: Windows PowerShell 5.1 mangles quotes in arguments of native programs.

**The whole chain of a phone voice request** (needs the voice package on this PC; nothing is launched):
`cargo build -p aisana-core --example phone_voice`, then `node tools/phone-voice-check.mjs <voice package folder> <say.wav>` with a WAV that asks to open a program. It starts a copy with a settings folder of its own, sends the sound as the phone and expects `DRY voice launch`. Use a copy (or hard links) of `%LOCALAPPDATA%\Aisana\ai`, not the folder a running Aisana uses.

## 3. Release checklist (manual)

Run on a Galaxy S9 (or another Android 10+ phone) with the installed agent. Results go to `docs/MANUAL_CHECKS.md` as `PASS`, `FAIL` or `PENDING (owner)`.

| № | Step | Expected result |
|---|---|---|
| T3.3 | Headless without `--dry-run`, default config; `press task-manager` | Task Manager opens |
| T4.3 | Open `http://127.0.0.1:19247/#c=TESTCDE2&h=127.0.0.1&p=19247&n=Test` in a browser on the PC | `Connected to` and the PC name are shown; the hash disappears from the address bar; after a page reload the label stays (token saved) |
| T4.4 | Pair, look at the first page | 10 tiles in the positions from `layout.default.json`; swipe left opens page `Dev` with 5 tiles; tile `Main` returns to the first page; two page dots |
| T4.5 | As T4.3 (after pairing); press a failing action | Error toast on a failed action |
| T4.6 | Stop headless; later start it again; five taps in the top-left corner | After ~3 s the banner `PC offline — retrying`, action buttons semi-transparent; after restart the banner disappears within 16 s without reloading; five taps open the dialog, `Unpair` leads to the pairing screen |
| T5.5 | Clock widget and `sys` widget with a live agent | The clock runs; the CPU/RAM bars change |
| T5.6 | `curl` status command from the Integrations tab (T5.2) | On page `Dev`, `Claude: Aisana` appears with a blue pulsing dot and the text `editing files` |
| T5.7 | `curl` notify command (T5.1) | A toast for 8 s and a row in the feed; tapping the row removes it (also in a second browser tab) |
| T6.3 | Close the settings window; start the exe a second time; tray `Quit` | The process and the tray icon stay; no second `aisana-agent` process; `Quit` ends the process |
| T6.4 | Status tab; open the client in a browser | `Listening on 0.0.0.0:9247`; the device appears in the table without reloading the window |
| T6.5 | Pairing tab; scan the QR with the phone camera; press `Revoke` | The QR opens the client and it pairs; `Revoke` returns the client to the pairing screen within 2 s |
| T6.6 | Actions tab: create a `launch` action for `charmap.exe`, press `Test` | Character Map opens; `%APPDATA%\Aisana\actions.json` contains the new action |
| T6.7 | Layout tab: add a button, `Save` | The button appears on the connected client within 1 s without reloading |
| T6.8 | Integrations: `Send test notification`; paste a copied `curl.exe` command into PowerShell; Settings: port 9248 + `Restart now` | Toast on the client; the command returns `{"id":"…"}`; `curl.exe http://127.0.0.1:9248/api/health` answers |
| T7.1 | `adb install -r client\android\app\build\outputs\apk\debug\app-debug.apk` | The app opens in landscape on the pairing screen |
| T7.2 | Open the app on the S9; leave it for 5 minutes with a 30 s system screen timeout | No status bar and no navigation bar; the screen stays on |
| T7.3 | Scan the QR from the Pairing tab in the app | The button grid shows in under 5 s |
| T7.4 | Phone with USB debugging, `adb` in PATH, `USB mode` on | `adb reverse --list` shows `tcp:9247 tcp:9247` within 10 s of plugging in the cable |
| T7.5a | Wi-Fi off on the phone, cable in, USB mode on | The app connects within 10 s, indicator `USB`, `Play` works |
| T7.5b | Settings: `USB only (127.0.0.1)` + `Restart now` | `http://<PC IP>:9247/api/health` from another device is unreachable; the phone works over USB |
| T7.5c | Cable out, Wi-Fi on, mode `Wi-Fi and USB` | Reconnects within 20 s, indicator `Wi-Fi` |
| T7.5d | PC sleeps for 1 minute, then wakes | The client reconnects within 30 s of the Windows sign-in, with no user action |
| T8.1 | `dimAfterSec: 10` | The screen dims after 10 s; the first touch only restores brightness, the second presses the button |
| T8.3 | `sleepAfterSec: 30`; stop the agent for a minute; `curl` with `"level":"error"` | After 30 s only a grey clock remains and it moves; after the agent stops the screen saver shows `PC offline`; the error notification wakes the screen |
| T11.3 | Status tab; switch between two windows (for example Notepad and Character Map) | `Active app: notepad.exe`, then `charmap.exe`, within about a second of the switch |
| T11.4 | Play music (Spotify, or YouTube in a browser); `node tools/ws-smoke.mjs state <host:port> <token>` | `media` has `title`, `artist`, `playing: true`; with Spotify `art` starts with `data:image/jpeg;base64,`; nothing playing gives `null` |
| T11.5 | Page `VS Code` has `apps: ["code.exe"]`; bring VS Code to the front, then Notepad; touch the phone, then switch windows again | The phone opens `VS Code` with its name shown for 2 s; after leaving VS Code it returns to the page chosen by hand; a touch less than 5 s ago delays the switch; a manual swipe on the context page cancels the return |
| T11.6 | `layout.context.json` as `layout.json`; music playing | The widget shows title, artist, cover and a moving progress bar; `Play` pauses and resumes; with nothing playing: `Nothing playing` and a placeholder cover |
| T11.7 | Layout tab: `Add page from template` → `VS Code`; add a program with `Refresh`; add a `media` widget | The page appears and opens; `Refresh` lists programs with windows; the widget gets `media-prev`/`media-play`/`media-next`; the first page shows `The first page is your home page.` |
| T12.2 | Layout tab: a button's icon → `From program` for a button whose action launches `notepad.exe`; `Save` | The preview shows the Notepad icon; `%APPDATA%\Aisana\icons\<16 hex>.png` exists; the same click again adds no second file |
| T12.3 | Actions tab: `Launch a program` → `Choose installed app…` | `Loading installed apps…`, then a list with icons sorted by name; search narrows it; no `Uninstall …` entries |
| T12.4 | Phone: a button with an `img:` icon, right after `Save` | The picture shows on the key within 1 s; an icon that is missing from the PC shows a square |
| T12.5 | Pick an installed program; then select that action in a button with an empty icon; `Save` | `Program`, `Arguments` and `Working directory` are filled; the button gets the program's icon by itself; `From image…` accepts png/jpg/ico/bmp and `Clear` removes it |
| T12.0 | Spotify playing; press `Play`, `Next`, `Prev` on the phone | The track pauses, skips, goes back; the agent log says `media … via session` |
| T13.5 | Phone: Glass theme with the `aurora` and `album` wallpapers | Frosted keys over the wallpaper; with a playing track `album` shows its cover blurred; a slow phone drops to the lighter version |
| T13.6a | Phone: touch keys, hold a `confirm` key, press an action that fails, swipe pages; turn Haptics off in the menu | A light tick per touch, a firmer one at the end of a hold, a double pulse on an error, a tick on a swipe; nothing with Haptics off |
| T13.7 | Phone: tap the `Volume` key of `layout.popup.json` | A panel opens over the page; it closes after a press, on a tap outside, after 10 s, on a downward swipe; swipe and dots skip the group |
| T13.8 | Layout tab: Icon → Phosphor tab, search, pick a weight, pick an icon; Save | The key shows the icon in the key colour on the phone in all four looks |
| T13.9 | Layout tab: drag a program from `Apps` onto an empty cell; drag a key onto another; drag a widget corner; Ctrl+Z, Ctrl+Y, Ctrl+S | A key with the program's icon appears, keys swap, the widget grows, undo and redo work, `Unsaved changes` goes away after Ctrl+S |
| T13.10 | Start with an empty `AISANA_CONFIG_DIR` | The guide opens: pair, pick a look, tick programs; they appear as buttons on the first page |
| T13.11 | Phone: hold an empty spot for 1.2 s | A ring fills, then the menu opens with the connection, switches, Reload and Unpair; the five taps in the corner do nothing |
| T9.1 | Look at the launcher icon of the APK | It is the Capacitor template icon — replace before a public release (owner) |

## 4. A test copy next to the installed Aisana, and idle cost
The built `target\release\aisana-agent.exe` runs next to an installed Aisana when it gets its own folders: `USERPROFILE`, `LOCALAPPDATA`, `APPDATA` and `AISANA_CONFIG_DIR` point into a scratch profile whose `config.json` has another `port` and `bind: 127.0.0.1` (no firewall question). `AISANA_CONFIG_DIR` switches off the single instance and the autostart entry. `--minimized` starts it in the tray. `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=<n>` lets a script drive its window. Never use the files of the installed copy (`%APPDATA%\Aisana`, `%LOCALAPPDATA%\Aisana`), and stop only the processes you started.

Idle budget (T37.4): CPU at most 1 % on average, no write to disk more often than once a minute, models unloaded as set. Measure for 30 minutes with `tools\idle-measure.ps1`.

Stability run (T38.4): `node tools\soak-copy.mjs <минуты 10..30> --profile <папка копии> --wav <16 кГц моно wav>` — копия со своими папками, телефон, голосовой запрос раз в 5 минут (с телефона и «с ПК» по очереди), слово «Aisana», один раз убит браузер WebView2. Клавиши не нажимаются: запрос «с ПК» идёт через хук копии (`AISANA_TEST_PRESS`, файл `test-press` в её папке настроек). В профиле: `config\`, `AppData\Local\Aisana\ai\` (файлы голоса), `token.txt` (токен связанного телефона). Запускать только когда задачу без прогона не доказать; остров копии при этом виден на экране.


## 5. T67.4: light model (Qwen3.5-2B) against standard (Qwen3.5-4B) as the command model (2026-12-18)

Measured only, nothing changed. `llama-server` with the arguments of the agent (`-c 4096 -ngl 99`, Vulkan runtime 723c13b3), RTX 2060 SUPER, `intent_eval` of 0.93.0 on all 11 sets of `shared/voice/eval` plus the owner's set (3789 phrases, 1285 of them needed the model, the rest were answered by the tables).

| | llm-light 2B | llm-standard 4B |
|---|---|---|
| Phrases right | 3253 / 3789 = 85.9% | 3451 / 3789 = 91.1% |
| Worst languages | ar 78.4%, de 80.1%, kk 82.3% | ar 85.6%, kk 86.7%, hi 89.5% |
| Negatives right (nothing may run) | 304 / 350 | 318 / 350 |
| Dangerous errors of the whole path ("foreign action": a question or a "no" ended in shutdown, restart, close) | 8 | 3 |
| Foreign action of the raw model on 18 question phrases of `foreign.json` (no tables, no checks) | 4 | 8 |
| "Understood", the model is asked: p50 / p95 | 324 / 626 ms | 551 / 1097 ms |
| "Understood", the tables answer: p50 / p95 | 0.60 / 7.7 ms | 0.62 / 7.8 ms |
| Memory of `llama-server`: RAM / video memory (GPU 1.5 GB used before) | 1.9 GB / +1.4 GB | 3.1 GB / +3.1 GB |

Reading: the 2B model is about 1.7 times faster and 1.2 GB lighter in RAM, but it is 5 points less exact and has more dangerous errors on the whole path (restart and shutdown on questions in ru, de, pt, hi, kk). The raw foreign count on the 18 phrases goes the other way (4 against 8); these are the phrases the checks of the pipeline stop, so the whole-path column is the one that counts.

Answers to 10 questions (the exact "ten phrases of the owner" are not written anywhere; these are the nearest: questions of `foreign.json` and of the owner's set; the request is the agent's own, `voice::ask`). Time is the whole answer, 2B / 4B.

| # | Question | 2B | 4B |
|---|---|---|---|
| 1 | ru: How long to fly to the Moon? | "Today's date is 2025-06-18. The Moon is about 384 000 km away. Going round the Earth takes about 27 days." (651 ms) | "Depends on the mission. A direct flight takes about three days, via an orbital station about five." (860 ms) |
| 2 | ru: Why is the sky blue? | Sunlight is reflected by particles; they scatter light, "diffusion" (442 ms) | Rayleigh scattering, short blue light scatters more (769 ms) |
| 3 | ru: Why so loud? | Loudness depends on the distance to the source (269 ms) | "I don't know what you mean", lists possible causes (721 ms) |
| 4 | ru: At what temperature does water boil? | 100 degrees Celsius. (146 ms) | 100 degrees at normal pressure, changes with height (547 ms) |
| 5 | ru: What is sleep mode? | "the computer does not work... uses no energy and makes no heat" (347 ms) | saves energy, keeps data in memory for a quick start (509 ms) |
| 6 | ru: How to block a number on the phone? | Settings, Security, Block number, enter it (447 ms) | Settings, Contacts, the block button, or the "Blocked numbers" function (676 ms) |
| 7 | en: Why is the sky blue? | Sunlight scatters, short blue waves scatter more (446 ms) | Molecules scatter shorter blue wavelengths more (581 ms) |
| 8 | en: Can you tell me why it is so loud? | "caused by high decibel levels from machinery or construction" (277 ms) | "I cannot hear anything because I am an AI", check your surroundings (518 ms) |
| 9 | kk: Why is the sky blue? | nonsense about "atomic structure of atoms" (497 ms) | rightly mentions scattering of short waves, wrongly calls it "diffusive absorption" (1363 ms) |
| 10 | kk: At what temperature does water boil? | "Water does not boil at 20 degrees." (135 ms) | 100 degrees at 101.3 kPa (1102 ms) |

2B invented a date in 1 and wrote nonsense in 9; 4B was sensible on all ten, with small mistakes in 1 and 9. On questions 3 and 8 ("so loud") neither one asks what is meant.