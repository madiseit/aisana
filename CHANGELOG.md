# Changelog

All notable changes to Aisana (called Decka before 0.80.0). The format follows [Keep a Changelog](https://keepachangelog.com/); versions follow [SemVer](https://semver.org/). One number covers the PC agent, the phone app and the APK.

## 1.0.0 — 2027-01-02

### Added

- **Smart mode** lets you ask Aisana to do a task on screen using your own ChatGPT or Claude Code subscription. Turn it on in **Assistant → How to work → Smart mode** after giving consent and signing in.
- Your chosen provider can receive your request, recent phrases, text you ask Aisana to work on and details from the active window, sometimes including a screenshot. Voice recognition and ordinary commands run on your PC.
- Follow the current step on the Voice Island. Expand it to see the plan, say or type a clarification, or say **Stop** at any time. If you take the mouse, Aisana pauses the task.
- Aisana asks before sending, deleting or paying. To confirm a payment, press the button on the card. A request to read a page lets Aisana read it without filling in fields or submitting forms.
- The **Text** window on the island works with selected or pasted text. Translate it, fix it, make it shorter or more polite, or ask for an explanation. Copy the result or replace the selection in the original field.
- Russian speech recognition now includes GigaAM v4 alongside the previous model. If you already have voice installed, you can download the upgrade separately. Voice keeps working during the download.

### Changed

- First launch takes one screen. Pick a language and choose **Download voice** or **Later**. You can connect a phone afterwards.
- The island shows the current step and the result of a smart task on one line. Open the card for details or dismiss it with **Esc** when the task ends.
- The voice download bar shows progress and lets you pause or continue. You can try commands in **Talk** once recognition is ready.
- Aisana can open a website you name directly. It asks before opening a program you did not name or changing a Windows setting.
- When you ask Aisana to write in a program, it starts a new document or tab unless you refer to the one already open.

### Fixed

- Stopping a smart task also cancels its pending question. Withdrawing consent stops the task and its requests. Signing out of ChatGPT no longer leaves a refreshed sign-in behind.
- A spoken or typed answer applies to the question on the card. A clarification closes the question without approving the action.
- Smart mode skips screenshots of windows with password fields and leaves password fields alone.
- Aisana checks the result after typing into a field or choosing from a list. Text that was already on screen no longer counts as evidence that the task finished.
- You can ask for a program by its file name, such as `calc.exe`. Aisana gives a newly opened window time to appear before trying to use it.
- A reminder with a date uses that date, or the next year if it has passed. Aisana asks about invalid dates. For today, it offers only times still ahead.
- Saying or typing “9:00” in reply to “At what time?” keeps the time of day from your request. For example, “tomorrow evening” gives 21:00. Selecting the 9:00 button still gives 09:00.
- A download of local smart answers that you started still offers **Continue** after a restart. Aisana explains when disk space runs out or the download is still in progress.
- Clicks on a window image now line up with the intended controls at 125% and 150% Windows display scaling.
- A translation request without a target language uses the interface language. If the text is already in that language, Aisana uses the last target language or English. It offers a download when local smart answers are needed.
- When Aisana cannot restart itself after a second window crash, a Windows notification lets you reopen it. It mentions RivaTuner if it is running.
- A timer that ends during dictation, a recording or a reply waits until you finish. Timers that end together are announced in order. A busy timers file no longer holds up the island.
- With Kazakh chosen beside Russian or English, Russian speech is no longer turned into Kazakh words, and more Kazakh commands are understood beside Russian.
- **Download again** now also repairs a damaged speech model when Russian or Kazakh is chosen.
- **Answer aloud** now reflects the selected voice. **Commands only** still shows what is installed, and settings search finds **Wait for a follow-up** and **Bar position**.

## 0.99.0 — 2026-12-30

### Added
- Timers by voice, from 5 seconds to 24 hours, with names: “set a tea timer for 5 minutes”, “how long is left?”, “add 5 minutes”, “cancel the tea timer”. A timer is kept through a restart and sleep, and shows on the island and on “Home”.
- A step-by-step guide can be led by voice: “next”, “back”, “stop”. Another request is done beside it, and the guide comes back. Esc ends it.
- A reminder with a day and no hour (“remind me on Friday to call”) asks “At what time?”: press 9:00, 13:00 or 19:00, or say it (“seven in the evening”, “half past eight”). A bare 5 or 6 for another day is asked about (“in the morning or in the evening?”). Phrases with two days, “next Friday” or a day of the thing itself (“a ticket for Friday”) go to the smart answers, as before.
- “Which one?” of the schedules has buttons.
- A backup now keeps all your data: reminders, lists, schedules, alarms, timers and memory with the buttons and settings. Before it replaces them it asks and shows the numbers.

### Changed
- The voice settings are simple: the main things on top, the rest folded; the search opens what it finds.
- The smart answers are downloaded by a button, with “Pause” and “Continue”; the commands work meanwhile. Choosing the smart mode no longer starts a download of gigabytes by itself: it asks to download first. A paused download goes on only by its button, also after a restart.
- A shortcut taken by another program is said calmly under “Shortcut”.

### Fixed
- A repeating reminder is told by where its words stand. “On Fridays at 6” in front of the text or right next to the hour repeats, also when the text itself mentions “today” or “tomorrow”. A day of its own in front of the text (“tomorrow at 9 ask about parking on Sundays”), or next to the hour with the repeat away from it, makes it once.
- “In a month at 9” or “in a year at 9” is that date, never today. “In a week and a half” is ten days, and a delay with a half never ends early.
- A window that failed comes back by itself.
- “Stop” always stops what runs: also while Aisana waits for your next words, and with other words beside it (“no, stop”). The other plain words of stop work in all 11 languages (“стой”, “остановись”, “хватит” and so on). “I will not stop” and “don't stop” do not stop anything, and with no task running the words of stop pause the music as before.
- “Stop”, “next”, “back” and “done” typed while a guide runs reach the guide.
- “Next” and “back” said without her name while a question waits move the player, and the question stays.
- “Cancel” on the card of a question closes that question only. “Play in …” taken back starts no music later.
- The wallpaper chosen for the Glass theme is kept.
- If the file of your buttons, actions or settings is held by another program when Aisana starts, nothing is written over it: the window says so and shows them as soon as the file is free.
- A button whose action was deleted no longer empties the deck: only what is broken is left out, and a copy of the file is kept next to it as “.broken”.
- If a file with your data cannot be read (busy or damaged), it is not overwritten with an empty one: Aisana tries again, keeps a copy, and tells you once in the window with an “Open folder” button.
- The deck's warnings about something deleted are shown in the language of the window.
- The gear of the small tray panel opens the settings window again; before, the window stayed blank and Aisana stopped responding.

## 0.98.0 — 2026-12-29

### Added
- When Aisana asks “to whom?”, “morning or evening?” or which of several programs or folders you mean, the answers are now buttons: on the island, in “Talk” and in the tray panel. Press one or just say it. “Send?” is still asked after you pick a chat.
- You can answer with one word, without saying her name first: “evening”, “the second one”. Typing the answer right after the question works too, instead of “busy”.
- “The day after tomorrow”, “in 3 days” and “in a week” work in reminders. A bare 5 or 6 on a named day or in a repeating reminder is asked about: morning or evening.

### Changed
- The folded menu of the window shows large icons with their own tooltips, and it opens unfolded at the first start.
- The “Deck” page in the PC window is calmer: less frames and fills, the deck itself starts higher.
- “Cancel”, “no”, “never mind” and Esc now drop the question itself, not only its buttons, whether you say it or type it, with her name or without. Nothing is typed into a chat or searched. “No, I will not come” is still the text of your message.
- Words of agreement without her name (“yes”, “yes yes”, “ok”, “fine”) no longer answer a question, so stray words cannot write and send a message.
- While a question waits, “отмени” (Russian for “undo that”) drops the question instead of pressing Ctrl+Z.

### Fixed
- The answer to a repeating reminder names the repeat (“every day at 21:00”). “After lunch” is the afternoon, “at 3:00” is 15:00 like “at 3”.
- If Aisana could not see the text in the field before she pressed “Send”, she says she is not sure it went, and nothing is pressed twice.
- Schedules: a failed read of the audio devices does not count as new headphones; a wrong time in the file switches off only that schedule; a deleted work mode is skipped and named instead of being replaced by a similar one; several finished results are all told in turn; “turn on a song every day” and searches are not taken for schedules.

## 0.97.0 — 2026-12-28

### Added
- Schedules: “when → what to do”. At a time on chosen days, when your headphones connect, or when a meeting of your calendar starts or ends, Aisana opens a program, turns on a work mode or music, sets the volume, says the weather or your day, or reminds you. Nothing that types, sends or deletes.
- Make one in a new tab, “Schedules” in “Tasks”, or say it: “every morning at 9 open the mail and tell me the weather”, “when I plug in my headphones, turn on the music”, “when a meeting ends, remind me to send the notes”. Aisana shows what it understood and keeps it only after “Turn on”. “What are my schedules?” and “turn off the schedule …” work too.
- What was missed while the PC was off is not run later: you get one note. On a locked screen only “Reminder” is shown.
- A card is answered by the word on its button (“send”, “cancel” and so on), and it says which words. Payments and passwords are still never confirmed by voice.

### Fixed
- “Send” in WhatsApp for Windows works: one question, one press, and the message goes once. If the field does not empty after the press, Aisana says she is not sure the message went; nothing is pressed twice. A slow chat window is waited for no longer than 20 seconds, and Esc or your mouse stop it at once; when the chat cannot be read, nothing is sent.
- A part of the day said before the hour counts, also with words between: “tomorrow evening at 7” and “tonight at 6” are in the evening, “tomorrow morning call mom at 6” is 06:00. Without it, 1 to 4 in a reminder is the afternoon (“tomorrow at 3” is 15:00). 5 to 11 with no day or with “today” is the nearest such time (“today at 6” said at noon is 18:00); with another day it is as said (“tomorrow at 6” is 06:00). Midnight said with a day (“tomorrow evening at 12”) is the night after that day.
- “Every morning”, “every evening” and “every night” in a reminder repeat it every day: “every evening at 9” is 21:00. An English “night” is the evening (“every night at 6” is 18:00); “каждую ночь в 6” stays 06:00.
- A number that is no time (“go to 2 shops”) sets no reminder by the clock. “Quieter” no longer starts the music.
- A folder or file with another number or another name is not opened in place of the one you said; when the name only sounds alike, Aisana shows the real name and asks.
- What Aisana answers herself after a press, about timers, lists and reminders, or in the day brief without the model is said in the language you asked in.
- “Напечатаю …” said without the name, while Aisana listens for a continuation, is not typed.
- How a task ended (for example “The mouse is yours, I am waiting”) is no longer lost while Aisana listens for a continuation.
- Two commands in one phrase are both done, also with a comma between them; what was left undone is said. A misheard “напечатай” types instead of searching.
- “Избранное” opens your chat with yourself; a folder or file is found when its name is said in one alphabet and written in the other.
- Times said aloud (“завтра в девять”, “в ноль часов десять минут”) are read the same way by reminders and schedules.

### Changed
- A calmer dark background, quieter hints in “Talk”, one accent for switches.

## 0.96.1 — 2026-12-27

### Fixed
- “Type …” and dictation work again in programs that do not tell where the cursor is: the text is pasted with Ctrl+V into the place you were in and also stays on the clipboard, and the answer says so: if you do not see it, press Ctrl+V. If the place is not sure, or the text has several lines, it is only left on the clipboard. On a button or a list nothing is typed.
- In Russian, “напечатай …”, “напиши …”, “введи …”, “набери …” (and forms such as “напечатать”, “напечатай-ка”) are typed exactly as said, without the order itself, also when the text is a question. “Набери в гугле …” and the like stay a search.
- A command that did not work answers in your language, not in English.
- The answer under the pointer stays on the island when the listening for a continuation hears nothing; Esc, “cancel” and “thanks” still take it away.
- “Press Send” in WhatsApp for Windows asks for the window a second time when it answers too late.
- Scrolling no longer waits on a window that says almost nothing about itself.

## 0.96.0 — 2026-12-26

### Added
- Connect your own AI agent (Claude Code, Codex, Antigravity CLI): it sees the window in front and clicks and types in it through Aisana, which asks you before anything is sent, deleted or run. Settings, “Connections”.
- “Open the folder …” and “open the file …” by voice: Aisana finds it in the open folder (folders also among Downloads, Documents and the others) and opens it.
- A field on the agent’s card to answer its question.
- Chats in WhatsApp: say “write to … in WhatsApp: …” and Aisana finds that chat, opens it and writes the message. It is sent only if you asked to send it and then said yes; the question shows the name of the chat and the whole message.

### Changed
- A new look of the island at the top of the screen: listening, the answer, the question and the pause.
- When you take the mouse or type while Aisana is working, she stops and waits: “Continue” or “Stop” on the island.
- Aisana now sees what is inside WhatsApp for Windows, so she can read it and press its buttons.
- A smaller ring of the assistant in small places.
- A much smaller installer: one wallpaper comes with the program, the others are downloaded when you choose them. The one you use stays.
- A search for particular files that finds nothing exact now says so, and a file of another month is not shown as the one you asked for.
- Running code from an editor (F5, “Run”) is asked about and confirmed only by a press.

### Fixed
- A new line in a dictated text no longer sends a message in a chat or runs a command in a terminal.
- Nothing typed through the screen can start a program from the address bar, the Run dialog, the Start search or a terminal.
- Pressing “Send” by voice finds the button in WhatsApp Web and Telegram, and asks again when the chat has changed.
- A press by name or by number asks before paying, sending or deleting, the same way a task does; paying only by a press.
- Programs in "Do not touch" are not opened under another name, and protected windows are not read, numbered or photographed.
- A yes belongs to the one question it was given to, and nothing is done if the window, the field or the file changed meanwhile. A spoken yes counts only for the question that was on the screen when you said it, and a click or Enter in the first half second of a question is not taken.
- Before a message is sent, the question shows its text, or says that the text could not be read.
- A phrase of two or three commands ("open Notepad and type hello") stops if you take the mouse or the keyboard in between, and it types only into the window of what it opened; a browser tab with the same name does not count. When what was opened cannot be named (keys, a terminal, a script), it types and presses nothing. After a command that opens nothing it goes on only in the window that was already in front (after “press”, also another window of the same program), and answering “Yes” in the middle of a phrase does not change that.
- Esc stops the typing at once, also between the characters of a long text.
- “Type …”, dictation and “insert it” do not follow to another window that comes forward meanwhile: the typing stops and the whole text is left on the clipboard.
- A button of several steps (and a work mode) started by voice stops on Esc: between its steps and during a pause. “Play …” after Esc no longer presses the first result.
- "Stop" and Esc are looked at right before every press and between portions of typing.
- A program or a site you did not ask for is not opened without a question, also when the text of a window asks for it.
- If Windows cannot encrypt a secret, the settings are not saved and agent access stays off.

## 0.95.0 — 2026-12-21

### Added
- A new window with five sections: Talk, Assistant, Remote, Things and Settings. Talk shows every request as a card (in progress, waiting for a yes, done); type a request in the field or say it.
- The screen helper works for you: say "open Chrome and find tickets" and Aisana clicks and types in the front window, step by step, with the steps shown beside the card. Moving the mouse pauses it, pressing Esc twice stops it; sending, deleting, paying and passwords always ask first.
- "Only show" mode: Aisana outlines where she would press and says where it is, but presses nothing.
- A "Do not touch" list: programs the helper never works in (password managers, terminals and the registry by default).

### Changed
- A phrase with a part that is not a quick command ("open Chrome and find tickets for Friday") now goes to the helper whole, instead of being cut in pieces.

### Fixed
- Kazakh: the answer about switching dictation translation off addresses you informally, like the rest of the program.

### Known issues
- The helper may not find buttons that have only an icon (for example Send in WhatsApp Web and Telegram).
- Folder search understands only some phrasings.
- Excel cells are not supported yet.

## 0.94.1 — 2026-12-20

### Added
- Say the name and the command in one breath: "Aisana, play music" no longer needs a pause after the name.

### Changed
- English commands are understood right after the name even when your main language is different.
- Common commands run without the AI model and answer faster.
- At most two languages of speech: the main one and one more. If you had three or more, the first two are kept and you are told once.

### Fixed
- After an answer, a single stray word no longer opens a site or a program or starts a search.

## 0.94.0 — 2026-12-19

### Added
- **New light glass theme** on the phone: frosted keys over your wallpaper.
- A QR code of the phone app on the pairing screen of the PC window, before the first phone is connected.

### Changed
- The PC window is simpler: connecting the first phone comes first, and the voice page is split into three parts.
- The old name is gone from the computer: the program file and its folders are now called Aisana. Your buttons, phones and downloaded models are moved at the first start; nothing is downloaded again.
- Recognition and the neural voice free their memory together with the AI model after a quiet time.

### Fixed
- The phone shows an answer in the language of the phrase, not of the phone's screen.

## 0.93.1 — 2026-12-19

### Fixed
- A spoken answer no longer breaks off in the middle of a word.
- Long lists of programs no longer break recognition.

## 0.93.0 — 2026-12-18

### Added
- **A new Aisana voice** in 9 languages, chosen in the voice list of the settings window ("Voice" downloads it, "Listen" plays a sample). A Kazakh voice, Raya, and the English voice Heart (optional) are included.

### Changed
- Quick commands are answered about 0.5 s faster.

### Fixed
- Aisana no longer carries out commands she was not given: a question is not turned into an action, "don't make it quieter" does not make it quieter, and closing a program or turning the PC off happens only after you say "yes".

## 0.92.0 — 2026-12-15

### Added
- **Kazakh commands are more exact.** With Kazakh among the speech languages, commands are recognised by a small extra model (+75 MB, downloaded only when you pick Kazakh), and only phrases from the command table are accepted, so ordinary talk is not taken for a command.
- **New phone looks.** The Studio look is finished (the key stays pressed, a lamp and the icon turn orange, the song text shines orange in the player). **Moon** replaces Material: dark opaque keys. A new **Glass**: glassy keys with a highlight, the player without a card, a white circle on pause.
- **Square keys** in every look and in both phone orientations; the free space is shared evenly at the edges.

### Changed
- Translation of dictation is switched on only by a double Shift. The voice phrase "stop translating" is removed in all 11 languages; "translate into …" still changes the language.
- A saved Material look becomes Moon on its own.
- The island is calmer: the "Listening…" capsule is smaller and has no wave, and an error has no red stripe.

### Fixed
- The Moon look can be saved.
- Kazakh: loudness and brightness can be set with a number said aloud; a Kazakh command is answered in Kazakh, with a short sound instead of a Russian voice.
- The chosen interface language no longer switches back after another setting is changed.
- In Russian Aisana speaks of herself in the feminine.

## 0.91.0 — 2026-12-15

### Added
- **Show me once.** Say "Aisana, watch", open programs, arrange windows, start music, then say "remember as work": Aisana saves it as one button, also on the phone. The island shows the recording with a timer and a step counter, then a card to remove steps and save. Keys and mouse are not recorded. If some windows are not found, the island says how many.
- Dictation can translate what you say into another language with the local model of the Smart mode (setting "Translate to", voice phrases in 11 languages, 8 second limit).
- Discord: voice phrases and catalog keys for mute and deafen; the reply says "Toggled the microphone in Discord" because the state is unknown.
- Kazakh: more commands for music, weather, time and volume.

### Changed
- New phone design prototype (variant B) and refreshed screens of the window.

### Fixed
- The phone app uses `@capacitor/cli` with the fixed `tar`; `npm audit` is clean.

## 0.90.1 — 2026-12-14

### Changed
- "Louder" and "quieter" by voice change the volume by 10 instead of 2. The buttons and the volume keys still change it by 2.

### Fixed
- In **Commands**, the search bar no longer stands out as a dark box when you scroll: it blends with the window.

## 0.90.0 — 2026-12-14

### Added
- **A new look for the Aisana window** with three styles to choose from: Moon, Graphite and Classic, each light or dark (Settings → Window style). The Home page, the island at the top of the screen and the panel by the clock got the new look too.
- **A new installer**: one small window that installs or updates Aisana with a progress ring and opens it when done. An update no longer brings back a desktop shortcut you removed.
- A downloaded language of speech can be deleted to free the disk, and downloaded again later.

### Changed
- **Commands** are compact and have a search: type a few letters to find a command.

## 0.82.0 — 2026-12-13

### Added
- **Languages of speech**: the voice settings ask which languages you speak (up to three) and show how well each one is recognised and how much it downloads.
- **Better Russian and Kazakh recognition** with a model of their own (NVIDIA, CC BY 4.0). With English beside them, a Russian or Kazakh command is answered at once, and only other phrases go to the second model.
- A new command, "open the browser", in 11 languages.

### Changed
- A dictation is typed in the language you speak it in, when you chose several.
- A command with one word slightly wrong (an ending, a letter too many) is still understood.
- One logo everywhere: installer, phone app, settings window.

### Fixed
- The player and the lyrics on the phone no longer run about half a second behind the PC.
- The "Listening" ring answers to your voice on the PC and on the phone: its size stays, the circle turns into a rounded square as you speak louder.
- Downloads of models are up to twice as fast, and the progress counts only what is being downloaded now, with its language.
- Sizes in GB and MB are written as the language of the interface writes them.
- With English and Russian chosen (without Kazakh), an English dictation is no longer typed in Cyrillic when the recognition is not quite sure.

## 0.81.1 — 2026-12-11

### Added
- While a long answer is read aloud, the tray panel and the island show the part that sounds now.
- A click on the answer in the tray panel opens the island with the whole answer, also while it is being read; the panel keeps its size.

### Fixed
- The player and the lyrics on the phone keep level with the PC (the phone and the PC clocks are compared).

## 0.81.0 — 2026-12-11

### Added
- **"Commands only" mode for weak PCs** (Voice → Mode): voice works without AI, and the language model is never started. It can be chosen on any PC.
- **Dictation without AI**: fillers, repeats and self-corrections are removed and spoken punctuation is typed, by rules.
- **Hold to talk**: turn it on in the voice settings, hold the voice key while you speak and let go to finish.

### Changed
- In "Commands only" mode voice takes about 110 MB of memory at rest (measured on the developer's PC).
- The "Listening" ring appears at once.

### Fixed
- A new request no longer shows the previous answer (such as the list of programs that use the most memory) under "Listening".
- Smart mode no longer stops understanding after a few questions, and small talk ("how are you") is shown and spoken as normal text.
- The phone can ask again and again: a request the PC ended itself no longer blocks the next ones.
- The player on the phone no longer runs ahead when the phone clock differs from the PC clock.
- Voice replies are much louder, with all neural voices at one level.
- "Open …" brings the browser or the program to the front where Windows allows it; "play music" with no player open starts Spotify.
- The reply field of the tray panel shows the answer.
- The Android icon and splash screen are the Aisana logo.

## 0.80.1 — 2026-12-10

### Changed
- Aisana now speaks to you informally ("ты" instead of "вы") in every language that has the difference, on the PC and on the phone.
- The on-screen help hint and the highlights follow the accent colour you chose.
- Small visual fixes.

## 0.80.0 — 2026-12-08

### Changed
- **Decka is now called Aisana**: new name and icon on the PC and on the phone. The installer moves the old installation over.
- The name that wakes it is "Aisana".
- The PC window is now the home of the assistant: a "Home" page, a new side menu, a "Commands" page, new colours and a new first run.
- The tray panel shows the assistant ring and its answer, with buttons for the microphone, listening for the name and settings.

### Added
- Voice commands for virtual desktops, PC information, the volume of one program, alarms, a stopwatch, unit conversion and random numbers.

## 0.79.0 — 2026-12-07

### Added
- **Many more commands without AI**, in all 11 languages: copy, paste, undo, save and other keys; browser tabs; brightness; screen recording; Windows settings pages and folders; timers; sites by name; a bit of small talk. Shutting down and restarting always ask first.
- **Weak PCs get "commands only"**: Decka no longer downloads or starts the language model there. "Smart answers" in the advanced voice settings turns it back on.
- **Second language of speech**: say what you speak besides the main language (off by default; it makes recognition a bit slower).
- **"Didn't get it — teach me"**: the last phrases Decka did not understand, with a button to say which command each one meant.
- **Keep phrases to improve recognition** (off by default): a journal on this PC only, with buttons to open and clear it.
- **"What can I say"** in the voice settings: examples by group.

### Changed
- Synonyms and common mishearings are understood ("put on music" works like "play music").
- A quiet microphone is heard better; a hint with a button to the Windows sound settings appears when it is too quiet or silent.
- Updates and release links now use github.com/madiseit/aisana. Decka will be called Aisana from the next version.

## 0.78.0 — 2026-12-04

### Added
- **Assistant widget** for the phone panel: the face with what Decka hears and answers, in four sizes (2×3, 2×4, 3×2, 4×2), one per page. Tap it to talk; it asks "Yes / No" right on the widget when Decka needs a confirmation.
- **"Voice assistant" switch** in the panel settings: turned off, the phone has no voice button, no face on the screensaver and no assistant widget, and it cannot start a recording. The PC keeps its island and wake word.
- **Face glow** setting: bright, soft or off, with a preview; at night the glow is never brighter than soft.

### Changed
- The face is readable on light backgrounds: in the light theme of the PC the island and the mini panel draw it darker, without the glow.
- The phone app must be 0.78.0 for the assistant widget and the switch.

## 0.77.0 — 2026-12-04

### Added
- **Decka has a face**: a calm ring that shows what Decka is doing — ready, listening, thinking, speaking, done, asking, an error, a long task with its percent, microphone off and sleep. The same face is on the PC island, the mini panel, the tray icon, the phone voice screen and the phone screensaver.
- **"Teach Decka your voice"** in the voice settings and as an optional step of the first-run wizard: read 25 short phrases (about 3 minutes), and Decka adjusts the microphone level, the end of speech, the wake word and the words it often mishears. The result says honestly how many phrases it understands now and before. Recordings stay on this PC and are removed afterwards unless you keep them.

### Changed
- The phone screensaver shows only the face while sleeping, without a "Sleeping" caption.
- The phone app must be 0.77.0 for the face to work on the phone.

## 0.76.0 — 2026-12-04

### Added
- **Button gestures**: a button can do one thing on a tap, another on a double tap and a third when held. Set them in the button editor under "More gestures"; a small dot marks a button that has them. A button without a double tap still reacts at once.
- **"Save this as a button"**: after a voice command (or a chain of them) say "save it as a button" — Decka asks first, then puts a button with those steps on the first free place of the current page.
- **The old phone on its charger**: new layouts dim to a quiet clock at night (23:00–07:00, a touch shows the buttons for 30 seconds), and the phone suggests switching on the battery protection of its maker once.
- **Decka asks instead of "didn't get that"**: when it is not sure, it asks one short guess ("Open Spotify?") — "yes" does it, "no" asks for other words. Dangerous commands are never guessed.
- **More accurate recognition** in the voice settings (off by default): a larger model for PCs with a 6 GB video card; it is downloaded when switched on.
- "Start <something> on YouTube" works like "play <something> on YouTube".

### Changed
- Decka understands careless speech better: the recognition is told the names of the programs and buttons of this PC before every phrase.
- One look across the settings window: the same search field everywhere, even padding of cards, example phrases as chips.
- Updates also accept the releases of the repository after its planned move to github.com/madiseit.

### Fixed
- A command said with "don't" ("don't play anything on YouTube") is no longer carried out; Decka answers "OK, I won't". All 11 languages.
- The music is lowered only when someone actually speaks during the wait for a follow-up, not for the whole four seconds.

## 0.75.0 — 2026-11-30

### Added
- **Several commands in one phrase** ("open Notepad and turn it up"), up to three, one after another; a command that fails stops the rest and Decka says what did not work. All 11 languages.
- **Music in a program**: "play music in Spotify" opens it if needed and starts the music; "play <song> on Spotify" looks the song up and starts the first result.
- **YouTube**: "play <something> on YouTube" opens the search and starts the first video. If the first result cannot be started, the search stays open.
- **A conversation**: after an answer (and after it is read aloud) Decka waits 4 seconds for the next command, said without "Decka"; a thin line on the island runs out meanwhile. "Thanks", "that's all" or "stop" ends it. "Wait for a follow-up" in the voice settings: off or 2–10 seconds.
- A short soft sound when Decka starts to listen (the name, the key or the phone button); "Sound when listening starts" in the voice settings switches it off.
- **Lyrics by voice**: "show the lyrics" opens the island with the words; "hide", "remove it", "collapse" said alone fold it back while the words are open, without switching the words off.

### Fixed
- A long answer is read to its end: it was cut off when the island closed after four seconds.

## 0.74.0 — 2026-11-30

### Fixed
- "Open Spotify" and other programs by voice: apps from Microsoft Store are found too, names are understood when they are heard a little wrong or in Cyrillic, repeated words of the recognition are dropped; Decka asks "which one" for close names and says when a program is not found.
- "Read the selected text" reads the selection in browsers and messengers, not the text under the mouse.
- "Show / hide the lyrics" by voice does what the "Text" button of the island does.

### Added
- **New voice commands** in all 11 languages: wind the track ("skip forward 30 seconds", "a minute back"), maximize, minimize or close the window in front, switch the microphone off and on, "what can you do" (opens the list of phrases), "stop reading".
- The USB line of the Phone page says whether a phone is connected by cable; the long pairing link is behind "Show link", with a copy button.

### Changed
- **Voice understands new wordings much better.** Many commands said in your own words are now done at once, without the model, and the model chooses the command more reliably. On phrases it was never prepared for, the share of right answers rose from 71–82 % to 81–88 % depending on the language, and wrong "dangerous" answers fell from 38 to 16 out of 1,505.
- Something is taken off a list only when the phrase speaks of a list; a window or a tab is closed only when it is named; forgetting a fact needs a word like "forget" or "memory".
- After a paused download the button says "Continue (… GB left)".
- A newer PC no longer asks to update the phone app: the phone says "Update the phone app" only when the app is older than the PC needs (0.74.0). Releases without changes to the phone app come without an APK.

### Security
- At most 8 connections of one device and 64 together may wait for the handshake.
- The checksum file of an update and its signature are read no further than 64 KB.

### Fixed
- On the phone, the "Now playing" widget of a small size no longer runs the title into the header.
- German and Japanese labels of the settings.

## 0.73.0 — 2026-11-30

### Changed
- **The phone app**: buttons at least 44 px high, the last rows of the menus no longer hide under the edge of the screen, no scroll bars on the service screens.
- **The wording of 11 languages** was revised: untranslated strings translated, the same words for the same things.
- **Report a problem** (About): the content of the file is shown before it is saved. The logs of the last day go into it, and folders of the user read `%USERPROFILE%`. Nothing is sent.
- **First start made clearer.** The phone step links to the page with the app, the guide's buttons stay in sight, the voice step shows the time left and says that the download runs in the background (it can be paused and continues later), and the last step says what is true: how to talk to Decka, that voice is still downloading, or that it is off.
- Right after the voice download the helpers start once in the background, and the first answer of a started model may take longer: on a new installation the first question could fail with "Something went wrong".

### Security
- A pairing code pairs one phone, also when two answer it at the same moment (until now both could be paired).
- The name a phone gives itself is kept as one line of at most 64 characters.

### Fixed
- "Quit" no longer waits for a voice helper that is still starting, and stops everything within 5 seconds.
- A microphone that stops under load is listened to again after 2 seconds (three times), then once a minute.
- A silent installation (`/S`) remembers the language of the installer.
- Lines of `voice.log` written at the same moment no longer run into each other.
- The tips of the button editor no longer cover the buttons of the first-start guide.
- The size of the voice download is shown rounded.

## 0.72.0 — 2026-11-29

### Added
- **Neural voices for the answers and "read aloud"** (Settings → Voice → Reply voice): Russian, Kazakh, English, German, French, Spanish and Portuguese, one or two voices each, 28–63 MB, downloaded when asked, "Listen" before using one. Where no voice is downloaded, the voice of Windows reads, as before. The first voice also brings espeak-ng (GPL-3.0, a separate program from its author's releases).
- "What time is it", "what is the date today / the day of the week" are answered at once, without the model.
- "Minimize all windows" and "show the desktop" work without an action of their own (Win+D); your own action still comes first.
- Holding the microphone button on the phone keeps the recording open through pauses until you let go (at most 30 seconds). Update the phone app for this.

### Changed
- **Voice understands more everyday phrases in all 11 languages**, with and without "Decka" and "please"; many common commands no longer need the model.
- A question or a negation ("how do I turn off sleep mode", "don't lock my screen") never runs a dangerous command. Closing a program, pressing something on the screen, removing from a list and forgetting a fact now also need their word in the phrase.
- When voice starts, speech recognition loads first and the model after it. A slow start is waited for as long as the helper keeps working (up to 10 minutes); it counts as failed after a minute of silence.
- The settings window: larger orientation cards, centred accent colours.

## 0.71.2 — 2026-11-29

### Changed
- **The island with a song is a small player**: a notch at the top edge of the screen with the time and a track bar that can be dragged, the cover, the title and the artist, and "previous / pause / next". The background lets the screen show through, there is no shadow. While Decka listens or answers, its orb takes the place of the cover.
- **The words of a song can be hidden or pinned from the island**: "Text" hides them and brings them back, the pin keeps them on a pause. In the settings the same modes are now called Hidden, Auto and Pinned. Hiding the words no longer hides the player.
- **A denser settings window**: short sections stand side by side, page headers are lower, the integration cards open with a click, notes use the whole height of the window. Theme previews are whole in portrait, empty voice sections take one row, the favourites of the mini panel are a grid, the list of actions has a search.

### Fixed
- **A phrase said into the phone ends by itself** also in a noisy room or with speakers on: the PC ends the recording 1.2 seconds after the speech, instead of at the 30 second limit. A second tap on the microphone ends it and sends it.
- **Voice no longer offers to lock the PC, put it to sleep or record a note when nobody asked.** The model's choice of these (and of a work mode) counts only when the phrase has a word for it; otherwise it is asked once more, then Decka says it did not understand.
- A phrase that names an action or a button ("show desktop", "open calculator") runs it at once, without the model; "minimize all windows" runs the action that shows the desktop.
- A work mode that does not exist is answered in the language of the interface, or runs the action of that name.
- "What is the weather tomorrow" answers with tomorrow (and the day after it), not with today.
- **The first start of voice on a slow PC no longer ends in errors.** While the model loads, the phone and the island say "Loading the model…" and the request waits for it. A start that ran out of time is tried again at the next request (not sooner than a minute later) instead of waiting for "Retry".
- The note of an older version that the model runs on the processor is forgotten once at the update: the video card is tried again.
- A video card that was only too slow is no longer remembered as one that cannot run the model; the processor is kept only after two errors of the card in a row.
- The first voice request from a phone is no longer refused with "too many voice chunks" when the PC was busy for a moment.
- "Check voice" says a microphone that sends silence works and is quiet, instead of reporting no sound.
- **A headset that sends pure silence is no longer taken for a broken microphone** in dictation, voice commands and meeting notes: a command in silence ends with "Didn't catch that", a note goes on through a pause. A microphone fails only when it sends nothing at all for 3 seconds or Windows reports an error.
- **Reading aloud on speakers no longer stops itself**: "stop", "enough" or "Decka" in the sentence being read is ignored; the other words still end the reading.
- **The settings window and the island come back by themselves** when the browser component of Windows (WebView2) crashes, which overlays of other programs can cause (for example RivaTuner Statistics Server): Decka restarts once.
- The brief of the day, reminders and lists are answered with the data of the PC only; the model could replace it with words of its own, such as a time it made up.
- The log has a line for every permission request of Claude Code and Codex, also when it is not shown on a phone.

## 0.71.1 — 2026-11-28

### Added
- **"Stop" by voice**: while Decka reads aloud, "stop" («стоп», «хватит») or "Decka" ends the reading in about half a second to a second; the island says how to stop. It needs the downloaded files of the wake word; without them Esc stops the reading. Esc now also stops a spoken answer.
- Voice settings show what the wake word is doing: listening, silence from the microphone, or why it is not running.

### Fixed
- **The wake word "Decka" works again in a quiet room.** A headset that sends pure silence was taken for a broken microphone, and after a few such failures the word stayed off until its setting was changed. A microphone that really fails is now tried again every minute.
- **A translation that cannot be put over the selection is shown on the island** (six lines, scrolled, for 20 seconds) with "Copied — paste with Ctrl+V".

### Changed
- The island with music uses less processor: about 5 % of one core as a bar, 9 % in the compact view (the target of 7 % is not reached), 11 % expanded.
- "Change the voice" with a single Windows voice of the language says where to add another one.

## 0.71.0 — 2026-11-28

### Added
- **Answers read aloud sound like speech** (the voices of Windows): markup, code, emoji and addresses are left out, every line ends with a pause; in Russian, English and Kazakh numbers, percent, degrees, times, dates and units are said in words.
- **Speed of speech** in Voice settings (0.80–1.30, 1.05 by default), and by voice: "speak faster", "speak slower", "change the voice" (another installed Windows voice of the language).
- A text in Russian is read by a Russian voice when one is installed, also from "read aloud" and the button of an answer.

### Not in this version
- The neural voice (Piper): the speech engine Decka uses no longer carries the part that turns text into sounds, and the free replacement is under another licence. The decision is open.

## 0.70.1 — 2026-11-28

### Fixed
- **Voice from the phone's microphone works** (it never carried a command to the PC): a request no longer hangs the PC, and the sound goes in portions the PC accepts. **Update the phone app to 0.70.1.** When nothing comes of a request, the phone says why: no connection, voice control off on the PC, the PC busy, no sound.
- **"Translate the selected text"** says "Done" only when the text on the screen really changed. For text of a web page the result goes to the clipboard; when the paste cannot be seen, Decka says so and leaves the result on the clipboard.
- **A command heard slightly wrong** («за кровь хром» for «закрой хром») is understood when only one meaning is possible; closing a program this way asks first. The recognition is told the words of frequent commands.
- **Quitting** always ends in a few seconds and takes the helper programs with it, also after a crash; leftovers of an earlier run are ended at the start.
- **Layout editor in portrait**: tiles stay inside the grid, empty cells and the drop highlight match the tiles, a warning when a layout does not fit; captions of catalog keys, folder dots, narrow widgets, preview data as on the phone.

### Changed
- The island with music uses 2–6 times less processor (the target is not reached in the compact view).
- Wake word: fewer misses at the middle sensitivity without new false alarms (measured with synthetic voices only).

## 0.70.0 — 2026-11-27

### Added
- **Wake word "Decka"** (experimental, off by default; Voice settings): say "Decka" or «Декка» instead of pressing the voice key. It runs offline in a process of its own (about 38 MB downloaded the first time, Apache-2.0 model); the sound is not saved or sent. The microphone closes while a note is recorded or a program is in full screen; the tray icon carries a dot while it is on. **Its accuracy and load have not been measured yet.**
- **Calendar** from an ICS link (Google, Outlook), no sign-in: a widget with the next events and **Join** for Zoom, Meet and Teams, "what do I have tomorrow" and "when is my next meeting" by voice, a quiet note five minutes before an event. The link is kept encrypted on the PC and meeting addresses never go to the phone.
- **Mini panel in the tray**: a left click on the icon shows the player, volume, microphone, up to six favourite actions and the next meeting; it does not take the focus and closes with a click outside or Esc.
- **Several PCs on one phone**: pairing a new PC adds it to the list; switch in the phone menu; when the PC is silent the phone offers one that answers.

### Changed
- The left click on the tray icon opens the mini panel; **Open settings** is in the panel and in the right-click menu.
- Phone keys: the icon is 40 % of the key's height, the caption 13 px medium.
- "Other PC" and "Pair again" on the phone no longer forget the saved PC.

## 0.61.0 — 2026-11-27

### Added
- **Check connection** for mail: five steps (server address, connection, encryption, sign-in, inbox) with the time of each; every failure says why (wrong password, app password needed, OAuth only, encryption, server, no answer) and what to do.
- **Save a problem report** (About): a ZIP on the desktop with versions, hardware, the end of the logs without your texts, settings without passwords and the result of "Check voice". Nothing is sent anywhere.
- **Backup** (Settings): buttons, layout, work modes, guides and settings in one `.decka` file without passwords; before restoring, Decka shows what changes and what the file's buttons start, and keeps a copy of the present state.
- **Portrait on the phone**: held upright, a landscape grid turns into portrait with the keys in the same order.

### Changed
- **A calmer, more consistent look** on the PC, the island and the phone: one scale of spacing, type, corners and motion; settings rows with icons; Phosphor icons in the settings window.
- The **phone grid fills the whole screen**; tiles adapt to their size, catalog keys are captioned in the phone's language, page dots are easier to see and touch, a swipe names the page.
- Phone **menu, pairing, toasts, screensaver and hold-to-confirm** redrawn; at most two toasts at the bottom, swipe them away.
- The **first-run guide** is three steps: connect the phone, turn on voice, done.
- **Meeting notes** open with the summary; the full text is folded, the header shows the date and the length.
- The **settings window opens faster**: its pages load when shown and only the icons it uses are included.
- **Look → Theme**: each preview takes the whole width of its card.

### Fixed
- A key made from the catalog keeps its link to it: its caption follows the phone's language until you rename it.
- The digits of a 1×1 **timer** no longer touch its ring.
- **Mail and Home Assistant over HTTPS did not work** in the installed application: setting up the encrypted connection stopped with an internal error, so the mailbox showed nothing.

## 0.60.0 — 2026-11-27

### Added
- A **work mode with focus minutes** starts a focus timer; at its end the island says so and the phone shows a toast.
- **Phone battery** on the PC: the battery widget shows the phone, the voice answers about it, and the island says "Phone: 15%" when it runs low off the charger.
- **What eats the memory**: ask "what is eating the memory?" and the island lists the five heaviest programs with a Close button each. Closing asks first, is polite (the program can save), and force needs a second yes; Windows' own parts, other users' processes and Decka are never offered.
- **Screen help in games and pictures**: when a window says nothing about its buttons, its text is read from a picture of it (Windows' own offline recognition, in memory only), and "where is", "press" and the guide work on the words.
- **Home Assistant**: the address and a token (kept encrypted), "ha" keys that switch a device, button states that follow it live, and voice for the devices you chose (locks and doors ask first).
- **Meeting notes**: say "start a note" (or use the island or a `notes_record` key) and Decka records the microphone and the PC sound, writes it down with the local whisper and sums it up (summary, decisions, tasks, questions) into a Markdown file on this PC. A red dot with a timer stays on the island while it records; nothing leaves the PC; the sound is deleted unless "Keep the sound" is on.

### Changed
- **Voice understands Russian better** (85 % -> 95-97 % of the test phrases; English 92 % -> 97 %): built-in programs by their Russian names, series of reminders, adding to lists, and questions that are answered instead of searched.
- The **step-by-step guide** waits for Windows to say the window changed instead of reading it over and over: about eight times less processor while it waits.
- Without a video card for speech, the **lightweight recognition** is on by default (a choice made by hand stays; an installed large model is not replaced by itself).
- The part of the model that looks at the screen (about 1 GB of memory) is loaded only while **Screen help** is switched on; asking about the screen with it off offers to switch it on.

### Fixed
- Big or slow windows were read as empty by the screen help ("did not find it") when reading took longer than 0.3 s; what was read is now kept.

## 0.51.1 — 2026-11-27

### Added
- **Lightweight recognition** (Settings -> Voice): a small speech model for PCs with 8 GB of memory or less - about 0.4 GB less memory and several times faster without a graphics card, somewhat less accurate.
- **A button added by voice goes to the page on your phone**: the phone now tells the PC which page it shows.
- A webhook key says on the phone which status code came back, or that nothing answered.

### Changed
- **Memory**: hidden island and highlight windows rest in a low memory mode; the highlight window closes 30 seconds after it is done.
- "Where is ...?" and "press ..." asked while the model is still loading wait for it ("Loading the model...") instead of saying "not found".
- A missing icon file shows as a default icon instead of rejecting the whole layout.

### Security
- Webhook header values are stored encrypted (Windows DPAPI); existing ones are converted at the first start.
- The agent answers only requests addressed to an IP address, `localhost`, this PC's name or `<name>.local` (protection from DNS rebinding); other names go into `server.allowedHosts` in `config.json`.
- Voice text commands keep your whole clipboard (pictures and files too) and restore it; the text Decka puts there for a moment stays out of the clipboard history and the cloud clipboard.

## 0.51.0 — 2026-11-26

### Added
- **Dictation orb**: while you dictate there is only a 24 px orb next to the text cursor; if there is nowhere to type, the text waits on the clipboard and a bubble says so.
- **The island rests as a thin bar** at the top edge while music plays; pointing at it opens three lines of lyrics. Settings -> Voice: bar or lyrics, height, left / centre / right.
- **Music is turned down while Decka listens** (to 20 %) and comes back; a setting turns this off.
- **Answers aloud** (off by default): a short answer is read by the Windows voice of your language; a new request or "stop" cuts it.
- **Screenshots**: "take a screenshot", "window screenshot", "screenshot a region" and three new keys; to the clipboard and `%TEMP%\Decka\shots` (kept 7 days).
- **Windows light / dark theme by voice**.
- **Add a button by voice**: ready-made keys of the library, shown as a draft and saved only after "yes".
- **Webhook key**: an HTTP GET or POST set up on the PC; plain `http://` only to this PC and the local network.
- **What you can say**: the full command list with search in Settings -> Voice; a **Screen help** page in the menu; every integration has a card.

### Fixed
- **The island no longer takes the focus**: dictation types into your field and "translate the selected text" works on the selection, not on the words "this text".
- **Dictation and text commands with a Russian or Kazakh keyboard layout**: `Ctrl+C` / `Ctrl+V` were typed as letters. The Windows 11 Notepad no longer garbles dictated text.
- **"Yes" answers a question on the PC**: say it, or press the button inside the island; the Screen help download shows its percent.
- A phrase that the recognition repeated several times is used once; "play music" starts the music instead of toggling it.
- Better contrast and tidier search boxes in the settings window and on the phone.
- "Where is the Save button?" finds Save: the word "button" is no longer searched for as part of the name; the answers of the screen help are in your language.
- The frame of the screen help is drawn: its window had no permission to receive what to highlight (since 0.50.0).

### Changed
- **Memory**: the model and the speech recognition leave the memory after 10 quiet minutes (Settings -> Voice: 1-60 minutes, or keep them loaded); the island says how long the next load takes. The model server takes about 0.5 GB less.

### Security
- `voice.log` no longer holds the texts of answers; texts written by earlier versions are removed at the first start.
- Shutting down, restarting, signing out, sleeping and emptying the recycle bin by voice always ask "yes".
- Updated `url` and `cookie` (RustSec advisories); a download longer than expected is stopped; the island window has fewer permissions.

## 0.50.1 — 2026-11-26

### Added
- **Check voice**: a button in Settings -> Voice tries the chain step by step — microphone level, a spoken phrase turned into text, the assistant, and what the command would do (nothing is pressed) — with the time and the reason of each failed step.
- **Command stages on the island**: what was heard, what was understood, then the action.

### Changed
- **Weak PCs**: the assistant now takes only as much video memory as the card has to spare, runs on the processor when the card is too small or fails to load it (and remembers that), and the settings suggest the light 2B model on a PC with less than 12 GB of memory.
- **Speech recognition without the assistant**: if the assistant cannot start, recognition and the instant commands keep working.
- **Island, music**: three centred lines — previous, current, next — in a 440 px panel with larger text; the height no longer jumps.

### Fixed
- **Voice errors say what is wrong**: video memory, memory, damaged model file (with "Download again"), busy port, stopped process, microphone or recognition, instead of "Voice stopped" or a raw log line.
- **Voice on a PC with 2 GB of video memory**: the model no longer fails with a loading error because everything was put on the card.
- **Settings**: a main button under the mouse pointer no longer turns grey with unreadable text.

## 0.50.0 — 2026-11-26

### Added
- **Show me where**: ask `where is Save` and a frame with a short bubble lights up that button in the active window; `not that one` goes to the next candidate. Nothing is guessed: only elements that really exist in the window can be shown.
- **Press, scroll, close a tab by voice**: `press this`, `press Export on the screen`, `scroll down`, `close the tab`. It acts only when you say so; a button named like Delete, Send, Pay or Buy waits for your "yes" first.
- **Step by step guide**: `how do I save as PDF` leads you through a program one button at a time, with a card in the island (goal, step, hint, Back, Stop) and `next` / `back` / `stop` by voice. While the assistant thinks it shows how long it will take.
- **Saved guides**: after a guide you can keep it (`remember how to ...`), or record your own clicks; the next time it runs without the assistant. They are listed, renamed and deleted in Settings -> Voice. Everything stays on this PC.
- **Read aloud**: `read aloud` reads the selected text (or the text under the mouse) with the Windows voice; `stop` cuts it.
- **Work modes**: `remember the layout as work` saves the open programs and where they are; `work mode` opens what is missing and puts the windows in place. Only the programs of the saved mode are ever started.
- **Notices**: short quiet notes on the island when memory or the processor stays overloaded, a device battery is low, the disk is nearly full or an AI limit is almost used up (once in 30 minutes, never over a full-screen program; a switch in Settings -> Voice).
- **Extended model**: Qwen3.5 9B can be chosen in Settings -> Voice on a PC with 16 GB of memory or 8 GB of video memory (the download size is shown first; one model at a time).
- **Voice phrases** for all of this in 11 languages; "weather in <city>" understands another city in every language.

### Changed
- **Voice accuracy**: reminders named with a clock time are understood without a day; more phrases (which monitor, move the window, summarize, formal, casual) are answered instantly without the assistant; short examples help it choose between look-alike commands.

### Fixed
- **Island readability**: the compact island with song lyrics no longer lets the wallpaper show through; only its text and orb dim at rest.
- **Idle island**: a hidden island stops listening to the music level and reporting its size, so it costs nothing while you don't see it.

## 0.40.1 — 2026-11-25

### Added
- **Island, answers**: the answer buttons are now icons (Copy, Insert, Speak, Try again, Language) and the language menu opens below the panel. A "Copy code" chip appears only when the answer contains a code block.
- **Island, music**: the compact island with a song is a fixed 520 px wide. The sphere is 48 px and moves with the music; on hover Play/Pause appears over the sphere and Next beside it. Before the first lyric line it shows the title and artist with "Lyrics in 0:12", or three dots while the lyrics are being searched for.
- **Voice**: "status battery" answers with the PC and Bluetooth devices.

### Changed
- **Island**: a solo sphere opens into the answer smoothly; the window follows the size of the panel; the panel is a little less transparent (96 %) in both themes, and a light panel has a clearer edge on light wallpapers.
- **Performance**: the sphere is drawn from pre-rendered dots (480 in the solo view, 160 small), at 30 fps while active, 15 fps at rest, and nothing while the window is hidden. The useless blur behind the panel is gone.

### Fixed
- **Island**: a song without a lyric line no longer says "Listening..." and the sphere no longer shows the listening state.
- **Voice**: "weather in Paris" no longer answers with the weather of your city; it goes to the assistant instead. Reminder examples and tool descriptions are clearer for the model.

## 0.40.0 — 2026-11-25

### Added
- **The island**: one small window at the top of the screen replaces the voice pill and the lyrics strip. It shows what the assistant hears, thinks and answers, with a living sphere that reacts to your voice, and the song lyrics: a thin tab when nothing is going on, the current and next line when a new song starts or when you point at it. It lets clicks through everywhere except on itself and hides over full-screen programs (except the voice).
- **The assistant knows your panel**: ask `what's the weather`, `how loaded is the processor`, `how much memory/disk is free`, `what is playing`, `when is my next reminder`, `ai limits`, `phone battery`, `which program is active` - the answer comes from the widgets on this PC (never from the internet), with numbers. No data or the widget is off: it says where to turn it on.
- **Continue the conversation**: for 30 seconds after an answer you can say `shorter`, `more polite`, `and in German`, `another option`, `insert it`, `copy`, `read it aloud`; the island also has buttons (Copy, Insert, Speak, Try again, Language). Nothing is kept on disk.
- **Say the text, not select it**: `how do you say "thank you" in Chinese`; a draft reply to the selected message (`reply`). The selected text is now read through UI Automation first, so your clipboard is left alone when the program supports it.
- **Hide or show lyrics by voice**: `hide the song lyrics` / `show the song lyrics`.
- **Hints by context (off by default)**: when the island opens, `More -> Voice -> Hints from the active program` lets it offer Translate / Explain / Reply (for the selected text; Reply in mail and chat programs) or `What is this error?`. It only looks at the program name, the window title and the selection, once, and stores nothing.
- **Slow answers say so**: before a question about the screen the island shows `Looking at the screen... ~N s` with a bar; N is the average of your last five such questions; `Stop` cancels.
- **Phrases in 11 languages** for the new commands, and a check set for each.

### Changed
- The settings window uses the shared radio and time controls everywhere (arrow keys work in radio groups).
- `tools/voice-eval.mjs` now sends the real prompt of the agent (`voice-prompt-dump`), so the accuracy numbers match what the assistant does.

## 0.30.0 — 2026-11-24

Version 0.22.0 was built but never published; its changes are part of this release.

### Added
- **Recurring reminders in the settings window**: pick `Every day` / `Weekdays` / `Every <weekday>` next to the time; the list shows a repeat badge, and a repeat can be switched off again.
- **First-run wizard restyled**: step bar, one language selector, set cards with the shared checkbox, and an empty-deck screen on the phone that says what to do next.
- **Lyrics on the PC**: while a song with synced lyrics plays, a small click-through strip at the bottom of the screen shows the current and the next line (`Integrations -> Lyrics -> Lyrics on this PC`: `Off` / `Auto` / `Always`, default `Auto`). `Auto` shows it while a song plays (it does not depend on the phone), hides it 3 s after the song is paused, and hides it over full-screen programs; `Always` shows it whenever a song with synced lyrics plays. No new network requests.
- **Phone widgets and screens (0.30)**: every widget has one look in all four themes (a small header, equal corners and padding, quiet empty and waiting states, skeletons, numbers that move smoothly, the cover colour of `Now playing` as the tint of its tile); the service screens (pairing, link lost, update, permission, menu) were redrawn.
- **Hourly weather**: the weather widget shows the next six hours (`HH:mm`, icon, temperature) from Open-Meteo; the brief of the day says `Rain expected around HH:mm` when the data shows precipitation in the next six hours.
- **Song lyrics (off by default)**: `Integrations -> Lyrics` switches a lookup on lrclib.net (only the artist, the title and the length of a song are sent, once per song; nothing at all while it is off). The large `Now playing` widget shows the lines with the current one bright; a long press on the text shows `-0.5 s` / `+0.5 s` to fix a version that does not match, the shift is kept per song. Cache on this PC: at most 500 files.
- **Recurring reminders**: `every day at 9 am`, `по будням в 8:30`, `каждый понедельник в 10 вечера` (Russian and English phrases; other languages through the model). A series fires, then moves to its next time; deleting it removes the whole series; after the PC was off it is one `Missed` notification per series.
- **Keyboard in the settings window**: a visible focus and Tab order on every page, dialogs and pickers close with Esc.
- **Voice phrases for `calc` and `ask`** in all 11 languages; fast-path phrases for opening a site (`открой сайт github.com`), maps search and dictation.
- **New settings window (T23)**: one sidebar menu for everything; a search box that finds a setting by its name in the language of the window and jumps to it (for example `микрофон` scrolls to the microphone row in Voice and highlights it); settings as rows with switches and controls; an integrations catalog with cards; window theme System / Light / Dark with Mica; autosave (400 ms, rolls back on an error); a colour picker; a new reminders list with a time picker (a new reminder defaults to an hour ahead, :00 or :30).
- **Calculator by voice**: `54 умножить на 114` answers `54 × 114 = 6156` (our own parser, no model; `+ − × ÷ ^ %`, brackets, square root, `20 percent of 150`, in 11 languages). Division by zero is answered, not guessed.
- **Short answers by voice**: a question that is not a command (`how many days in a leap year`) is answered by the local model in at most 60 words. When it cannot know offline (news, rates), the pill asks `search the web?` and opens the search only after a yes.
- **Reminder times by voice**: `в 22.14`, `в 2215`, `22:14`, `в 10 вечера`, `через 5 минут` are read exactly and cut from the text of the reminder (they were saved at the wrong minute before).

### Fixed
- **Long press on a key or widget never opens the phone menu or a system menu** (especially the voice button); the menu opens only on empty space. Pressing the microphone with the menu open closes the menu, and a socket that closes during a recording ends it quietly.
- **Settings window**: native checkboxes, selects and `details` replaced by the shared controls everywhere; the `Phone not connected` strip is a banner like the others; repeat of a reminder can be switched off again.
- Text contrast in the settings window and the integration cards.
- **Voice pill stuck in `Listening…`** after several commands in a row: a late microphone-level update re-created the pill after it was closed; all pill commands now go through one ordered queue.
- **Settings search** found nothing for words like `микрофон`: every page and setting is now searchable in all 11 languages.
- **Keys page in a narrow window**: the preview keeps its width and the library becomes a button below 1100 px.
- **Claude / Codex widget 2×1** shows both limits (5 h and weekly) as two small bars.
- **Mail form**: errors are shown in the language of the window.
- **Window theme** is kept when the layout is saved.
- **Voice**: a template such as `убери {item} из {list}` no longer swallows a request to shorten a text; `release:apk` no longer hangs on the Gradle daemon.
- Checks: 500 reconnects of a phone and 50 abrupt drops leave no connection, subscription or task behind; the messages `list_toggle`, `notif_open`, `notif_dismiss`, `perm_answer` and `lyrics_offset` have a limit of 20 per second and ignore ids that the PC did not issue.

## 0.21.0 — 2026-11-23

### Added
- **Smart dictation (T22.10)**: press Ctrl twice quickly (left or right; `Ctrl+C`, `Ctrl+V` and other chords do not count) and speak; the text goes through the local model (`clean`: punctuation and capitals, fillers removed, self-corrections applied, spoken lists as lines, nothing added; a guard falls back to the raw text when the answer is much longer or shorter, brings new words or takes more than 3 s). A personal dictionary (up to 500 words) is handed to speech recognition and to the model. Up to 300 characters are typed, longer text is pasted through the clipboard and your clipboard text comes back after a second. One tap of Ctrl or a pause of 2 s ends it, `Esc` cancels. Trigger (double Ctrl, a shortcut or off), mode (`Clean` / `Raw`) and the dictionary are set in `More -> Voice -> Dictation`. The pill says `Dictating...` with a microphone.
- **Selected text (T22.11)**: `polite`, `shorter`, `fix`, `translate` (11 languages), `formal`, `casual` replace the selection (Ctrl+Z undoes it); `summarize` and `explain` show the answer on the pill and the phone. Nothing selected: `Select text first`; more than 6000 characters: `The text is too long` (11 languages).
- **Help with the screen (T22.12)**: `what does this error mean` looks at the active window only (in memory, scaled to 1280 px, never saved or logged). The optional `Screen help` package (the projector of Qwen3.5, Apache-2.0, about 0.67 GB) is downloaded after you agree; the model server restarts with it.
- **Reminders and lists (T22.13)**: `remind me in 10 minutes ...`, `... tomorrow at nine ...`, `... on Friday at 8:15 ...`; `what are my reminders`; `add milk to the shopping list`, `what is on the list`, `remove milk`, `delete the list` (asks first). A reminder arrives as a Windows and phone notification; what was missed while the PC was off comes once as `Missed: ...`. The phone widgets `Reminders` and `List` (2x1 and up; tick marks answer at once and roll back if the PC refuses; `list_toggle` carries only ids the agent issued) and the window `More -> Reminders` (reminders with `Show done`, lists with their items) edit the same files by hand. A reminder that falls due also shows its text on the pill for 5 s.
- **Brief of the day (T22.14)**: `good morning` / `what do I have today` tells 3-5 sentences from the weather, unread mail, today's reminders, open lists and the limits of Claude and Codex; a number or name that is not in that data is refused and the plain facts are shown.
- **Memory (T22.15)**: `remember that Aigerim is my wife` (only after such a phrase), `forget Aigerim` (asks first); up to 20 fitting facts go to the model with each request. Nothing is learned by itself and no phrase is recorded. `More -> Voice -> Memory` lists the facts (edit in the row, delete, `Forget all` after a question, `N / 200`).
- **Voice phrases for the new tools (T22.10b-T22.15b)**: fast-path phrases and evaluation phrases in all 11 languages (from the second agent), checked for slots that would swallow another command (`open {list}`, `screen {text}` removed).

## 0.20.6 — 2026-11-23

### Fixed
- **Phone microphone**: `RECORD_AUDIO` and `MODIFY_AUDIO_SETTINGS` were missing from the APK of 0.20.5 (the manifest change of T21.17 was not committed), so the voice button could not use the microphone. Both permissions are declared now, and `release:apk` checks the built APK (`aapt dump permissions`: RECORD_AUDIO, CAMERA, INTERNET) and fails if one is missing.

## 0.20.5 — 2026-11-23

### Fixed
- **Phone: a way out of "no link" (T21.15)**: the phone retries by itself (at once, then after 1, 2, 5 and 10 s, then every 10 s, and at once when the app comes back or the network returns). After 8 s without a link a card appears over the dimmed layout: `Can't reach {pc}` with the reason (the PC does not answer / the PC does not know this phone any more) and the buttons `Try again`, `Connect again`, `Use another PC`, plus a folded `Why?`. A rejected key stops the background attempts and keeps the saved PC until a new connection has succeeded. `More → Connect again` is always there; scanning the QR of the same PC again updates its record instead of adding a second one (11 languages).
- **Agent: "not listening, os error 10048" (T21.16)**: a busy port is retried for 15 s (0.5, 1, 2 s), so the old copy still closing after an update no longer leaves the agent deaf. If another program keeps the port, the Phone tab names it (`Port 9247 is used by {app}…`) and `Try again` binds again without restarting the agent.
- **Phone voice button (T21.17)**: the app now asks for the microphone (`RECORD_AUDIO` was missing, so every tap was cancelled after 0.1 s); a refusal says `Allow the microphone for Decka in Android settings`. Releasing the button before the microphone has opened ends the request instead of cancelling it. A long press no longer opens the system context menu.

## 0.20.4 — 2026-11-22

### Changed
- **Stage-based watchdog**: individual timeouts per stage instead of a global 30 s limit: listening (30 s), model loading (up to 120 s), recognition (its own limit, see below), and AI inference (20 s). The watchdog timer resets at each stage transition.
- **Background pre-warming**: `llama-server` and `whisper-server` start in the background immediately upon pressing the hotkey or tapping the voice button, parallel to speech recording. The "Loading the model…" pill is only shown if the server is still loading after the phrase finishes.
- **Speech recognition on the video card**: on an NVIDIA card with 2 GB or more the GPU build (cuBLAS) of `whisper-server` is downloaded (whisper.cpp b5907, `whisper-bin-win-cuda-12.4.0-x64`, about 735 MB; there is no ready Vulkan build); other PCs keep the CPU build. A phrase takes 0.1-0.3 s instead of 12-20 s (RTX 2060 SUPER, large-v3-turbo); the first start on a card compiles its kernels once, inside "Loading the model…". After the update `Turn on voice control` downloads the new runtime once.
- **Faster recognition everywhere**: greedy decoding (beam 1, best of 1), no timestamps, `audio_ctx` by the length of the recording, one thread per physical core (a CPU takes about 4.5 s instead of 13 s for a short phrase).
- **Recognition limit**: 15 s on a GPU, 10 s + 3 x the length of the recording on a CPU (at most 60 s). The pill and the phone show `Recognizing…` (11 languages). `DECKA_VOICE_STT_TIMEOUT_S` is gone.

### Fixed
- **Recording closed at once on the PC**: a single audio buffer glitch (xrun) of the microphone was treated as the end of the device; it is ignored now. A press of the hotkey or a click on the pill within 400 ms of the start no longer ends the recording. The window of the pill no longer holds the microphone back (it used to delay the start by 3-7 s).
- **The pill stayed on the screen (T21.13)**: a late update of the wave could bring the closed pill back, and a close that came while the window was still being created was lost. Going idle now always closes the pill, in every sequence of repeated presses.
- **No sound from the microphone (T21.14)**: a microphone that gives only digital silence is reopened after a second; if it stays silent, the other real microphones are tried in turn (virtual ones such as AudioRelay, Steam Streaming, CABLE, Stereo Mix are skipped) and the one that works is remembered. When none works the pill says "Microphone gives no sound — choose it in More → Voice" (11 languages). `voice.log` names the device that was opened and keeps the last 50 endpoint decisions for NoSpeech and capture failures.
- **Invented text from silence (T21.14)**: a recording without any speech is no longer sent to the recognizer or the language model, even after "stop"; the answer is "Didn't hear anything".
- `voice.log` records the events of a session (names and timings only, no sound, no text).
- **Phone long-press gestures**: long pressing the floating voice button in mobile browsers no longer opens context menus, selects text, or triggers page gestures.

## 0.20.2 — 2026-11-22

### Fixed
- **Voice settings**: the "Keep the model loaded" checkbox and the other voice settings gave `missing required key args` and were not saved. All of them (hotkey, model, microphone, keep loaded, phone button) save again. The "Speak the answers" checkbox is hidden until spoken answers exist.
- **The program froze on "Thinking…"** after pressing stop on the voice pill: closing the microphone waited for the audio thread while that thread waited for the main window thread. Closing now happens on a thread of its own, the pill is updated off the audio thread, and recognition (15 s) and the language model (20 s) have time limits.
- **A phrase that never ended on a real microphone**: the noise level is now taken from the quietest part of the last 3 seconds (speech in the first second no longer counts as noise), and a microphone that raises its gain in a pause no longer keeps the phrase open. The decisions of the first five requests go to `%LOCALAPPDATA%\Decka\logs\voice.log` (numbers only, no sound and no text; set `DECKA_VOICE_DEBUG=1` for all).

## 0.20.1 — 2026-11-22

### Fixed
- **Voice pill stuck in "Listening…"**: the end of a phrase used a fixed loudness limit, so with a quiet microphone the recording never ended and the wave stayed as three dots. The pill now measures the room noise first and ends the phrase itself after 2 s of silence; nothing said for 5 s ends with "Didn't hear anything"; a request can never stay in one state longer than 30 s ("Something went wrong, try again"); a microphone that does not open or gives no sound is reported as "Microphone is unavailable".
- Phone: a tap on the voice button did nothing and a long press opened the page's menu. A tap now listens (the icon turns to stop, the ring follows your voice, silence for 2 s ends it, a second tap ends it at once); holding for 250 ms is a walkie-talkie (release ends it); dragging moves the button. The long-press menu and text selection no longer appear on the button.

### Added
- Faster voice commands in Spanish, Hindi and Kazakh.
- **Stop button on the PC pill** (and a click anywhere on the pill): ends the recording and runs the command at once, without taking the focus from the program you type in.
- The wave of the pill is five bars that follow the loudness of your voice.

## 0.20.0 — 2026-11-22

### Added
- **Voice control (local AI)**: say what you want, with **Ctrl+Alt+Space** on the PC (a small pill shows what was heard and what was done; press again to finish, Esc cancels) or with the round microphone button on the phone (hold to talk, drag to move it to another edge; it can be hidden in the phone menu; there is also a `voice` key for the grid). Switched on in **More → Voice → Turn on voice control**: the speech model (Whisper large-v3-turbo) and the language model (Qwen3.5 4B, or 2B on PCs with little memory) are downloaded once (≈ 3.2 GB), every file checked against a fixed SHA-256, and run as hidden programs on `127.0.0.1` (llama.cpp with Vulkan, whisper.cpp). Nothing you say leaves the PC and no phrase is written to the log. The servers start with the first phrase and stop after 10 minutes of silence (`Keep the model loaded` switches that off).
- **Understanding**: a table of phrases for each of the 11 languages first (instant), then the model with a JSON schema for the rest. The model only proposes a call of one of a fixed list of tools; every call is checked on the PC against what exists (installed programs, your buttons, actions and pages) before anything runs. Tools: press a button or run an action of yours, open / switch to / close a program, move the window to the other monitor, which monitor, volume (up, down, mute, a number), media, go to a page, web search (web, YouTube, maps), open a site, type text, dictate (the next phrase is typed as it is), timer, lock and sleep (these ask `Yes / No` first, by voice, by Enter / Esc or on the phone sheet).
- **What you can say** help card in More → Voice, with examples in your language.
- Phone: the sound travels only inside the encrypted channel (`voice_start`, `voice_chunk`, `voice_end`, `voice_cancel`, `voice_confirm`); one recording per phone, 30 s at most; the phone never sends a command.
- `voice.*` is now a reserved variable prefix (`voice.ready`, `voice.goto`).
- Developer tools: `tools/voice-eval.mjs --check` validates the evaluation sets; `cargo run --release -p decka-core --example voice_eval -- --serve standard|light --settings <dir>` measures accuracy against the installed models; `tools/voice-shots.mjs` draws the pill and the phone button.

### Fixed
- Model downloads from Hugging Face failed on the redirect to its new CDN host (`us.aws.cdn.hf.co`); the whole `*.hf.co` domain is allowed now (the SHA-256 check is unchanged).

### Voice accuracy (measured on this release, text only, no audio)
25 phrases per language that do not repeat the table word for word, through the phrase table and, where it has no match, the real model (Qwen3.5 Q4_K_M on a Vulkan GPU). A call counts as right when the tool and the expected arguments match (text arguments by containment, ignoring case). Targets: en, ru, es, de, fr, pt 90 %, the rest 80 % (DATA_MODEL.md 12.8).

| Language | 4B (standard) | 2B (light) |
|---|---|---|
| en | 96 % | 80 % |
| ru | 92 % | 64 % |
| es | 88 % | 60 % |
| de | 96 % | 60 % |
| fr | 96 % | 60 % |
| pt | 96 % | 68 % |
| zh | 80 % | 60 % |
| hi | 72 % | 48 % |
| ar | 92 % | 56 % |
| ja | 92 % | 60 % |
| kk | 84 % | 44 % |

Understanding time of a phrase (without recording and speech recognition): the table 0.07 ms; the model 545 ms with 4B and 410 ms with 2B on a warm server (the first phrase after a pause also loads the model: ≈ 4 s here).

Voice commands in Spanish and Hindi are experimental with the standard model, and in every language with the light model (use it only when memory is short). Russian and Kazakh phrase tables were written by a language model and are checked by the owner.

## 0.11.0 — 2026-11-21

### Added
- **One-click update of the PC agent**: when a newer release exists, More → About shows `Update to X.Y.Z`. Decka downloads the installer, checks its signature against the update key built into the agent (an unsigned or altered file is refused: `The update is not signed by Decka`), installs it and restarts. `Download` stays as a fallback. The installer is still not a Windows-signed one, so SmartScreen may warn on a manual install.
- **Update the phone app from the PC**: the agent downloads the new APK of the release, checks it against `SHA256SUMS.txt` and the signature of that file, and offers it to paired phones. The phone menu shows `Update Decka to X.Y.Z`; the file travels through the encrypted channel, is checked again on the phone and opened in Android's installer (Android asks once to allow installing from Decka). The APK has the same signature, so it installs over the old one and the pairing stays.
- Release files now include `latest.json` (the update manifest) and `SHA256SUMS.txt.sig`.

### Changed
- **AI limits widget redesigned**: figures and shapes instead of words. 2x1: a ring per provider; 2x2: two concentric rings (short window outside, week inside); from 3x2: two bars per provider. Colour changes at 70% and 90%. `↻ 2h 14m` is the time to the reset, `⚠ 14:20` the forecast when the limit ends before it. Text that does not fit is left out instead of cut. A tap opens a sheet with exact percents, reset times, the forecast, the plan and the sessions.

### Fixed
- **Turning the phone upside down**: `Auto` now reads the angle of the phone itself and flips between the two sides of the layout's orientation; it no longer relies on the system sensor mode, which did nothing on some phones. The layout orientation is never changed by the sensor.

## 0.10.2 — 2026-11-21

### Changed
- The release APK is now a signed release build instead of a debug build: smaller, not `debuggable` (no `adb run-as` access to the device token). **This release is signed with a new key: uninstall the old Decka app first, then install and pair again.**

## 0.10.1 — 2026-11-21

### Fixed
- Library rows show the right hint: the shortcut for a hotkey, the exe for a program, the host for a link; media, audio, OBS and system keys have none. The name gets at least 60% of the row.
- Empty widgets (notifications, ...) show the title and the hint on separate lines, the hint is cut to two lines.
- Dates in languages without `Intl` data (Kazakh showed `M11 21, Sat`) come from the dictionary: `21 қараша, сб`.
- The library panel is 300 px wide and the Kazakh tabs (`Түймелер`, `Жиындар`, `Қолданбалар`) fit whole.

## 0.10.0 — 2026-11-21

### Added
- **11 languages**: English, 中文（简体）, हिन्दी, Español, العربية, Français, Português (Brasil), Русский, Deutsch, 日本語, Қазақша. Pick one in More → Settings → Language or on the first step of the setup guide; **Auto** follows the system language. The window, the phone, the tray menu, the ready-made keys, the sets and the app-strip captions are all translated. Arabic runs right to left in the window and the menus; the grid of keys is never mirrored. The translations were made by a language model: corrections are welcome (README → Translations).
- **Library panel** of the Deck tab, redesigned: a fixed search field (`Esc` clears, `↓` goes to the list), a segmented switch Keys / Sets / Apps, rows with a `+` that adds a key to the first free cell, sticky categories with counts, keyboard navigation.

### Changed
- Thin scrollbars in the whole settings window; rows of buttons no longer push their last button out of the window in long languages.

## 0.9.0 — 2026-11-20

### Added
- **Encrypted connection.** Everything between the phone and the PC is now encrypted, and each side proves it holds the pairing key, so someone on the same Wi-Fi can neither read the traffic nor pose as your PC or phone. Update Decka on the phone and the PC together — the connection is now encrypted; an old app will ask to update.
- **Public networks.** The PC knows which kind of network a phone connects through (Phone page). On a public network it serves only the Decka app and pairing is by QR code or USB; `Allow phones on public networks` turns such connections off completely.
- **Who may answer Claude Code.** `Can answer Claude Code` per phone (phones paired before keep it, new ones start without). A dangerous command needs a one-second hold on the phone and offers no `Always allow`; `Always allow` from a phone applies to one session and ends after 8 hours, and the rules list shows who made each rule.
- **Notification privacy.** Notifications of messengers and mail programs reach the phone as `New notification` with the program name only; choose `Full text`, `App name only` or `Don't show` for every program.
- Every release carries `SHA256SUMS.txt`; the README explains how to check a download.

### Changed
- Shutdown, restart, sign out and hibernate from a phone are refused in the first minute after connecting and are limited to one per 30 seconds.
- Device keys and the passwords and sign-in tokens in `config.json` are stored only under Windows DPAPI (a value typed into the file by hand is encrypted at the next start).
- The phone's app and the PC must run the same minor version; the plain (v1) connection is accepted from this PC only (USB, development).

## 0.8.1 — 2026-11-20

### Added
- **Claude limits from your account** (Integrations → AI coding): a switch that reads the limits through the Claude Code sign-in on this PC, for the VS Code extension, which has no status line. Off by default.
- The empty notifications widget says when Windows notifications are off and where to turn them on.

### Fixed
- Shortcuts with letters (Ctrl+B, Win+V, Win+.) work in Word, browsers and the Windows shell: keys are sent as virtual keys, with short pauses.
- The volume slider no longer jumps between two values.
- The CPU/RAM graph no longer resets when pages are swiped.
- Windows notifications that were already in the Action Center appear when the feature is turned on.
- Material theme has a black background.
- Turn `Auto` follows the sensor on both sides.

## 0.8.0 — 2026-11-19

### Added
- **Windows notifications** on the phone (More → Integrations → Windows notifications): new toasts of Windows appear on the phone, with a list of apps that are not shown. A tap opens the program the notification came from.
- **App strip**: when a program without a page of its own is in front, a strip with the keys of its built-in template slides out at the edge of the phone (it replaces the "Add keys for it?" hint on the phone). Per program: open automatically, only the tab, or never; the phone menu lists the ones turned off.
- **Turn** in the phone menu: Auto, Normal or Upside down, so the phone can stand with the charging port up or down.
- **Battery** widget: the charge of the PC (a laptop) and of Bluetooth devices that report it; variables `battery.pc` and `battery.low`.
- **Mail** widget: unread messages of up to three mailboxes (IMAP over TLS, an app password kept encrypted for this Windows user); variables `mail.unread` and `mail.<id>.unread`. A tap opens the mailbox through an action you choose.
- System actions: shut down, restart, sign out, hibernate, turn the display off, empty the recycle bin; Task Manager, Settings and Explorer now start the program itself instead of a shortcut.
- Shortcut field: switches for Ctrl, Alt, Shift and Win and a searchable key list, for the shortcuts Windows takes before Decka sees them (Win+D, Alt+Tab, Print Screen).

### Changed
- **Memory:** closing the settings window now destroys it (the agent with a closed window is about 14 MB instead of about 230 MB); the window opens again from the tray. Collectors that no page or variable needs are not started, and the disk list is read every 30 seconds instead of every tick.
- Swiping between pages follows the finger without redrawing the pages on every move; the neighbours are prepared in an idle moment after the page settles.

## 0.7.0 — 2026-11-18

### Added
- **App keys** widget: the keys of the program that is in front on the PC appear in a part of the phone screen (no need to swipe to its page). It uses the pages that follow a program (Look → context pages); add it from the library (Widgets) at any size from 2x1.
- New page templates: Outlook, Word, Excel, PowerPoint, Canva, Telegram, WhatsApp and Discord (More → Pages); their shortcuts were checked against the programs' help pages and well-known guides.
- A **Work desk** set: the App keys widget with lock, Task Manager, media and mute keys next to it, so the keys of the running program and the important keys share one screen.
- The AI limits can be added for Claude and for Codex separately (library → Widgets), also at 2x1.
- **Check the connection** in the Phone tab: shows what blocks a phone (server, addresses, Windows Firewall) and repairs the firewall rule with one click.
- Recent questions of Claude Code and Codex: tap the AI limits widget on the phone to see what was allowed or denied and when.
- **Always allow** on the permission sheet for a plain command, edits inside one project, one website or one MCP tool. The rules are listed (and removed) in More → Integrations → AI coding.
- **Deny and say**: under a permission question the phone offers ready answers (editable in More → Integrations → AI coding); the chosen text is told to Claude Code or Codex as the reason of the denial.
- A page can open **at certain hours** of the day (the phone's clock); a page of the program in front still wins.
- In the Pages editor a hint offers the template of the program that is in front when no page follows it yet.
- A **Teams** template; more keys in the **browser** template (bookmark, address bar, find, downloads, history, next tab).
- The phone shows what to check (same Wi-Fi, Decka running, Check the connection) when it cannot reach the PC.
- Twitch: a notification on the phone for every new follower. YouTube: keys **YT go live** and **YT end** for the stream scheduled in YouTube Studio.

### Changed
- A sharper picture in the Windows installer on high-resolution screens.

## 0.6.0 — 2026-11-17

### Added
- YouTube: turn it on in More → Integrations → YouTube. In the Google Cloud console make a project, turn on YouTube Data API v3 and create an OAuth client of the type "TVs and Limited Input devices"; paste its Client ID, set its client secret (stored encrypted for your Windows user), press **Sign in** and type the shown code on google.com/device. The new **YouTube** widget on the phone shows whether you are live, the viewers, the subscribers, the title and the time on air. A new key **YT chat** posts a message of your choice in the chat of your live stream. The numbers are also available to keys as `youtube.live`, `youtube.viewers` and `youtube.subscribers`. Decka looks at the channel once a minute, which fits the free daily quota of YouTube.

## 0.5.0 — 2026-11-17

### Added
- Twitch: turn it on in More → Integrations → Twitch. Register a free application on dev.twitch.tv/console (Client Type: Public), paste its Client ID, press **Sign in** and type the shown code on twitch.tv/activate (no password and no secret are asked; the sign-in is stored encrypted for your Windows user). The new **Twitch** widget on the phone shows whether you are live, the viewers, the followers, the title, the game and the time on air. New keys: **Clip** (a clip of the last seconds of your stream) and **Chat post** (an announcement with the text you choose). The numbers are also available to keys as `twitch.live`, `twitch.viewers` and `twitch.followers`. A **Twitch** set adds the clip key and the widget in one click.

## 0.4.3 — 2026-11-17

### Changed
- A new Decka logo everywhere: the Windows installer (its side picture and the installer file icon), the app and tray icon, the phone icon and launch screen, the pairing screen, the settings window and the README.

## 0.4.2 — 2026-11-17

### Fixed
- The phone could not connect on some PCs and networks (a hotspot of the PC or of another phone counts as a public network for Windows, and Windows Firewall blocked the agent there). The installer now adds a Windows Firewall rule for Decka for private and public networks (Windows asks for administrator rights once; refuse it and the installation goes on). The hint with the firewall command in the Phone tab also appears when the first pairing fails, and its command covers both kinds of network.
- File names of a release carry the version (`Decka-Setup-<version>.exe`, `Decka-<version>.apk`).

### Added
- Codex asks the phone too: **Install** also adds a Codex hook (`%USERPROFILE%\.codex\hooks.json`), so a permission question of Codex opens the same sheet as the one of Claude Code, with the name of the tool that asks. Open Codex once and trust the hook with `/hooks`. Switch it off with **Approve Codex on phone**. The phone gives a short buzz when a question arrives.
- The AI limits widget can show only Claude or only Codex (the widget settings in the editor).

## 0.4.1 — 2026-11-17

### Fixed
- Smoother page swipe on the phone: no micro-freeze when you start a swipe and no small jerk when the page settles (the neighbour pages are now prepared in advance).
- The number badge on the AI limits widget now opens the permission sheet again.

## 0.4.0 — 2026-11-16

### Added
- AI coding limits: turn it on in More → Integrations → AI coding (**Install** adds a status line and a permission hook to Claude Code, **Remove** takes them back; restart running Claude Code sessions after installing). The new **AI limits** widget on the phone shows the 5-hour and weekly limits of Claude Code and the limits of Codex, when they reset, a forecast of when a limit runs out, and your Claude Code sessions. Everything stays on your PC: nothing goes to the internet and no login token is read.
- Approve from the phone: when Claude Code asks for permission (a command, a file change, a web address), a sheet with **Allow** / **Deny** / **Answer on PC** opens over any page of the phone. If no phone is connected, or the wait runs out, the question goes to the terminal as usual. The new **AI coding** set adds the widget in one click, and keys can follow the limits (`ai.claude.5h`, `ai.claude.7d`, `ai.codex.primary`, `ai.pending`).

## 0.3.0 — 2026-11-16

### Added
- OBS Studio: turn it on in More → Integrations → OBS Studio (enable the WebSocket server in OBS, set the password once; it is stored encrypted for your Windows user). Keys for record, go live, replay, scenes and audio input mute, and the OBS widget with `REC` / `LIVE` timers, follow OBS live.
- Weather: turn it on in More → Integrations → Weather, search for your city, pick °C or °F. The PC asks Open-Meteo (the phone never goes online; coordinates are rounded to about 1 km) and the weather widget shows now and three days ahead.
- A library of ready-made keys and sets in the editor (Windows tools, Media, Sound, Stream, Widgets, Navigation, Web, Keys) with search, in English and Russian. Add a key by dragging it onto a cell or double-clicking it; add a whole set (Media remote, Sound, Windows tools, Streaming, Focus) with one click. Keys that need an address, shortcut, OBS scene or page ask for it first. A sequence editor builds a chain of actions with pauses. The first-run guide offers the sets as cards. The cell picker uses the same categories.
- New widgets on the phone: a volume slider, a timer, weather, OBS status, and a CPU / RAM graph for the System widget. A new Back key returns to the page you came from. Keys that follow Decka's own state show it clearly: red for a muted microphone or a recording, the accent colour for shuffle, a blinking dot while recording or on air, and a dimmed key when there is no data (no OBS, no microphone). The widgets get their place in the settings window with the key library.
- New kinds of key actions: mute the microphone, mute the sound, shuffle and repeat of the current player, and a sequence of up to 10 steps with pauses (the buttons for them arrive with the new key library). Decka now follows the volume, the mutes and the player state, so keys can change their look with them.
- Icon picker: a new main tab **Apps & brands** with about 3,400 logos (Discord, Steam, Spotify, OBS, Twitch, Chrome and more); picking one also sets the key to the brand colour if it has none.

- A new Decka logo: in the Windows installer, the app and tray icon, the Android adaptive (and themed) icon, the launch screen, the pairing screen, the settings window and the README.
- Dragging a set over the deck shows a shadow of where it will land, and a hint when it will go to a new page. Steps of a sequence can be reordered by dragging.

### Changed
- Turning the deck to portrait or back keeps every widget at a size it supports (for example a wide weather widget becomes a smaller one instead of an invalid size). Keys dim only when the Decka state they follow is missing, never for your own variables or in the editor preview.
- Variables starting with `audio.`, `mic.`, `media.` and `obs.` now belong to Decka (volume, microphone, player, OBS state): scripts can no longer write them through the HTTP API (`400 reserved variable`), but keys can follow them. The default Mute key no longer needs its own toggle variable.
- Changing the orientation keeps the reading order: widgets first, then keys, each in the order they were on the page, so neighbours like Prev / Play / Next stay together instead of being shuffled.
- Key settings look tidier: two columns in a wide window (icon on the left, name, action and colour on the right), the icon picker opens on the quick set, its grid fills the width, the icon shows its name instead of a file id, rounder controls.

## 0.2.2 — 2026-11-16

### Changed
- Smoother page swipe on the phone: the page you swipe to is no longer rebuilt at the end of the swipe.
- A nicer Windows installer in the Glass style, with a choice of English or Russian.

## 0.2.1 — 2026-11-16

### Added
- **Cut** (right-click menu or `Ctrl+X`) on a key or widget: cut it, open another page and paste it there.

### Fixed
- The icon picker in the installed app failed with "Failed to fetch phosphor icons".

## 0.2.0 — 2026-11-16

### Added
- Russian interface (window, phone, tray menu); **More → Settings → Language** or the switch in the first-run guide. **Auto** follows the system language.
- One version number for the agent and the phone, shown in the phone menu (`App 0.1.0 · PC 0.1.0`) and in **More → About**.
- The agent can check GitHub once a day for a newer release and tells you in the window and the tray; it never downloads or installs anything. Switch it off in **More → About**.
- **Phone** page shows the app version of each paired phone and warns when it differs from the PC version.

- Portrait orientation: **Look → Orientation** turns the whole deck (the grid becomes 4×7 instead of 7×4, buttons keep their places relative to the phone, what does not fit goes to a new page); the phone opens in the chosen orientation at once. The grid picker, page templates and the first-run guide know about it.

### Changed
- Glass look: the wallpaper is blurred once in advance, so it looks smooth and runs faster; **Reduce effects** now shows frosted glass instead of a flat tint.
- Big-icon labels are easier to read on bright icons; icons of programs with small pictures (for example 7-Zip) fill the key.

## 0.1.0

- Turns an old Android phone into a desk panel for a Windows PC: a grid of buttons (launch a program, hotkey, website, media keys, lock and sleep) and live widgets (clock, CPU and memory, statuses, notifications, now playing).
- Phone only ever sends which button was pressed; the PC decides what runs.
- Wi-Fi or USB (`adb reverse`) connection, pairing by QR code or 8-character code.
- Four looks: AMOLED, Studio, Material and Glass, big-icon keys, popup groups, context pages that follow the program in front.
- Screen saving for the phone: dimming, pixel shift, a screen saver clock and a night mode.
- Webhooks: `POST /api/notify` and `POST /api/status`, plus built-in website checks.
- Editor in the PC window with drag and drop, quick picker, undo and redo, autosave.
