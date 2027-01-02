<p align="center"><img src="docs/assets/aisana-logo-1024.png" width="96" height="96" alt="Aisana logo"></p>

# Aisana

*Called Decka before version 0.80.0.*

## Download

Get the Windows installer from the [latest release](https://github.com/madiseit/aisana/releases/latest). To use a phone as a control panel, get the Android app from the [latest release that includes an APK](https://github.com/madiseit/aisana/releases). The files are named `Aisana-Setup-<version>.exe` and `Aisana-<version>.apk`.

Run the Windows installer first. You can set up the phone later. See [Quick start](#quick-start).

### Verify the download

Every release carries `SHA256SUMS.txt`. In PowerShell, in the folder with the downloads:

```powershell
Get-FileHash .\Aisana-Setup-<version>.exe
Get-FileHash .\Aisana-<version>.apk
```

The `Hash` column must equal the hash on the line of the same file in `SHA256SUMS.txt` (case does not matter). If it does not, do not install the file.

## What is Aisana

![Aisana desktop window: Home with the assistant ring](tools/visual-baseline/t48f-home-1280-en-dark.png)

Aisana is a voice and text assistant for Windows. Ask it to open a program, change the volume or work with selected text. For more complex tasks on screen, you can opt in to [Smart mode](#smart-mode).

An old Android phone can also serve as a desk panel. Set up a grid of buttons (7×4 by default) for programs, shortcuts, websites and media controls. Add widgets for PC status, meetings, service updates and notifications. The Windows agent runs in the tray and opens a small panel when you click its icon.

![Aisana on a phone: 7x4 Studio layout with live widgets and keys](tools/visual-baseline/m31-phone-20x9-en.png)

![Aisana desktop settings window: Integrations hub](tools/visual-baseline/a2-integrations-en-dark.png)

## Why

- **USB mode & Multi-PC.** Works over USB cable (`adb reverse`) or Wi-Fi LAN with end-to-end encryption. Pair multiple PCs and switch between them directly from the phone's menu without re-pairing.
- **AMOLED burn-in protection.** Pure black background, slow pixel shift, dimming after inactivity, and a screen saver with a wandering clock. A night interval and a "PC offline" screen saver are built in too.
- **Context pages & tray mini-panel.** The phone opens the right page by itself while a given program is in front on your PC (VS Code, a browser, Zoom) and goes back when you leave it. On Windows itself, click the tray icon for a quick 320×420 mini-panel with media controls, volume, mic mute, 6 customizable favorite actions and your next meeting.
- **Voice Island.** Follow a task on one line, open its steps or work with selected text in the **Text** window. The island also shows voice replies, dictation and song lyrics.
- **Smart mode.** Use your own ChatGPT or Claude Code subscription for tasks on screen. Voice recognition and ordinary commands run on your PC.
- **Home Assistant, Calendar (ICS) & Webhooks.** Trigger smart home entities from buttons or voice, view upcoming meetings and join Zoom/Meet calls in one tap, or push CI/deploy/AI statuses via `POST /api/notify` and `POST /api/status`.

## Quick start

1. **Install Aisana on Windows.** Run the installer or [build it from source](#building-from-source). Open Aisana from the tray.
2. **Choose voice setup on the welcome screen.** Pick your language and press **Download voice** or **Later**. The download can run in the background. You can start it later from the PC window.
3. **Try a command.** When voice is ready, press **Ctrl+Alt+Space** and say *Open Calculator* or *Turn the volume down*. You can also type in **Talk**.
4. **Connect a phone when you want a panel.** Install the Android APK, open **Phone** in Aisana on the PC and scan the QR code in the app. On a private network you can enter the address and pairing code instead.
5. **Set up the panel.** Open **Layout** on the PC and choose which buttons and widgets to show.

**Pick an installed app and its icon.** In **Actions**, choose the type `Launch a program` and press **Choose installed app…**: the list comes from your Start menu, with search. Picking a program fills the program, its arguments and the working folder. A button that runs such an action takes the program's own icon automatically; in the button's form you can also pick a Lucide icon, an icon from the action's program, or a picture file (png, jpg, ico, bmp). Icons are made on your PC (scaled to 96 px and stored in `%APPDATA%\Aisana\icons`); nothing is downloaded and no icons ship with Aisana. Microsoft Store apps without a shortcut to an `.exe` are not listed: use **Browse…** or a hotkey for them.

A browser also works for a quick try: open `http://<PC>:9247/` on the phone and paste the pairing details (no camera, no wake lock there).

## Add your first button

1. Open the Aisana window on your PC and go to **Layout**. Click an empty cell, then pick a program, a ready-made action (play, volume, lock) or **Website…** / **Keyboard shortcut…** in the list that opens. The button is on your phone right away; drag it to move it, right-click it for more. You can also drop a program from Explorer onto a cell.

## Context pages and Now Playing

**Ready-made pages.** In the settings window open **Layout** and press **Add page from template**. Templates for VS Code, a browser, Zoom and Spotify add a page with buttons and their actions in one click. A template needs a big enough grid (the dialog tells you if not) and is added only once per program.

**Your own context pages.** Select a page (not the first one, which is your home page) and, under **Show this page automatically when active**, add the programs by their exe name (`code.exe`; the field suggests programs that have a window open right now). While one of them is in front on the PC, the phone switches to that page, shows its name for a moment, and returns to the page you chose yourself when you leave the program. A touch on the phone postpones the switch by 5 seconds, so it never jumps under your finger. To turn this off, clear **Switch to app pages automatically** in the **Display** block.

**Now Playing.** Add a `media` widget (at least 2×1) and pick the actions for its keys. It reads the system media session of Windows, so it works with Spotify, browsers and most players. The cover is scaled down on the PC (192 px, JPEG) before it is sent.

**Privacy.** For context pages, the phone receives the active program’s executable name (such as `code.exe`). [Smart mode](#smart-mode) has separate permissions for reading the active window. From the media session only the title, artist, album, state, position and cover are taken. Both collectors can be switched off in `config.json`: `"collectors": { "focus": { "enabled": false }, "media": { "enabled": false } }`.

## Looks

Pick the look of the deck in **Appearance**; the phone changes within a second of **Save**. The same screen holds the accent colour, the wallpaper, switching to app pages, and dimming and the screen saver.

- **AMOLED**: a black screen and thin outlines. The default for existing setups.
- **Studio**: a hardware deck with shaded keys, depth and shadow. The default for new installs.
- **Material**: tonal colours generated from your accent colour, with a rounder shape that morphs on press.
- **Glass**: frosted glass over a wallpaper (aurora, sunset, ocean, graphite, or the cover of the current track). If the phone is too slow it drops to a lighter version by itself; **Reduce effects** in the phone menu switches it by hand.

| AMOLED | Studio |
|---|---|
| ![AMOLED look](tools/visual-baseline/theme-amoled.png) | ![Studio look](tools/visual-baseline/theme-studio.png) |
| **Material** | **Glass** |
| ![Material look](tools/visual-baseline/theme-material.png) | ![Glass look](tools/visual-baseline/theme-glass.png) |

A long press (1.2 s) on an empty spot of the phone screen opens the phone menu: the connection, **Reduce effects**, **Haptics**, **Reload** and **Unpair**. Keys can also give a short vibration; it is on by default and kept per phone.

In **Layout** the preview is the real deck in the chosen look: drag a program, an action or a widget from the left onto a cell, drag keys to move or swap them, drag a corner to resize a widget, and use Ctrl+Z, Ctrl+Y and Ctrl+S. A key can open a popup group (a small panel of related keys) instead of, or after, running its action. For icons, **Phosphor** offers thousands of vector icons in six weights; they take the colour of the key.

## Voice Island, Wake Word, Notes & Screen Assist

Say what you want: *turn the volume down*, *open Spotify*, *what's eating memory?*, *summarize this meeting*, *what's on my calendar tomorrow?*, *turn on bedroom lights*. Activate hands-free with the **experimental** wake word **"Aisana" / «Айсана»** (off by default, configurable sensitivity, wake word detection runs on your PC), press **Ctrl+Alt+Space** on the PC, use **Double Ctrl** for dictation, or hold the round microphone button on the phone.

![The floating Voice Island with answer and quick actions](tools/visual-baseline/a2-isl-reply-en-dark.png)

- **Voice on your PC.** Speech recognition and ordinary commands run locally. The voice download includes the recognition models for your selected languages. Local smart answers use a separate model.
- **Russian speech.** Aisana offers GigaAM v4 alongside the existing Russian and Kazakh model (`stt-kkru`). New Russian voice setups include it. If voice is already installed, you can choose whether to download the upgrade and keep using voice while it downloads. Aisana can fall back to the previous model if GigaAM is unavailable.
- **Text window.** Select text or say *Open the text window*. You can also paste text into the island. Choose **Translate**, **Fix**, **Shorter**, **Politer** or **Explain**, then copy the result or replace the selection. If the original field is no longer active, Aisana copies the result instead. With Smart mode off, the window needs the local smart answers model.
- **Meeting Notes & Markdown archive.** Record meetings directly from Aisana (**Notes** tab): speech is transcribed offline and structured into summary, decisions, action items, and full transcript in searchable Markdown files.
- **Screen Assist & Visual Guide.** Ask *What is on the screen?* or *Show me step by step how to export a PDF*. Aisana can highlight controls in the active window. With Smart mode enabled, screen requests can use the provider you chose.
- **Home Assistant & Calendar (ICS).** Connect your local Home Assistant server or read-only Google/Outlook `.ics` calendar URLs (stored under Windows DPAPI). Check upcoming meetings via voice, or tap **Join** on the `calendar` widget (`1×1`, `2×1`, `2×2`) or tray mini-panel.

| Meeting Notes (Markdown) | Screen Assist & Guide |
|---|---|
| ![Meeting notes tab](tools/visual-baseline/m31-settings-notes-en-dark.png) | ![Step-by-step on-screen guide overlay](tools/visual-baseline/a2-isl-guide-en-dark.png) |

## Smart mode

Smart mode is off by default. On your PC, open **Assistant → How to work → Smart mode**. To enable it, give your consent and sign in with your own subscription. Aisana opens the browser for ChatGPT sign-in. For Claude Code, install it and sign in separately.

Ask Aisana to do a task on screen. The model plans the steps and Aisana carries them out on the PC. The Voice Island shows the current step on one line. Expand it to see the steps or refine the request as it runs. Say **Stop** at any time, press **Stop** on the card or press **Esc** twice.

Aisana asks before sending, deleting or paying. Confirm payments by pressing the button on the card.

**What goes online.** With your consent, Aisana sends the request to OpenAI (ChatGPT) or Anthropic (Claude Code), according to your choice. It can include recent phrases, the result of the previous task, text you ask it to work on, the names and text of controls in the active window and sometimes a screenshot of that window. Smart mode leaves protected apps alone and omits password values. It skips screenshots of windows with password fields.

Turn off Smart mode in the same settings. Voice recognition and ordinary commands continue to work on your PC.

## Language

English, 中文（简体）, हिन्दी, Español, العربية, Français, Português (Brasil), Русский, Deutsch, 日本語 and Қазақша, switched in **More → Settings → Language** (and on the welcome screen); **Auto** follows the system language of the window, the phone and Windows, and falls back to English for any other language. Arabic is written right to left in the window and the menus; the grid of keys never mirrors, because the positions of keys are your data.

### Translations

The translations were made by a language model from a fixed glossary (`shared/src/i18n/GLOSSARY.md`); only Russian and Kazakh have been checked by native speakers. To send a correction, open a pull request that changes the text of one key in `shared/src/i18n/<code>.ts` (keep the `{placeholders}` as they are), or the name of a ready-made key, set or template caption in `shared/catalog/i18n/<code>.json`; an issue with the key and the better text is just as welcome. `npm test` checks that every dictionary has every key, the same placeholders, and no empty text.

## Versions

One version number covers the PC agent, the phone app and the APK. It is shown in **About** and in the phone menu (`App 0.70.0 · PC 0.70.0`); **Phone** lists the app version of every paired phone. `CHANGELOG.md` lists what changed; the agent checks GitHub for a newer release once a day. You can switch this check off in **About**.

## USB mode

1. Install Android platform-tools (`adb`) and put it in `PATH` (or set the path in **Settings**). Aisana does not bundle or download adb.
2. On the phone: Settings → About phone → tap *Build number* 7 times; then Developer options → enable **USB debugging**.
3. Connect the cable and accept the "Allow USB debugging?" prompt on the phone.
4. In Aisana **Settings** tick **USB mode**. Within about 10 seconds `adb reverse --list` shows `tcp:9247 tcp:9247`; the app connects through `127.0.0.1`.
5. For a cable-only setup choose **USB only (127.0.0.1)** and press **Restart now**.

Do not accept USB debugging prompts on computers you do not own.

## Sending notifications and statuses

Find your API token in the **Integrations** tab.

```powershell
curl.exe -s -X POST http://<PC>:9247/api/notify -H "Authorization: Bearer <TOKEN>" --data-binary "Build finished"
curl.exe -s -X POST http://<PC>:9247/api/status -H "Authorization: Bearer <TOKEN>" -H "Content-Type: application/json" --data-binary "@status.json"
```

More examples (PowerShell, deploy wrapper, Claude Code hooks, GitHub Actions, button state variables) are in [docs/RECIPES.md](docs/RECIPES.md).

## Security model

- A phone button sends an `actionId`. The PC looks up the action and its arguments locally.
- Actions live in `actions.json` on the PC; whoever can edit that file can already run code as you.
- Pairing uses a one-time 8-character code (40 bits), valid for 120 seconds, 5 wrong attempts destroy it, 10 attempts per minute per IP.
- The connection between the phone and the PC is encrypted (AES-256-GCM, keys derived per connection) and both sides prove they hold the pairing key, so a device on the same Wi-Fi sees nothing useful and cannot pose as the PC or the phone. Phone and PC must run the same minor version.
- On a public network (Windows says so) the PC serves only the Aisana app and pairing is by QR code only; the setting `Allow phones on public networks` can close such connections completely.
- A phone may answer Claude Code questions only if you allow it in the window; a dangerous command needs a one-second hold, and `Always allow` from a phone lasts for one session and at most 8 hours.
- Shutdown, restart, sign out and hibernate from a phone are refused in the first minute after connecting and are limited to one per 30 seconds.
- Notifications of messengers and mail programs are sent to the phone without their text (choose per program in the window).
- Aisana stores the ChatGPT sign-in token in Windows Credential Manager. Claude Code manages its own sign-in.
- Device keys are stored on the PC only under DPAPI and can be revoked one by one; revoked devices are disconnected at once.
- The API token only allows adding notifications, statuses and variables, never running actions. It can be regenerated.
- WebSocket `Origin` is checked against a whitelist, the API needs an `Authorization` header (not a query string), and no CORS headers are sent.
- Rate limits and size limits apply to every endpoint; commands are started without a shell.
- The web client (opened in a browser from the PC's address) uses the same encrypted protocol, but only the QR code or a typed code from a private network can pair it. The installer is not code-signed: check the download as described above.

## Configuration files

The main settings and deck files live in `%APPDATA%\Aisana`: `config.json`, `actions.json`, `layout.json`, `devices.json`. Formats and limits are described in [docs/DATA_MODEL.md](docs/DATA_MODEL.md); the wire protocol is in [docs/PROTOCOL.md](docs/PROTOCOL.md). Files are watched and reloaded while the agent runs.

## Building from source

Requirements: Node.js 22, stable Rust, Windows; for the APK also Android Studio (SDK + platform-tools), a JDK and `ANDROID_HOME`.

```powershell
npm ci
npm run typecheck; npm test; cargo test -p aisana-core
npm run tauri dev        # agent with the settings window
npm run release:agent    # NSIS installer in target\release\bundle\nsis\
npm run release:apk      # client\android\app\build\outputs\apk\release\app-release.apk (signed; key in %USERPROFILE%\.decka-signing)
```

## Troubleshooting

- **The phone cannot reach the PC.** Windows Firewall must allow `aisana-agent.exe` on private **and public** networks (a Wi-Fi hotspot, of the PC or of another phone, counts as public: run `netsh advfirewall firewall add rule name="Aisana" dir=in action=allow protocol=TCP localport=9247 profile=private,public` as administrator); the phone and PC must be on the same network (guest Wi-Fi and some phone hotspots isolate clients). Try USB mode to rule the network out.
- **`adb unauthorized`.** Unlock the phone and accept the USB debugging prompt; if it does not appear, replug the cable or revoke USB debugging authorizations in Developer options.
- **Port 9247 is busy.** Another program uses it. Change the port in **Settings** and press **Restart now**, or press **Retry** on the Status tab after closing the other program.
- **The phone does not find the PC after the PC slept.** Aisana reconnects by itself within about 30 seconds; if the PC hibernates instead of sleeping, network and USB links are down until it wakes. Prefer sleep over hibernation.
- **Aisana’s windows close by themselves.** An overlay that puts itself into other programs can crash the part of Windows (WebView2) that draws them; RivaTuner Statistics Server is one. In RivaTuner press **Add**, pick `msedgewebview2.exe` (it is under `C:\Program Files (x86)\Microsoft\EdgeWebView\Application\<version>`), and set **Application detection level** to **None**.

## Weather

The weather widget gets its data from [Open-Meteo.com](https://open-meteo.com/) (no key needed). Only the PC asks the internet: the phone never does, and the coordinates are rounded to about 1 km before they are sent. Turn it on in More → Integrations → Weather. Weather data by Open-Meteo.com, licensed [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/); the free service is for non-commercial use.

## Battery and burn-in notes

- A phone that is always charging at 100% ages its battery and, in the worst case, can swell. Power it from a PC USB port (low current) rather than a fast charger, keep it out of direct sun, check the case now and then, and stop using it at once if it bulges. A smart plug on a schedule helps. Aisana cannot limit charging without root.
- Pixel shift and dimming slow burn-in but do not remove it; bright static icons can still leave marks. Prefer dark button colors.

## License

MIT, see [LICENSE](LICENSE). Acknowledgements: [NOTICE.md](NOTICE.md).
