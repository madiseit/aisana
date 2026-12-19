# Recipes

Replace `<PC>` with the address of your PC (or `127.0.0.1` on the PC itself) and `<TOKEN>` with the API token from the **Integrations** tab. Commands are for Windows PowerShell 5.1; JSON goes through a file because PowerShell mangles quotes in arguments to native programs.

## a) curl: JSON and plain text

```powershell
# Plain text: the body (cut to 120 characters) becomes the title, level = info
curl.exe -s -X POST http://<PC>:9247/api/notify -H "Authorization: Bearer <TOKEN>" --data-binary "Build finished"

# JSON
Set-Content notify.json '{"title":"Deploy finished","body":"web@1.4.2","level":"success","source":"ci"}' -Encoding ascii
curl.exe -s -X POST http://<PC>:9247/api/notify -H "Authorization: Bearer <TOKEN>" -H "Content-Type: application/json" --data-binary "@notify.json"
```

`level` is one of `info`, `success`, `warning`, `error`. Only `warning` and `error` wake a sleeping screen.

## b) PowerShell Invoke-RestMethod

```powershell
$headers = @{ Authorization = "Bearer <TOKEN>" }
$body = @{ title = "Backup done"; level = "success" } | ConvertTo-Json
Invoke-RestMethod -Method Post -Uri http://<PC>:9247/api/notify -Headers $headers -ContentType "application/json; charset=utf-8" -Body ([Text.Encoding]::UTF8.GetBytes($body))
```

## c) Deploy status: running, then ok or error

```powershell
param([string]$Command = ".\deploy.ps1")
$h = @{ Authorization = "Bearer <TOKEN>" }
function Set-Deploy($state, $text) {
  $json = @{ id = "deploy"; label = "Deploy"; state = $state; text = $text; ttlSec = 1800 } | ConvertTo-Json
  Invoke-RestMethod -Method Post -Uri http://<PC>:9247/api/status -Headers $h -ContentType "application/json; charset=utf-8" -Body ([Text.Encoding]::UTF8.GetBytes($json)) | Out-Null
}
Set-Deploy "running" "in progress"
& $Command
if ($LASTEXITCODE -eq 0) { Set-Deploy "ok" "done" } else { Set-Deploy "error" "exit $LASTEXITCODE" }
```

States: `ok`, `warn`, `error`, `running`, `unknown`. A status without a new update for `ttlSec` seconds turns `stale`.

## d) Claude Code hooks

Claude Code runs commands on events. `UserPromptSubmit` fires when you send a prompt, `Stop` when Claude finishes answering; neither takes a matcher. Hooks go into `~/.claude/settings.json` (all projects) or `.claude/settings.json` (one project). Format reference: <https://code.claude.com/docs/en/hooks>.

```json
{
  "hooks": {
    "UserPromptSubmit": [
      { "hooks": [ { "type": "command", "command": "powershell -NoProfile -File C:\\tools\\aisana-claude.ps1 running" } ] }
    ],
    "Stop": [
      { "hooks": [ { "type": "command", "command": "powershell -NoProfile -File C:\\tools\\aisana-claude.ps1 ok" } ] }
    ]
  }
}
```

`C:\tools\aisana-claude.ps1`:

```powershell
param([string]$State)
$h = @{ Authorization = "Bearer <TOKEN>" }
function Post($path, $obj) {
  $json = $obj | ConvertTo-Json
  Invoke-RestMethod -Method Post -Uri "http://<PC>:9247$path" -Headers $h -ContentType "application/json; charset=utf-8" -Body ([Text.Encoding]::UTF8.GetBytes($json)) | Out-Null
}
Post "/api/status" @{ id = "claude"; label = "Claude"; state = $State; text = $(if ($State -eq "running") { "working" } else { "idle" }); group = "ai"; ttlSec = 900 }
if ($State -eq "ok") { Post "/api/notify" @{ title = "Claude finished"; level = "success"; source = "claude" } }
```

## e) GitHub Actions

```yaml
- name: Tell Aisana
  if: always()
  run: |
    curl -s -X POST "http://<PC>:9247/api/notify" \
      -H "Authorization: Bearer ${{ secrets.DECKA_TOKEN }}" \
      --data-binary "CI ${{ job.status }}: ${{ github.repository }}"
```

The runner must be able to reach your PC: use a self-hosted runner on the same network, or a VPN. Never expose the agent port to the internet.

## f) Switching a button state with variables

A button with `bind` changes its look by the value of a variable. Set it from a script:

```powershell
$h = @{ Authorization = "Bearer <TOKEN>" }
$json = @{ value = $true } | ConvertTo-Json
Invoke-RestMethod -Method Put -Uri http://<PC>:9247/api/vars/build.failed -Headers $h -ContentType "application/json" -Body $json
```

The value is a boolean, a number or a string of up to 200 characters; the button picks the state whose key equals `String(value)`. Remove a variable with `DELETE /api/vars/build.failed`. The names starting with `audio.`, `mic.`, `media.` and `obs.` are set by Aisana itself (volume, microphone, player, OBS): you can bind a button to them, but writing them gives `400 reserved variable`.

## g) Reaching Aisana under your own name (VPN, domain)

Since 0.51.1 the agent answers only requests whose address is an IP address, `localhost`, the name of this PC or `<name>.local`; anything else gets `403` (protection from DNS rebinding). To use another name, for example a Tailscale MagicDNS name, add it to `config.json` and restart Aisana:

```json
"server": { "allowedHosts": ["my-pc.tail1234.ts.net"] }
```

Names only, without `http://` and without a port; up to 20.

## h) A second, test copy (developers)

A copy with a settings folder of its own, listening on this PC only, so Windows asks nothing of the firewall:

```powershell
$env:AISANA_CONFIG_DIR = "$env:TEMP\aisana-copy"; $env:AISANA_BIND = "127.0.0.1"
```

`AISANA_BIND` accepts `127.0.0.1` only and does nothing without `AISANA_CONFIG_DIR`, so the installed Aisana never reads it. Stop a copy by its process id, never by name.

## i) Опись названия (T48.2, для разработчиков; решений здесь нет)

Полный список строк: `node tools/rebrand/inventory.mjs > tools/rebrand/INVENTORY.md` (только чтение, продукт не меняет; 2026-12-04: 1154 файла в git, из них с именем 534). Ищет `Decka` с любыми хвостами (`DeckaTurn`, `decka_core`), русские формы (`Декка`, `Декку`, `Декканы`…) и написания слова вызова (`dekka`, `дека`, `дэка`). Числа — строки на 2026-12-04, без `docs/archive`.

### Не меняется никогда

> Устарело 2026-12-19: владелец решил убрать Decka и из кода, и с диска. Актуальный список — TASKS.md, T70.0. Ниже — история описи T48.2.

Смена любого пункта ломает обновления, настройки или сопряжение у тех, у кого Decka уже стоит.

| Что | Где | Что сломается |
|---|---|---|
| `app.decka.agent` | `tauri.conf.json` `identifier`; папка `%LOCALAPPDATA%\app.decka.agent` (данные WebView2); замок single-instance | пропадёт защита от второго запуска, данные окна, обновления |
| `app.decka.client` | `capacitor.config.ts`, `build.gradle`, `strings.xml`, пакет `java/app/decka/client/` | Android поставит вторую программу, а не обновление; сопряжение и настройки телефона пропадут |
| Ключ подписи обновлений | `tauri.conf.json` `plugins.updater.pubkey` и секретный ключ сборки | старые версии отвергнут новый установщик |
| Ключ подписи APK | секретный ключ сборки релизного APK | новый APK не встанет поверх старого (Android требует тот же ключ) |
| `%LOCALAPPDATA%\Decka` | папка программы (установщик ставит сюда `decka-agent.exe`) и данных: `ai\` (пакет ИИ, гигабайты), `logs\`, `lyrics\`, `updates\`, `voice-training\`, `tools\` | пакет ИИ скачается заново, журналы и кэш пропадут |
| `%APPDATA%\Decka` | `paths.rs`: `config.json`, `layout.json`, `actions.json`, `devices.json`, `guides\`, `modes.json` | пропадут раскладка, действия и сопряжённые телефоны |
| Метки шифрования | `secure.rs`: `AAD = "decka2"`, `HKDF_INFO = "decka v2 keys"`, `PAIR_SALT_PREFIX = "decka-pair-v2"` | ни один сопряжённый телефон не подключится |
| Формат резервной копии | `backup.rs`: `"decka-backup"`, расширение `.decka` | старые копии не откроются (новое имя — только в дополнение) |
| `/health` `name: "decka"` | `server/http.rs` | телефоны и скрипты, которые ищут ПК по этому ответу |
| Имя процесса `decka-agent.exe` | пакет Cargo `decka-agent`; `children.rs` (уборка зависших рабочих процессов старой версии), `focus.rs` (себя не считать активной программой) | уборка не узнает процессы старой версии; своё окно станет «активной программой» |
| Плагины Android `DeckaInstall`, `DeckaTurn` | `@CapacitorPlugin(name)` и вызовы из клиента | новый APK со старым клиентом не договорится (менять только парой) |

Внутренние имена, которых пользователь не видит, — `decka_core`, `@decka/*`, переменные `DECKA_*`, события `decka://…`, имена потоков, ключи словарей вроде `voice.reply.theme_decka` (1237 строк кода и тестов). Их можно не трогать: на пользователя они не влияют.

### (а) Видимые строки — 523 строки

Словари `shared/src/i18n/<язык>.ts` и `shared/catalog/i18n/*.json`: по 41–49 строк на язык. Формы: везде `Decka`; в `ru` — `Декка`, `Декку`; в `kk` — `Декка`, `Декканы`; в `ja` — `Deckaは…` (имя без пробела, внутри фразы). Меню трея (`tray_text.rs`, 11 строк): `Decka`/`Декка`. Android: `strings.xml` `app_name`, `title_activity_main` и `capacitor.config.ts` `appName`. Окна ПК: `.title("Decka")` в `island.rs`, `mini.rs`, `highlight.rs`, подсказка трея `tray.rs`. Ответы голосом: `shared/voice/<язык>.json`. Другие падежи («Декки», «Декке») сейчас нигде не встречаются, но новое имя на русском и казахском придётся склонять — переводы проверять фразами, а не заменой слова.

### (б) Слово вызова — 859 строк, больше всего работы

- Написания: `wake.rs` `Keyword::Decka` (`decka, dekka, дека, декка, дэка, дэкка`), `savebutton.rs` `NAMES`, `matcher.rs` (имя в начале фразы, `Декка`/`Decka`), `sttprompt.rs` (подсказка распознаванию `"Decka. Open. …"`).
- Порог и профиль голоса: `wake.rs` (порог первого написания из тренировки), `profile.kwsThreshold` в настройках голоса (DATA_MODEL §12.6a) подобран под звучание «Декка» — с новым словом его надо обучать заново.
- Фразы тренировки: `training.rs` (`"Decka"`), экран тренировки.
- Модель слова вызова: ключевые слова sherpa-onnx строятся из написаний (`wake.rs`, токены модели `vosk-model-small-streaming-ru`) — новое слово нужно разложить на её токены и заново замерить (`tools/wake-words/`, T45.2).
- Тесты и оценка: `shared/voice/eval/<язык>.json` (до 61 фразы на язык начинаются с имени), `agent/core/examples/wake_eval.rs`.

### (в) Адреса и ссылки — 52 строки

`updates.rs` и `tauri.conf.json` `endpoints` (`github.com/iqonkz/decka/releases/...`), ссылки «О программе» и справки в `tray.rs`, `commands.rs`, словарях, `build.gradle`, сайт (отдельный репозиторий). Старые версии спрашивают обновления по старому адресу: GitHub перенаправляет переименованный репозиторий, пока старое имя не занято новым репозиторием, — старый адрес `iqonkz/decka` не занимать никогда.

### (г) Файлы релиза, установщик и что увидит обновляющийся пользователь — 188 строк

Имена файлов: `tools/collect-release.mjs` (`Decka-Setup-<версия>.exe`, `Decka-<версия>.apk`, текст страницы релиза), `apk_update.rs` (чистит старые APK по префиксу `Decka-`), `latest.json`. Установщик берёт `productName` для папки, ярлыка, записи удаления и автозапуска; NSIS-хуки ставят правило брандмауэра `Decka`.

Что сейчас записано на ПК (проверено на установленной копии 2026-12-04):

| Сущность | Сейчас | Если сменить `productName` (без доработки) |
|---|---|---|
| Папка программы | `%LOCALAPPDATA%\Decka\decka-agent.exe` | новая папка `%LOCALAPPDATA%\<Новое>`; старая остаётся со старым exe → **вторая копия** |
| Запись «Приложения → Удалить» | `HKCU\…\Uninstall\Decka` | вторая запись рядом со старой |
| Ярлык меню «Пуск» | `Decka.lnk` | **второй ярлык**, старый ведёт на старый exe |
| Автозапуск | `HKCU\…\Run\Decka` = `…\Decka\decka-agent.exe --minimized` | **второй автозапуск**; при входе стартуют обе версии. Single-instance завязан на `identifier`, поэтому вторая закроется, но победить может старая |
| Брандмауэр | правило `Decka` на старый exe | новое правило; старое висит, `diag.rs` ищет правило по имени `Decka` |
| Язык установщика | `HKCU\Software\<издатель>\Decka` | спросит язык заново |

Как закрыть (варианты для решения архитектора): (1) оставить `productName` = `Decka`, менять только видимые подписи (`title`, ярлык через NSIS-хук, `appName`); (2) менять `productName`, а в NSIS-хуке `POSTINSTALL` удалять старое — значение `Run\Decka`, `Decka.lnk`, ключ `Uninstall\Decka`, правило брандмауэра `Decka`, старый `decka-agent.exe` (не трогая папки `ai\`, `logs\` и др. в `%LOCALAPPDATA%\Decka`), а данные читать из `%LOCALAPPDATA%\Decka` как раньше. До выпуска проверить на чистой Windows обновление со старой версии через встроенное обновление. Android: `appId` тот же, поэтому обновление встаёт поверх; меняются только подпись под иконкой и имя APK.

### Документы — 424 строки

README, `docs/*.md`, `NOTICE.md`, `AGENTS.md`, `CLAUDE.md`. Меняются вместе с T48.3; `docs/archive/` не трогать.
