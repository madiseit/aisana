# MANUAL_CHECKS.md — ручные проверки для владельца

Формат: задача, текст пункта, статус. `PENDING (owner)` — нужен человек с экраном или телефоном.
`DONE (автоматически)` — исполнитель проверил в headless Chrome (мышь вместо пальца, события через Chrome DevTools Protocol). Физический экран телефона и касания пальцем это не заменяет.

Здесь только открытые пункты. Закрытые (DONE) — в [archive/MANUAL_CHECKS-2026-11-15.md](archive/MANUAL_CHECKS-2026-11-15.md). Закрытый пункт удаляется отсюда.

## 0.94.1 — имя и команда одной фразой, не больше двух языков (только ПК; черновик 0.94.1 поверх установленной Aisana)

Каждая проверка до минуты.

- **1.** + (владелец 2026-12-21). Скажи без паузы после имени: «Айсана включи музыку», потом «Айсана volume up», потом «Айсана what time is it» → все три выполнились сразу.
- **2.** + (владелец 2026-12-21). Открой «Голос», список языков речи, выбери два языка и нажми на третий → он не выбирается, появляется подсказка «Можно два языка. Сними один, чтобы выбрать этот.». Если раньше было три языка или больше — там же один раз видна плашка с кнопкой «Понятно».
- **3.** + (владелец 2026-12-21). Спроси «Айсана который час», а после ответа без имени скажи одно слово «Гугл» → ничего не открылось.

## 0.94.0 — светлое стекло, новое имя на диске, проще окно (ПК и телефон; поставь черновик поверх установленной Aisana и новый APK)

Сделай → должно быть (каждая проверка до минуты):

Перед установкой: скопируй папку `%APPDATA%\Decka` на рабочий стол (копия настроек на случай сбоя переноса).

Сначала обновление:

- **1.** + (владелец 2026-12-19). Запусти установщик 0.94.0 поверх установленной Aisana (0.93.0 или 0.93.1) и открой Aisana → телефон подключается сам, без нового кода; кнопки и страницы на месте.
- **2.** + (владелец 2026-12-19). Скажи «Айсана, который час» → ответила голосом; ничего не скачивается (на странице «Голос» нет полоски загрузки).
- **3.** + (владелец 2026-12-19). Перезагрузи компьютер → Aisana запустилась сама, в трее один значок, в «Диспетчере задач» нет `decka-agent.exe`.
- **4.** + (владелец 2026-12-19). Открой Aisana из меню «Пуск» и ярлыком на рабочем столе → открывается. С телефона нажми любую кнопку → ПК выполнил.

Потом телефон:

- **5.** + (владелец 2026-12-19). Включи тему Glass и по очереди 4 обоев → клавиши матовые, подписи читаются на каждых.
- **6.** + (владелец 2026-12-19). Быстро нажимай разные кнопки и листай страницы → без рывков и задержек.
- **7.** + (владелец 2026-12-19). Включи «меньше эффектов» → клавиши стали плоскими светлыми, всё нажимается.
- **8.** + (владелец 2026-12-19). Поверни телефон туда и обратно, потом смени обои → на клавишах сразу новые обои, нет пустых или «чужих» кусков.
- **9.** + (владелец 2026-12-19). Выбери тему «Луна», потом ещё две → выглядят как раньше.

Старая кнопка: если на пульте есть действие «decka», оно запускает старый файл программы, которого после обновления нет, — удали его или назначь на Aisana.

Голос и окно ПК:

- **10.** + (владелец 2026-12-19). Скажи по-русски «который час», держа интерфейс телефона на английском, нажав кнопку микрофона на телефоне → ответ на телефоне по-русски.
- **11.** + (владелец 2026-12-19). Открой «Голос» → три раздела: «Как позвать», «Что я слышу», «Как отвечаю»; настройки на месте.
- **12.** + (владелец 2026-12-19). «Телефон» → «Подключить телефон» → до появления кода видно «телефон и ПК в одной сети» и QR-код для скачивания приложения.
- **13.** + (владелец 2026-12-19). «Пульт» → создай действие «Открыть Блокнот» → появилась кнопка «Поставить на свободную клетку» → нажми → кнопка встала на пульт, с телефона открывает Блокнот.
- **14.** + (владелец 2026-12-19). Проверки 0.93.1 ниже (ответ не обрывается) — делаются здесь же, на 0.94.0.

- **16.** PENDING (owner). После T70.8: «Голос» → «Другие варианты» → языки речи → карточки ru, en, kk одной высоты; у казахской не больше одной лишней строки.

- **17.** PENDING (owner). После T70.9: на ПК скажи «Айсана, открой Яндекс Музыку» → на островке и голосом ответ по-русски, без «Opened».

## 0.92.0 (ПК и телефон; поставь черновик поверх 0.91.0 и новый APK)

Сделай → должно быть (каждая проверка до минуты):

- **1.** + (владелец 2026-12-16) Языки речи: «Голос» → «Язык речи» → отметь kk, ru, en. Минуту говори обычные фразы по-русски и по-казахски, не называя «Айсана» → ни одна не выполнилась как команда.
- **2.** + (владелец 2026-12-16: пять команд работают; замечания — громкость числом и ответ по-русски — исправлены в T65.7, повтор ниже, п. 10–11) Пять казахских команд вслух: «музыканы қос», «дыбысты қаттырақ», «сағат неше», «жұмыс үстелін көрсет», «браузерді аш» → все пять выполнились.
- **3.** + (владелец 2026-12-16) Перевод диктовки включается только двойным Shift: скажи «Айсана, перестань переводить» → ничего не меняется (команды больше нет); «Айсана, переводи на английский» → выбор языка перевода сменился.
- **4.** + (владелец 2026-12-16) На телефоне: «Вид пульта» → Studio. Нажми микрофон → клавиша остаётся утопленной, лампочка в углу клавиши и иконка оранжевые, заливки всей клавиши нет. Включи музыку с текстом песни → текст песни в плеере горит оранжевым.
- **5.** ок, 2026-12-16 (после исправления в T65.7; владелец: «все работает») «Вид пульта» → Луна → клавиши тёмные и непрозрачные, обои или фон сквозь них не видны.
- **6.** + (владелец 2026-12-16) «Вид пульта» → Glass → клавиши стеклянные, на них виден блик; плеер без отдельной карточки; у кнопки паузы белый круг.
- **7.** + (владелец 2026-12-16; замечание: книжная ↔ альбомная меняется только из окна ПК, см. BLOCKERS T65.7 п. 5) Поверни телефон (книжная ↔ альбомная) в любой теме → клавиши остаются квадратными, лишнее место поровну по краям.
- **8.** ок, 2026-12-16 (после исправления в T65.7; владелец: «все работает») Если раньше была выбрана тема Material → после обновления выбрана Луна.

Повторные проверки после исправлений (пересобранный черновик 0.92.0):

- **9.** ок, 2026-12-16 (владелец: «все работает»). В окне на ПК: «Вид окна» → выбери по очереди AMOLED, Studio, Луна, Glass → красной ошибки нет ни разу, пульт на телефоне меняется каждый раз.
- **10.** ок, 2026-12-16 (владелец: «все работает»). Скажи «Айсана, дыбысты елу пайыз» → громкость компьютера стала 50. Скажи «Айсана, жарықтықты жетпіс пайыз» → яркость стала 70 (на мониторе, который умеет менять яркость).
- **11.** ок, 2026-12-16 (владелец: «все работает»). Включи «отвечать голосом» и скажи «Айсана, дыбысты отыз пайыз» → ответ на острове написан по-казахски, а вместо голоса — короткий звук из двух нот вниз. Потом скажи по-русски «Айсана, громче» → ответ по-русски и русским голосом.
- **12.** ок, 2026-12-16 (владелец: «все работает»). «Настройки» → язык интерфейса «Қазақша». Переключи любой другой переключатель в настройках и смени тему пульта → язык остался казахским. Закрой Aisana из трея и открой снова → всё ещё казахский.
- **13.** — Поворот телефона книжная ↔ альбомная не менялся: такой настройки ещё нет, ждёт решения (BLOCKERS T65.7 п. 5). Проверять нечего.
- **14.** ок, 2026-12-16 (владелец: «все работает»). Нажми на микрофон → плашка «Слушаю…» низкая и короткая: кольцо целиком, рядом слова, справа никаких палочек. Промолчи до конца → карточка «Ничего не услышала» без красной полоски слева.
## 0.91.0 (только ПК, без нового APK; поставь черновик поверх 0.90.1)

Сделай → должно быть:

- **1.** + (владелец 2026-12-15, до исправления Store-программ) «Покажи один раз»: скажи «Аисана, смотри» → на острове красная точка и «Смотрю… 0:05» со счётчиком шагов. Открой Блокнот, Калькулятор и ещё одну обычную программу (например, «Таблицу символов»), раздвинь три окна по экрану, скажи «запомни как проверка» → в карточке три строки «Открыть …» и «Разложить окна: 3», строки «Не смогла запомнить» нет; нажми «Сохранить» → на странице «Действия» появилась кнопка «проверка».
- **2.** + (владелец 2026-12-15, повтор голосом работает, до исправления Store-программ) Повтори: закрой все три окна, скажи «Аисана, проверка» (или нажми кнопку на телефоне) → все три программы открылись и окна встали на те места, где стояли. Если закрыть программу и убрать её из списка — остров пишет «Не нашла 1 окно», а не ошибку.
- **3.** Клавиши и мышь не записываются: во время записи набери слово в Блокноте → в карточке шагов этого слова нет.
- **4.** + (владелец 2026-12-15, перевод работает) Диктовка с переводом: «Голос» → «Диктовка» — строка «Диктовка с переводом: двойной Shift → English». Поставь курсор в Блокнот, быстро нажми Shift два раза, скажи по-русски «привет, как дела» → на острове «RU → EN», в Блокноте английский текст. Двойной Ctrl, как раньше, вставляет русский текст без перевода. Shift с буквой (набери «Привет») ничего не запускает.
- **5.** PENDING (owner), не проверялось. Discord: в Discord открыт голосовой канал; скажи «Аисана, выключи микрофон в Дискорде» → микрофон переключился, остров пишет «Переключила микрофон в Discord» (не «выключила»). Второй раз — переключился обратно.
- **6.** PENDING (owner), не проверялось. Новая кнопка на телефоне (если телефон подключён): после сохранения из п. 1 она появляется на пульте с короткой анимацией (растёт с 0,8 до 1 за четверть секунды).

## 0.90.1 (только ПК; поставь черновик поверх 0.90.0)

Сделай → должно быть:

- **1.** + (владелец 2026-12-14): запомни громкость в трее Windows, скажи «Айсана, громче» два раза → громкость выросла на 20 (было 40 — стало 60), остров пишет «Громкость 60 %». Кнопки громкости на пульте по-прежнему меняют её понемногу.
- **2.** + (владелец 2026-12-14): открой Aisana → «Команды», прокрути список вниз → панель поиска сверху сливается с фоном окна, без тёмного прямоугольника с краями слева и справа.

## 0.82.0 (ПК и телефон; после сборки: новый установщик и новый APK)

Сделай → должно быть:

- **1.** + (владелец 2026-12-13): включи на ПК песню с синхронным текстом, поставь телефон рядом → полоса времени и строка текста на телефоне меняются в тот же миг, что на ПК (разница на глаз не видна). Поставь на паузу и продолжи, перемотай на минуту вперёд — снова вровень.
- **2.** + (владелец 2026-12-13): запусти файл установщика (не устанавливая до конца) → значок файла в проводнике и кольцо в окне установки такие же, как значок программы в трее и на панели задач.
- **3.** + (владелец 2026-12-13): посмотри на ярлык на рабочем столе и на значок приложения на телефоне → кольцо с двумя глазами, как у программы на ПК, без разрыва в кольце.
- **4.** + (владелец 2026-12-13): открой сайт-превью https://preview.aisana-496.pages.dev → значок во вкладке и в шапке такой же; при отправке ссылки в мессенджер показывается картинка с кольцом.
- **5.** + (владелец 2026-12-13): на ПК открой Aisana → слева «Голос», под вопросом «На каких языках ты говоришь?» оставь только «Русский», и если появилась кнопка «Скачать распознавание для этих языков», нажми её и дождись конца. Затем скажи: «открой настройки», «что ест память», «открой браузер» → все три выполняются, ответ быстрый.
- **6.** + (владелец 2026-12-13: скорость нормальная; иногда английские слова распознаются как русские; загрузка English показала «3,6 из 3,8 ГБ» — счёт всего пакета, а не 0,19 ГБ языка, и шла очень медленно; орб не реагирует на голос — в исправления) там же добавь «English» (скачай, если снова появится кнопка) и скажи по очереди «открой настройки», «open settings», «открой браузер», «open the browser» → каждая фраза выполняется; русские отвечают сразу, английские — примерно через полторы–две секунды. Напиши, мешает ли эта задержка.

Новые пункты после исправлений (черновик пересобран):

- **7.** + (владелец 2026-12-13) Поставь новый установщик. Открой «Голос», нажми горячую клавишу и сначала молчи, потом говори тихо, потом громко → в тишине кольцо круглое, от голоса превращается в квадрат со скруглёнными углами и медленно поворачивается, размер не растёт.
- **8.** + (владелец 2026-12-13) Поставь новый APK, нажми микрофон на телефоне и говори → кольцо на телефоне меняет форму от твоего голоса.
- **9.** не проверено (владелец 2026-12-13) — в приложении нельзя удалить скачанный язык, чтобы скачать его заново; нужна кнопка «Удалить» у языка. Добавь в «Голосе» язык, модели которого ещё нет (или удали и добавь «English») и нажми кнопку загрузки → строка вида «0,12 из 0,19 ГБ · English»: только этот язык, с запятой; 0,19 ГБ при обычном интернете — меньше пары минут.
- **9а.** + (владелец 2026-12-14), тестовая сборка `Aisana-devlog\2026-12-14\test-build\Aisana-Setup-0.82.0-test-T58.exe` (T58.1): поставь её, открой «Голос», выбери «Русский» и «English». У English нажми «Удалить» и подтверди → у English пропала отметка «скачано», появилась кнопка «Скачать распознавание для этих языков». Нажми её → строка «0,12 из 0,19 ГБ · English» (только English, с запятой), загрузка меньше пары минут. Затем скажи «open settings» → настройки открылись.
- **10.** + (владелец 2026-12-13) Выбери только «Русский» и «English» (без казахского) и продиктуй английское предложение в блокнот → набрано латиницей.

## 0.81.1 (ПК и телефон; после сборки: новый установщик и новый APK)

Перепроверка 0.81.0 владельцем 2026-12-11: прошли 6, 8, 9, 14, 16, 17, 18, 19, 20. Не прошла 4: раньше телефон опережал ПК на 0,5 с, после 3ad2a50f отстаёт примерно на 1 с.

Сделай → должно быть:

- **4.** + (владелец 2026-12-13): включи на ПК песню с синхронным текстом и поставь телефон рядом → полоса времени и строка текста на телефоне и на ПК идут вровень.телефон отстает на полсекунды
- **21.** PENDING (owner): нажми Alt+D и спроси «сколько лететь до Луны» (длинный ответ), смотри на остров; повтори, открыв панель у часов, и нажми на ней кольцо → пока Aisana говорит, на острове и на панели виден тот кусок, который сейчас звучит; когда замолчит или ты нажмёшь Esc, снова видно начало ответа.+
- **22.** PENDING (owner): щёлкни по ответу в поле на панели у часов → открывается остров с полным текстом ответа, панель не меняет размер; если Aisana в этот момент читает, чтение не прерывается.+ работает как подсказка в трее, в орбе все работает нормально

### Редкие пути — приёмка их не заменяет

| Путь | Автотест (без сети и учётных записей) | Что остаётся человеку |
|---|---|---|
| OBS Studio | `agent/core/tests/obs.rs`: поддельный OBS WebSocket — пароль, действие, событие, отказ, OBS не запущен | PENDING (owner, rare): подключиться к настоящему OBS и записать 5 секунд |
| Twitch | `agent/core/tests/twitch.rs`: поддельный Twitch — вход по коду, обновление токена, клип, объявление, выход | PENDING (owner, rare): вход настоящей учётной записью |
| YouTube | `agent/core/tests/youtube.rs`: поддельные Google и YouTube — вход, трансляция, чат, выход | PENDING (owner, rare): вход настоящей учётной записью |
| Календарь ICS | `agent/core/tests/ics_fake.rs`: поддельный сервер — файл читается, прошедшее скрыто, ошибки без ссылки; разбор — `calendar.rs` | — (автотест) |
| Почта IMAP | `agent/core/src/mail.rs`: поддельный сервер IMAP — вход, непрочитанные, отказ, без TLS, тишина | PENDING (owner, rare): настоящий ящик с паролем приложения (TLS настоящего сервера тестом не проверить) |
| USB | `agent/core/tests/usb.rs`: поддельный `adb` — телефон подключён, не разрешён, `adb` нет | PENDING (owner, rare): настоящий телефон по кабелю |
| Сопряжение и нажатие | `agent/core/tests/ws.rs`, `press.rs`: настоящий сервер на случайном порту — код, токен, возврат телефона с токеном, только `actionId` | — (автотест; пункт 3 приёмки — на настоящем телефоне) |
| Обновление | `tools/latest.test.mjs`: `latest.json` ↔ адрес обновлений ↔ имя установщика, подпись, только новее | пункт 2 приёмки |

## 0.80.1 (ПК и телефон; поставь черновик поверх 0.80.0 и новый APK)

SUPERSEDED by 0.81.0

Сделай → должно быть:
1. PENDING (owner, после публикации выпуска): в «Настройки» → «Обновления» на ПК с 0.80.0 нажми «Проверить» и обнови → Aisana перезапускается, в окне версия 0.80.1.
2. PENDING (owner): открой приложение на телефоне без сопряжения → подсказка на «ты»: «Открой приложение Aisana на ПК… введи код ниже». В окне на ПК подсказки тоже на «ты».
3. PENDING (owner): вызови подсказку по экрану → она голубая.
4. PENDING (owner): выбери в настройках другой цвет акцента и снова вызови подсказку по экрану → она этого цвета.

## T48.R3 — 0.80.0 (ПК и телефон)

SUPERSEDED by 0.81.0

- PENDING (owner): 1. Поставь 0.80.0 поверх 0.79.0. На рабочем столе и в «Пуске» — один ярлык Aisana, ярлыка Decka нет; в списке программ Windows — одна запись с кнопкой «Удалить».
- PENDING (owner): 2. Включи «Слушать имя» и скажи «Айсана» — Aisana просыпается и слушает.
- PENDING (owner): 3. Скажи по очереди «aisa» и «Алиса» — ничего не происходит.
- PENDING (owner): 4. Поставь APK 0.80.0 на телефон поверх старого (если телефон откажется, удали старое и подключи заново) — под значком написано Aisana, значок новый.
- PENDING (owner): 5. Открой панель у часов в тёмной теме Windows, потом в светлой — слева кольцо-месяц без квадратного фона, справа поле ответа.
- PENDING (owner): 6. Скажи «сколько времени» и сразу открой панель у часов — ответ виден в поле, через несколько секунд там снова «Скажи «Aisana»».
- PENDING (owner): 7. Открой окно Aisana — первой видна «Главная»; в «Недавно» есть твоя последняя фраза.

## T49.R — 0.79.0 (только ПК; лучше на рабочем ПК)

SUPERSEDED by 0.81.0

- PENDING (owner): 1. Поставьте 0.79.0. Скажите с ПК и с телефона «открой калькулятор» — калькулятор открывается оба раза.
- PENDING (owner): 2. На слабом ПК спросите «сколько лететь до Луны» — Aisana сразу отвечает, что понимает только команды, и не думает минуту.
- PENDING (owner): 3. Убавьте микрофон в Windows почти до нуля и нажмите «Проверить голос» — появляется подсказка с кнопкой настроек звука.
- PENDING (owner): 4. Выделите слово в Блокноте, скажите «копируй», потом «вставь» — слово вставляется.
- PENDING (owner): 5. В браузере скажите «новая вкладка» — открывается новая вкладка.
- PENDING (owner): 6. Скажите «открой настройки звука» — открываются настройки звука Windows.
- PENDING (owner): 7. Скажите «поставь музыку», потом «включи музыку» — Aisana делает одно и то же.
- PENDING (owner): 8. «Ещё → О программе» → проверить обновления — проверка проходит без ошибки.
- PENDING (owner): 9. Скажите непонятную фразу, например «бабахни музончик» → в «Голос», в блоке «Не понял — научи», она появилась. Нажмите «Это была команда…», выберите команду → повторите ту же фразу — команда срабатывает.

## T4.4 — сетка, страницы, свайп

SUPERSEDED by 0.81.0

- PENDING (owner): то же пальцем на телефоне (Galaxy S9, альбомная ориентация): плитки на своих местах из `layout.default.json`, свайп срабатывает уверенно.

## T4.5 — кнопки

SUPERSEDED by 0.81.0

- DONE (автоматически): нажатие `Play` даёт состояния pressed → pending → ok, в `.tmp\headless.log` строка `DRY media-play media`; короткое касание `Lock` ничего не отправляет, удержание 800 мс с круговым индикатором отправляет `DRY lock system`; `Mute` после нажатия меняет иконку на `volume-x` и цвет на `#b45309`.
- PENDING (owner): зелёная рамка и пульсация видны на реальном экране; размер иконок и подписей на телефоне читаем.

## T4.6 — индикатор соединения, тосты, выход из сопряжения

SUPERSEDED by 0.81.0

- PENDING (owner): тост с ошибкой действия (например, удалить действие из `actions.json` и нажать его кнопку: `Action is not defined on the PC`, красная полоса слева, закрывается тапом, не более трёх сразу). В автоматическом сценарии тосты не проверялись.
- T4.5: error toast when an action errors — PENDING (owner)

## T5.5 — виджеты clock и sys

SUPERSEDED by 0.81.0

- PENDING (owner): на телефоне часы идут по секундам с `seconds: true`; полоса меняет цвет при ≥ 85% и ≥ 95%; вид 2×2 (диск и сеть `↓ ↑`) на экране читаем.

## T5.6 — виджеты statuses и status

SUPERSEDED by 0.81.0

- PENDING (owner): плитка `status` (один сервис) на реальной раскладке; вид и читаемость на телефоне.

## T5.7 — уведомления

SUPERSEDED by 0.81.0

- PENDING (owner): прокрутка длинной ленты пальцем на телефоне (`touch-action: pan-y`); читаемость тоста и ленты.

## T6.1–T6.2 — оболочка Tauri, трей

SUPERSEDED by 0.81.0

- PENDING (owner): визуально — иконка `D` в трее с подсказкой `Aisana`; левый клик по иконке показывает окно; пункты меню `Open settings`, `Pair a device`, `Quit` работают, `Quit` завершает процесс; закрытие окна крестиком прячет его (а не только оставляет процесс); при `--minimized` окно при старте не видно, при первом запуске (без `config.json`) видно всегда.

## T6.3–T6.4 — IPC и вкладка Status

SUPERSEDED by 0.81.0

- PENDING (owner): внешний вид окна (светлая и тёмная темы Windows), кнопки `Retry` при занятом порте, `Open` (открывает Проводник), `Copy` в блоке Firewall.

## T6.5 — вкладка Pairing

SUPERSEDED by 0.81.0

- PENDING (owner): QR из окна сканируется настоящей камерой телефона и открывает клиент; по истечении 120 с блок скрывается и показывается `Code expired`.

## T6.6 — вкладка Actions

SUPERSEDED by 0.81.0

- PENDING (owner): внешний вид формы и удобство ввода (ручной ввод в настоящие поля, а не программная подстановка значений).

## T6.7 — вкладка Layout

SUPERSEDED by 0.81.0

- PENDING (owner): внешний вид сетки и форм при ручной работе мышью; редактор привязки состояния (`State binding`) и выбор цвета/иконки руками; блок `Display` (время вида `23:00`).

## T6.8 — вкладки Integrations и Settings

SUPERSEDED by 0.81.0

- PENDING (owner): внешний вид вкладок и работа руками (набор в полях, кнопки `Copy` с реальным буфером обмена); `Start with Windows` (запись автозапуска в реестр) не проверялась намеренно, чтобы не менять настройки системы; режим `USB only` и поля `USB mode` без телефона (`adb` — M7).

## T7.4 — USB-режим в агенте (adb reverse)

SUPERSEDED by 0.81.0

- PENDING (owner): телефон с отладкой по USB, `adb` в PATH, `USB mode` включён: `adb reverse --list` показывает `tcp:9247 tcp:9247` в течение 10 с после подключения кабеля.

## T7.1–T7.3, T7.5 — Android (устройство проверки: Galaxy A57, R5GL364260L; целевой S9 не подключён)

SUPERSEDED by 0.81.0

- T7.1: DONE (A57 only — S9 PENDING (owner)): `adb install -r app-debug.apk` → Success; приложение открывается в альбомной ориентации (`ROTATION_90`) на экране сопряжения.
- T7.2: DONE (A57 only — S9 PENDING (owner)): нет статус-бара и навигационной панели (снимок экрана); при системном таймауте 15 с экран остался включённым через 40 с (`mWakefulness=Awake`). Полные 5 минут при 30 с на S9 — PENDING (owner).
- T7.3: A57: кнопка `Scan QR code` есть, нажатие запрашивает разрешение камеры, после выдачи открывается сканер (`OSBARCScannerActivity`). Само сканирование QR с экрана ПК (< 5 с до сетки) — PENDING (owner): нужны руки. `minSdkVersion` поднят до 26 (требует README плагина `@capacitor/barcode-scanner`).
- T7.4 (на A57): DONE (A57 only — S9 PENDING (owner)): с `usb.enabled` `adb reverse --list` показал `tcp:9247 tcp:9247` через 9 с после запуска агента.
- T7.5 (а): DONE (A57 only — S9 PENDING (owner)): Wi-Fi телефона выключен (`svc wifi disable`), кабель подключён, USB-режим включён; приложение сопрягается по `127.0.0.1` и показывает сетку, индикатор `USB` (4 с), кнопка `Play` → агент получил `media-play` (dry-run).
- T7.5 (б): DONE (A57 only — S9 PENDING (owner)): `bind = 127.0.0.1` после перезапуска: `http://192.168.10.3:9247/api/health` с ПК не отвечает, loopback отвечает, телефон по USB работает (`media-play` получен).
- T7.5 (в): PENDING (owner): отключить кабель при включённом Wi-Fi и режиме `Wi-Fi and USB`, переподключение ≤ 20 с, индикатор `Wi-Fi` (требует физического отключения кабеля).
- T7.5 (г): PENDING (owner): сон ПК на 1 минуту и пробуждение, восстановление связи ≤ 30 с.

## T10.3 — Browse… и New action…

SUPERSEDED by 0.81.0

- PENDING (owner): `npm run tauri dev` или установленный агент → Actions → тип `Launch a program` → `Browse…` → `C:\Windows\System32\charmap.exe` → `Name` = `charmap`, `Working directory` = `C:\Windows\System32` → `Save` → `Test` открывает «Таблицу символов». Проверить `New action…` в форме кнопки на вкладке Layout (переключает на Actions с формой нового действия; несохранённые правки формы кнопки теряются). Я не смог проверить окно: во время работы уже был запущен `target\release\aisana-agent.exe` (запущен не мной в 22:27), а single-instance передаёт запуск dev-версии ему; системный диалог выбора файла CDP не управляется.

## T11.3–T11.4 — сборщики `focus` и `media`

SUPERSEDED by 0.81.0

- PENDING (owner): обложка у источников с маленькой картинкой (браузер, другие плееры); вкладка Status показывает `Active app: …` при переключении окон.

## T11.4b–T11.7 — обложка, контекстные страницы, виджет, окно настроек

SUPERSEDED by 0.81.0

- PENDING (owner): T11.4b — при играющем Spotify `ws-smoke state` показывает `media.art`, начинающийся с `data:image/jpeg;base64,`.
- PENDING (owner): T11.5 — на телефоне: страница `VS Code` открывается при фокусе VS Code, подсказка с именем 2 с, возврат при уходе; касание откладывает на 5 с; затемнённый экран не просыпается от переключения.
- PENDING (owner): T11.6 — вид виджета `media` на телефоне (обложка, полоса, клавиши при `h = 1` и `h = 2`), `play` ставит на паузу.
- PENDING (owner): T11.7 — окно настроек (`npm run tauri dev` или установленный агент): блок `Show this page automatically when active`, `Refresh`, диалог `Add page from template`, форма `media`. Окно я не проверял.

## T11.9–T12.5 — понятные ошибки, лог, стиль деки, иконки программ

SUPERSEDED by 0.81.0

- PENDING (owner): T11.9 — клик по замечанию в редакторе выделяет элемент; новая кнопка получает первое действие.
- PENDING (owner): T11.10 — вид клавиш на телефоне (снимок `.tmp\keys-deck.png` сделан, шеврон `›` на кнопке `navigate` на нём не виден: на видимой странице таких кнопок нет).
- PENDING (owner): T11.11 — лог: `Open logs` на вкладке Status открывает `%APPDATA%\Aisana\logs\aisana.log`, строки `press …` попадают в файл. Нажатие `media-play` доходит до агента и возвращает ok, но Spotify на этом ПК состояние не меняет (ни через enigo, ни через сырой `keybd_event`) — проверить на ПК владельца по логу.
- PENDING (owner): T12.5 — окно настроек (`npm run tauri dev` или установленный агент): диалог `Choose installed app…`, поле иконки кнопки (`From program`, `From image…`, `Clear`, список Lucide), иконка на телефоне ≤ 1 с после `Save`. Окно я не проверял.

## T12.0, T13.1–T13.5 — сессия Windows, @aisana/ui, темы

SUPERSEDED by 0.81.0

- PENDING (owner): T12.0 — то же на живом Spotify (во время проверки Spotify не был запущен).
- PENDING (owner): T13.5 — телефон был отключён (`adb devices` пуст). Нужно: открыть `client/dev/glass-probe.html?mode=url` и `?mode=plain` на A57 (`adb reverse` + Chrome, `adb logcat -s chromium | Select-String GLASSPROBE`) и записать `supportsUrl`, видимое искажение (`?bg=stripes`) и `fps`; затем тема Glass на телефоне: средняя частота кадров, режим `reduced`, обои `album` при играющей музыке (`glass-album.png`).

## T13.6–T13.11 — движение, вибрация, группы, Phosphor, редактор, вид окна, меню

SUPERSEDED by 0.81.0

- PENDING (owner): всё это на телефоне A57 (отключён во время работы): вид и частота кадров четырёх тем, вибрация (APK установить не удалось — нет `adb`-устройства), жест удержания 1,2 с пальцем, свайп «за пальцем», группы, `album` при играющей музыке (`glass-album.png`), заставка (`final-saver.png`).
- PENDING (owner): окно настроек в `npm run tauri dev` или из установщика: перетаскивание в редакторе (проверено в Chrome с подменой IPC: превью, наложение ячеек, выбор, ручка размера; сам drag мышью — не проверен), диалог мастера на чистом `AISANA_CONFIG_DIR`, вкладка Phosphor.

## T10.5 — настраиваемая сетка и обводка клавиш

SUPERSEDED by 0.81.0

- DONE (A57 only — S9 PENDING (owner)): свежий агент с конфигурацией по умолчанию → снимок `.tmp\grid74.png`: 7 столбцов × 4 строки, у клавиш тонкая обводка, `Lock` с цветной подложкой и обводкой.
- PENDING (owner): в окне настроек (установленный агент или `npm run tauri dev`) вкладка Layout → `Columns` = 5 → `Save` → сетка на телефоне перестраивается ≤ 1 с (если элементы помещаются); при уменьшении сетки лишние элементы подсвечиваются красным и `Save` заблокирован. Окно я не проверял: запущен `target\release\aisana-agent.exe` владельца.

## T9.4 — итоговая приёмка MVP

SUPERSEDED by 0.81.0

- PENDING (owner): установка агента из `Decka_0.1.0_x64-setup.exe` на чистый профиль (переименование `%APPDATA%\Aisana` в `Aisana.bak`) — установка в систему и перенос реальной папки конфигурации не выполнялись.
- PENDING (owner): прохождение чек-листа `docs/TESTING.md` §3 целиком на Galaxy S9 (на A57 пройдены только пункты, отмеченные выше как `A57 only`).

## T8.1–T8.3 — затемнение, pixel shift, заставка

SUPERSEDED by 0.81.0

- PENDING (owner): на телефоне — внешний вид (яркость затемнения на AMOLED, серый цвет часов), смена места часов каждые 30 с с плавным исчезновением, `PC offline` на заставке после остановки агента на минуту, видимое смещение pixel shift (раз в минуту на 1–4 px).

## T13.12 — Glass contrast, readableFace, A57 (2026-11-15)

SUPERSEDED by 0.81.0

- PENDING (owner): popup groups on the phone (the owner's layout has none), `album` wallpaper with music, screensaver, perception of the vibration strength/pattern.

## T13.13 — светлые клавиши, клавиши media, к/с reduced (2026-11-15)

SUPERSEDED by 0.81.0

- PENDING (owner): виджет media на экране приложения с твоей раскладки (3×1 — без клавиш; 4×1 — одна `pause`; клавиши `prev/next` появляются с `w ≥ 5`).

## T14.0–T14.4 — Glass perf, drag, quick picker, autosave, onboarding (2026-11-15)

SUPERSEDED by 0.81.0

- PENDING (owner): right-click menus of a widget, an empty cell and a page tab (built and unit-tested, only the key menu was seen in the window); `Esc` cancel of a drag; `Ctrl+C`/`Ctrl+V`/`Ctrl+D`; the shortcut recorder and the `Website…` / `Browse…` rows of the picker; `Change action…`; `Run setup again` (About card in Settings) and the empty-page buttons; the result of all this on the phone (the phone is paired with the owner's agent; the new buttons were saved only in the copies); the Esc key hid the window once during automation, not reproduced by hand.

## T14.4a–T14.6 — key preview, big icons, S9, simpler window (2026-11-15)

SUPERSEDED by 0.81.0

- PENDING (owner): **S9 (`232512e0080c7ece`) is locked** (the screen is off and the PIN screen `Bouncer` is up), so the APK was installed but nothing could be run on it. Unlock it and turn on "stay awake" (Developer options) or remove the lock for the time of the check; then T14.5a can be done: pairing, the `A57 only - S9 PENDING` items (T7.1, T7.2, T7.4, T7.5, 7×4 grid), `s9-<theme>.png`, `s9-full.png`, fps per theme with `gfxinfo`, labels at a key side of ~80 px, the media widget title.
- PENDING (owner): A57 is not plugged in: `a57-full-<theme>.png` of T14.5 (use the headless snapshots above meanwhile).
- PENDING (owner): `Sharpen` on a real layout (the owner's old 96 px icons), the quick check of the grid choice with a widget too big for the new grid, `Forget` of a paired phone, the firewall hint (shows 2 minutes after a pairing without any connection), `Add check` dialog with a real address, `Choose…` for an app in the action form.


## T14.6a — leftovers (2026-11-15)

SUPERSEDED by 0.81.0

- PENDING (owner): in the real window (not automated — no way to click it from the session): `Choose…` in the action form (a program from the list and a `.lnk` through `Browse…`), `Forget` of a paired phone (on a test device in a copy of the config), `Add check` with `https://example.com` (the status must show on the phone / in `ws-smoke state`).
- PENDING (owner): `Sharpen` once in `Look` on the real layout: icons made before processing version 2 (trim, 6% margin, Shell frame cut) are redone; 7-Zip in the `Big icon` mode should now fill the key (checked on a stored PNG in `.tmp\icons-check`, not on the phone).
## T14.7 — Russian (2026-11-15)

SUPERSEDED by 0.81.0

- PENDING (owner): the tray menu in Russian (`Открыть настройки`, `Подключить телефон`, `Выход`) and its switch after `More → Settings → Language` (unit-tested, not seen: the tray of a test copy was not inspected).
- PENDING (owner): the pairing screen of a real unpaired phone in Russian (the shot `phone-ru-pairing.png` is headless Chrome at the S9 size with a Russian `Accept-Language`; the S9 is paired with the owner's agent and was not unpaired).
- Left in English on purpose: names of the four looks (AMOLED, Studio, Material, Glass), `Phosphor`, key names in shortcuts (`Ctrl`, `Alt`, `Shift`, `Win`), `USB`, `Wi-Fi`, `QR`, `CPU`, `RAM`; text that comes from the PC — validation messages (`ValidationIssue.message`), `press_result.error`, built-in page template names and their buttons (Rust, DATA_MODEL.md 7); the default page `Main` of a new layout; the weights of Phosphor icons in the picker.
## T14.9 — portrait orientation (2026-11-16)

SUPERSEDED by 0.81.0

- PENDING (owner / S9 later): the S9 was not reachable over `adb` any more (`adb devices` empty, no `192.168.10.9:5555`) when the phone part was due. Not done on a phone: `phone-portrait-<theme>.png` (4 looks), `phone-portrait-popup.png`, `phone-portrait-menu.png`, `mCurrentRotation` right after a restart in portrait, the safe-area bottom padding on a gesture-bar phone. Done and seen in the real window: `Look → Orientation` (cards, the turn dialog with the preview and the counter, `Rotate`, `Ctrl+Z` handler), `m14-orientation.png`, `m14-orientation-deck.png`. Recipe for the phone: a test copy `AISANA_CONFIG_DIR` with `display.orientation: "portrait"` listening on `127.0.0.1:9247` (the second agent does not take part in the single-instance lock), `adb reverse tcp:9247 tcp:9247`, the phone takes the USB candidate with the token copied in `devices.json`.
- PENDING (owner): `Ctrl+Z` after `Rotate` in the real window (the handler is on `Look`; checked by reading, not pressed).
## T14.10 — S9 acceptance before v0.2.0 (2026-11-16)

SUPERSEDED by 0.81.0

- DONE (S9 `232512e0080c7ece`, SM-G960F, 1080x2220; APK built from this tree, test agent on a copy of `.tmp\cfg-ru` -> `.tmp\cfg-s9`, `127.0.0.1:9247`, `adb reverse`; the owner's configuration was not touched): the phone connects over USB, live widgets (media with cover, clock, CPU/RAM) work.
- DONE portrait (3x8): `.tmp\phone-portrait-glass.png`, `-amoled.png`, `-studio.png`, `-material.png`, `phone-portrait-popup.png`, `phone-portrait-menu.png` (menu shows "App 0.1.0 · PC 0.1.0"); `mCurrentRotation=ROTATION_0` right after an app restart in portrait. The popup group of the copy has no children (the owner's layout has none), so it shows an empty popup that fits the screen.
- DONE landscape (7x4 copy `cfg-blur`, glass): the phone turns to `ROTATION_90`, `.tmp\phone-landscape-glass.png`: grid, widgets and keys as before. Note: the first landscape try with the 3x8 layout showed `layout.json invalid: Grid 3x8 does not fit landscape` (expected validation, my test edit, not a bug).
- fps on S9 (`gfxinfo`, 4 laps of swipes, p50 frame): portrait glass 34 ms (~29 fps, janky 97%), amoled 14 ms (~60+), studio 19 ms (~53), material 11 ms (~60+); landscape glass with the default aurora wallpaper 133 ms (janky 100%). Glass on the S9 stays below the 45 fps target in normal mode; the mode picked automatically was not read from the app.
- PENDING (owner): T14.5a items not covered here (pairing by QR, T7.1/T7.2/T7.4/T7.5 on the S9, labels at ~80 px, `Ctrl+Z` after `Rotate`, safe-area padding on a gesture-bar phone).
- DONE (S9): `release\Decka.apk` 0.2.0 installed, phone menu shows "App 0.2.0 · PC 0.2.0" (agent 0.2.0 on the `cfg-s9` copy). Release https://github.com/iqonkz/decka/releases/tag/v0.2.0 published; both README links answer 200.
- PENDING (owner): install from release v0.2.0 on a clean PC and phone; More -> About in the installed agent 0.2.0 (the update check against the now public repo was not looked at in the window).

## T15.2 — sound, player, sequences

SUPERSEDED by 0.81.0

- DONE (headless without `--dry-run`, copy of the config in `.tmp\cfg-t152`): `ws-smoke press mic-toggle` twice gave `mic.muted` true, then false in `ws-smoke watch` (the microphone is back as it was); the first `vars` patch carried `audio.volume`, `audio.muted`, `mic.muted`, `media.playing`.
- PENDING (owner): `shuffle` / `repeat` on a real player (Spotify, a browser tab): the key changes the player and `media.shuffle` / `media.repeat` follow; with a player that does not support it the key shows the error `The player does not support this`. Not pressed here, to leave the owner's player as it was.
- PENDING (owner): `out_mute_toggle` (`out-mute`): the sound goes off and `audio.muted` becomes true; `audio.volume` follows the system volume slider within about a second.


## T15.4 — library, sets, sequence editor

SUPERSEDED by 0.81.0

- DONE (real Tauri window, `npm run tauri dev` with `AISANA_CONFIG_DIR=.tmp\cfg-t154`, WebView2 driven over CDP): Library tab with categories, Sets tab with cards; `Add` on Media remote, Sound and Windows tools put 20 keys on an empty page and saved `actions.json` / `layout.json` of the copy; the sequence editor made a sequence of 2 actions and a pause and a key for it. Snapshots `.tmp\design\m15-library.png`, `m15-sets.png`, `m15-sets-added.png`, `m15-sequence.png`.
- PENDING (owner): drag a library item / set card onto a cell with a real mouse (only `Add` and double-click were driven); the ask dialogs (website, shortcut, page, group); the first-run guide cards (`Media remote` / `Sound` ticked, `Streaming` only with OBS found); the cell picker categories.
- PENDING (owner): the OBS items (`Set up OBS` until T15.6) and `Set up weather` (until T15.5) lead to More -> Integrations.

## T15.5 — weather

SUPERSEDED by 0.81.0

- DONE (real Tauri window with `AISANA_CONFIG_DIR=.tmp\cfg-t154`, real Open-Meteo): searched "Almaty", picked it, switched weather on, `Refresh now` answered `Updated.`; the weather widget placed from the library showed -5° / 1° and the place on the phone page (web client, 740x360). Snapshots `.tmp\design\m15-weather-settings.png`, `m15-weather.png`.
- PENDING (owner): `°F` units on the phone, and the widget in 3x2 / 4x2 with three days (not placed here).

## T15.6 — OBS Studio

SUPERSEDED by 0.81.0

- Not checked against a real OBS (not installed on the executor's PC); the protocol is covered by a stand-in server in `agent/core/tests/obs.rs`.
- PENDING (owner): OBS -> Tools -> WebSocket Server Settings -> Enable; Aisana -> More -> Integrations -> OBS Studio -> switch on, `Set password…`; the status line shows `Connected`; Library -> Sets -> Streaming -> `Add`; from the phone: Record starts a recording (the key turns red, `REC` runs in the widget), a scene key switches the scene, with a wrong password the status says `Wrong password` and a notification appears once.

## T15.7 — M15 acceptance

SUPERSEDED by 0.81.0

- DONE (web client in headless Chrome 740x360 against a stand-in agent with the M15 state; not the phone): the Streaming set keys, volume, timer, weather, OBS and the graph on one page in 4 themes `.tmp\design\m15-final-<theme>.png`, portrait 4x7 `m15-portrait.png` (the volume slider turns vertical), Russian library `m15-ru-library.png` (the settings window runs in Russian here).
- PENDING (owner): fps on the A57 for a page with volume + sys graph + obs (not lower than the same theme without them minus 10 %): no A57 was connected, and the S9 stayed locked (PIN), so no `gfxinfo` table was made.
- PENDING (owner): `release:agent`, `release:apk` and `adb install` were not run; the same check on a real phone (T14.5a items stay open for the same reason: S9 locked).

## T15.8 / T15.10 / T15.9 (final run, 0.3.0)

SUPERSEDED by 0.81.0
- DONE: T15.8 — `fitWidgetSize`, dimmed keys only for reserved variables (never in the editor preview), `previewSet` and the set drag shadow, drag of sequence steps: all unit-tested; the set also lands where it is dropped (`InsertContext.at`).
- DONE: T15.10 — `tools/render-logo.mjs` renders every PNG from `docs/assets/*.svg` in headless Chrome (alpha checked: the tile corners are transparent); Tauri icon set, Android adaptive icon (gradient background, glyph foreground + monochrome), legacy icons, splash, favicon, manifest icons, UI, README, NOTICE; the placeholder (`make-icon.ps1`, `icon-source.png`) removed by `git rm`.
- PENDING (owner): the logo in the real window and the tray at 16 px (not clicked or photographed from the session); the set drag shadow and the sequence step drag with a real mouse in the Tauri window (`m15-set-drag.png`).
- PENDING (owner): the launcher icon on the phone (`phone-launcher.png`), the themed (monochrome) icon on Android 13+, the splash, the pairing screen with the logo on the phone (72 px logo plus the form on a 360 px high screen: check that nothing is pushed off).
- PENDING (owner): T15.9 was skipped: the S9 (`232512e0080c7ece`) is connected but locked (`mWakefulness=Dozing`, lock screen), no A57. Everything listed above for M15 and T14.5a stays open: the volume slider and `Mic` by finger, `phone-m15-*.png`, the fps table per theme.

## Twitch (owner request, 2026-11-17)

SUPERSEDED by 0.81.0
- DONE (tests against a local stand-in of Twitch, no account): sign-in by code, polling, refresh of an expired token, clip, announcement, sign-out; no token in the section, the window or `config.json` in plain text; action and widget rules; the library item that asks for the text.
- PENDING (owner): register an application on dev.twitch.tv/console (Client Type: Public), paste the Client ID in More → Integrations → Twitch, `Sign in`, type the code on twitch.tv/activate: the channel name shows as signed in. Needs the real Twitch (not run from the session).
- PENDING (owner): the Twitch widget on the phone while live and offline (viewers, followers, title, game, time on air), `Clip` while live (and the message when offline), `Chat post` with a text, the red dot, the four themes.
- PENDING (owner): that Twitch accepts `scopes` in the device flow for a public client as built (`moderator:read:followers clips:edit moderator:manage:announcements`).

## YouTube (owner request, 2026-11-17)

SUPERSEDED by 0.81.0
- DONE (tests against a local stand-in of Google and YouTube, no account): the client secret (DPAPI), sign-in by code, polling (channel, live broadcast, viewers), refresh of an expired token, a chat message, sign-out; neither the secret nor a token in the section, the window or `config.json` in plain text; action and widget rules; the library item that asks for the text.
- PENDING (owner): make the Google project and the OAuth client of the type "TVs and Limited Input devices", paste the Client ID, `Set client secret…`, `Sign in`, type the code on google.com/device: the channel title shows as signed in. Needs the real Google (not run from the session). Google may show the application as unverified; add yourself as a test user in the consent screen.
- PENDING (owner): the YouTube widget on the phone live and offline, `YT chat` while live (and the message when not live), the quota (one look a minute is about 4 300 units in a day of continuous live stream).

## M16 — AI limits and approvals

SUPERSEDED by 0.81.0
- DONE (tests, no real Claude Code): statusline parsing, summaries per tool, permission allow / deny / pc / timeout / no phone / hang-up / second answer, loopback and hook-token checks, Codex fixtures (new and old format), install and remove on a temporary home (foreign keys, hooks and a foreign status line stay, one `.aisana-bak`), `burnEta`, the permission sheet in the store.
- PENDING (owner): `Install` in More → Integrations → AI coding, restart Claude Code: the line `Aisana · 5h …` shows in the terminal and the limits appear in the AI limits widget on the phone.
- PENDING (owner): a `Bash` request in Claude Code: the sheet opens on the phone (also with the screen dimmed); `Allow`, `Deny`, `Answer on PC` and the wait running out (60 s is easiest to try) all behave; `Allow` and `Deny` do not react in the first 0.4 s.
- PENDING (owner): with no phone connected the question shows in the terminal at once.
- PENDING (owner): Codex: the limits show in the widget (needs a Codex session with a `rate_limits` line).
- PENDING (owner): `Remove` brings back `%USERPROFILE%\.claude\settings.json` (compare with `settings.json.aisana-bak`); a foreign status line gives the warning line.
- PENDING (owner): the widget at 2×1, 2×2, 3×2 and 4×2 in the four looks on the phone, and the forecast line after about 10 minutes of use.
- DONE (tests): the Codex hook in `.codex\hooks.json` (foreign hooks stay, one `.aisana-bak`, a file made only for Aisana goes away with it); the format of the hook is from the official Codex docs (command hook, `timeout` in seconds, same decision JSON as Claude Code).
- PENDING (owner): Codex approvals: after `Install` open Codex, trust the hook with `/hooks`, ask for a command that needs approval: the sheet shows `Codex wants to use …` on the phone; `Allow`/`Deny` reach Codex; `Approve Codex on phone` off removes the hook.
- PENDING (owner): the installer's firewall rule (`installer/hooks.nsh`): the UAC prompt appears once at the end of the installation, `netsh advfirewall firewall show rule name=Aisana` then lists the rule for private and public; a refused prompt does not stop the installation; the uninstaller removes the rule. Then pairing over a PC hotspot and over a phone hotspot on a PC that was blocked before.
- PENDING (owner): `curl.exe` as the hook command under Codex on Windows (quotes, stdin) — not run against a real Codex.
## Since 0.6.0 (not released yet)

SUPERSEDED by 0.81.0
- DONE (tests): the connection check (statuses, firewall verdicts for Allow / Block / missing profile, the reach test against a real local port); the real PowerShell probe was run once on this PC (`cargo test -p aisana-core --lib diag -- --ignored`).
- PENDING (owner): Phone tab → Check the connection on the second PC: the lines are right; with the installer's rule removed the check says which network is not covered and `Fix the firewall` (UAC) repairs it.
- DONE (tests): the rules of Always allow (what is offered, what a rule covers, the history order and its limit, a rule answers with no phone, removing a rule brings the question back).
- PENDING (owner): with a real Claude Code / Codex: `Always allow: Bash: git status` appears for a plain command and not for `git status && …`; after it the same command is not asked again; the rule shows in AI coding and `Remove` brings the question back; tapping the AI limits widget opens the list of recent questions (the colours of ✓ ✗ ↩ ⚡ on the phone).
- DONE (tests): the app keys widget helpers, the eight new page templates are valid layouts, follower alerts (first look only sets the mark), YouTube go live / end against the local fake.
- PENDING (owner): the shortcuts of the new templates (Outlook, Word, Excel, PowerPoint, Canva, Telegram, WhatsApp, Discord) were written from memory of each program's documentation and not tried in the programs; the exe names (`olk.exe`, `whatsapp.root.exe`, `canva.exe`) depend on how the program was installed.
- PENDING (owner): the App keys widget on the phone: bring a program that has a page to the front and the keys of that page fill the widget; a program without a page shows the hint and its exe name.
- PENDING (owner): the installer pictures at 125% / 150% scaling look sharp; a new follower on Twitch rings on the phone (needs a live channel); YT go live / YT end with a stream scheduled in YouTube Studio.- PENDING (owner): `Deny and say` buttons under a permission question (three built-in texts, editable in AI coding): the chosen text appears as Claude Code's reason for the denial; Codex likewise.
- PENDING (owner): a page with hours of the day (Pages → the page's card → Show at certain hours): the phone opens it inside the hours when no program page applies, and goes home after; hours across midnight.
- PENDING (owner): the banner in Pages (`X is in front and has no page`) appears for a program with a template and adds the page in one click.
- PENDING (owner): the phone's `Cannot reach the PC` screen with the three hints after about 8 seconds (stop the agent to see it).
- PENDING (owner): Teams and Chrome/Edge keys (Teams `ms-teams.exe`; shortcuts from Microsoft's own table).

## M17 — owner's list 2026-11-19

SUPERSEDED by 0.81.0
- DONE (tests): the collectors a layout needs (`needed_collectors`), `patch sys` keeps the references of the data of the keys, the shortcut state functions, the system operations and their programs, the app strip (`strip_for`, a strip key runs only for the strip shown), `orientationLock` for the six combinations, the battery list (dedupe by name, PC first, ≤ 8, variables, device icon by name), IMAP (quoting, `STATUS`, `NO`/`BAD`, a dialog on text), the Windows toast texts from a `ToastGeneric` fixture, the exception list, `notif_open` with an unknown id launches nothing.
- DONE (measured): the tree of `aisana-agent.exe` with the settings window closed: 235.8 MB private before (agent 21 MB + 6 WebView2 processes), 13.8 MB after (debug build, own copy on port 19247, window not created because of `--minimized`).
- DONE (probe, 2026-11-19): `UserNotificationListener` works in an unpackaged exe (`Current()` ok, access `Allowed`, `GetNotificationsAsync(Toast)` answered; only the count was read, no text).
- PENDING (owner): the settings window opens from the tray in ≤ 1.5 s after being closed, the tab and scroll come back, `aisana://` and a second launch of the exe also open it; ten seconds after closing, Task Manager shows no `msedgewebview2.exe` under Aisana.
- PENDING (owner): swiping between pages on the phone is smooth (no jerk at the end of the settle), also with the Glass theme.
- PENDING (owner): the shortcut field: `Win+D`, `Alt+Tab`, `Win+Shift+S`, `Ctrl+Alt+Delete` chosen with the switches and the key list; a lone `Win`; without a key `Pick a key` and nothing is saved.
- PENDING (owner): the new system keys on a PC you can afford to restart: lock/sleep (as before), hibernate (with hibernation off: `Hibernation is turned off in Windows`), display off, empty the recycle bin (also when it is empty), Task Manager, Settings, Explorer; shut down, restart and sign out only when ready for it.
- PENDING (owner): the app strip on the phone: bring Word (no page of its own) to the front: the strip slides out at the right edge (bottom in portrait) in 220 ms; a tap outside folds it to the tab and does not press the key under the finger; `⋯` → Only the tab / Never; the phone menu lists the programs with `Never` and `Show again`.
- PENDING (owner): `Turn` in the phone menu (Auto / Normal / Upside down) on a real phone, in landscape and portrait.
- PENDING (owner): the Battery widget at 1×1, 2×1, 2×2, 3×1 with a Bluetooth headset or keyboard that reports its charge (a laptop for the PC line); a device without a charge is not shown.
- PENDING (owner): Mail: a mailbox with an app password (Gmail, Yandex, Mail.ru, iCloud) shows its unread count in the widget within two minutes and at once after `Check now`; a wrong password shows `Sign-in failed` and is not tried again until a new password is set; a tap on the row opens the page chosen as the open action. Not run against any real mailbox from the session.
- PENDING (owner): Windows notifications: switch on in More → Integrations → Windows notifications (Windows asks its own question the first time), a new toast shows on the phone as a 4 s toast (or in the Notifications widget), the exception list hides an app, a tap opens the program, a toast read in Windows goes from the phone.
## M18 — security (2026-11-20)

SUPERSEDED by 0.81.0
- DONE (tests): the vectors of `shared/fixtures/crypto-v2.json` (`K_dev`, `S_code`, the three `okm`, both MACs, frames with counter 0 and 1) in Rust and TS; a wrong MAC → 4401; a forged `auth_ok` ends the client; a replayed, skipped or changed frame → 4400 (both sides); plain text after the handshake → 4400; `hello` v1 from another address → 4426, from loopback works; `pair_qr` once, `pair_code`, then device login; an old `devices.json` with `tokenHash` logs in with the old token; `policy(category, request)` for all combinations and the end-to-end run with a forced category; `allowPublic: false` closes at once; 5 handshakes a minute on a public network; `perm_answer` of a phone without the right is ignored; `allow_always` for a whole tool is a single allow; a phone rule belongs to its session and ends after 8 h; shutdown 10 s after connecting and a second one 5 s later are refused; a messenger notification goes out without its text; plain secrets in `config.json` are encrypted at load; no secret in the log after pairing, login, `perm_answer`, OBS and mail.
- DONE (live, headless): `ws-smoke` pairs by code, reads the state and presses over v2; `devices.json` holds no token.
- PENDING (owner): update the phone and the PC to this version together. A phone with 0.8.x shows `Update the Aisana app to continue.` and does not connect; after updating, the paired phone connects **without** pairing again.
- PENDING (owner): pairing by the QR code of the Aisana window on the phone, and by typing the code (More options is not needed: the code is under the QR). Both work on the home Wi-Fi.
- PENDING (owner): the screen `This is not your PC`: delete `devices.json` on the PC (or reinstall), restart the agent: the old phone shows the screen with `Retry` and `Pair again` and does not try again by itself.
- PENDING (owner): a public network. Set the hotspot of the phone (or any network) as `Public` in Windows. The Phone page says `Public network — encrypted, only the Aisana app, pairing by QR`; the address in a browser gives a blank 404; the app connects (already paired) and pairs by QR; a typed code says `On a public network pair with the QR code or USB`. `Allow phones on public networks` off: the app does not connect on this network at all (and does on a private one).
- PENDING (owner): a new phone cannot answer Claude Code until `Can answer Claude Code` is on for it (the Phone page, the list of phones): with it off the question stays in the terminal. A phone paired before this version has it on.
- PENDING (owner): a dangerous Claude Code command (for example `rm -rf build`): `Allow` on the phone is a 1 s hold with a ring, a tap says `Hold to allow`, no `Always allow`. `Always allow` of a safe command from the phone: the rule shows in More → Integrations → AI coding → Rules as `from Phone <name>, until <time>`; it does not apply in another Claude Code session; it is gone after 8 hours.
- PENDING (owner, a PC you can afford to restart): a `shutdown` key pressed in the first minute after the phone connected answers `Too soon after connecting`; two presses in a row answer `Wait a little before trying again`; the log line is `system shutdown by <phone>`.
- PENDING (owner): a message in Telegram/Outlook/Teams shows on the phone as `New notification` + the program name, without text; More → Integrations → Windows notifications: `Full text` for that program brings the text back; `Don't show` hides it.
- PENDING (owner): the release has `SHA256SUMS.txt`; `Get-FileHash` of the installer and the APK equal their lines.

## T17.8 — library panel (2026-11-21)

SUPERSEDED by 0.81.0
- DONE (screenshots, Chrome with a mock IPC, `node tools/ui-shots.mjs all`): `ui-library-ru.png`, `ui-sets-ru.png`, `ui-apps-ru.png` at 1000 px and `ui-library-ru-min.png` at 760 px: nothing cut off, the head does not scroll, the segments fit, rows show `+` on hover.
- PENDING (owner): in the real Tauri window (WebView2): the thin scrollbar, `+` on a row adds the key to the first free cell (`No free cell on this page` when the page is full), `Esc` clears the search, `↓` goes from the field to the list, `Enter` on a row adds it.

## M19 — 11 languages (2026-11-21)

SUPERSEDED by 0.81.0
- DONE (tests): every dictionary has every key of `en.ts`, no empty text, the same `{placeholders}`, at most 20% of the texts equal to English (names excepted); plural forms for every language by `Intl.PluralRules` (Arabic has all six); `auto`: `zh-TW`→`zh`, `pt-PT`→`pt`, `kk-KZ`→`kk`, `sw`→`en`; every text of the catalog, the sets and the template captions in all 11 languages (labels ≤ 12 characters); tray texts and `GetUserDefaultUILanguage` ids; `display.language` accepts the 11 codes.
- DONE (screenshots, Chrome with a mock IPC, `node tools/ui-shots.mjs all`): `.tmp\shots\i18n-de.png`, `i18n-ar.png`, `i18n-kk.png`, `i18n-ja.png` (and `i18n-de-more.png`, `i18n-ar-more.png`): Arabic mirrors the window but not the grid; no tofu in Chinese/Japanese/Kazakh; long German names are cut with an ellipsis.
- PENDING (owner): Kazakh and Russian read by a native speaker; the other nine are machine translations.
- PENDING (owner): on the phone: switch the language in the window, the phone follows within a second; Arabic: the menu and the sheets mirror, the grid and the page swipe do not; Hindi, Chinese and Japanese show real letters on the Galaxy (system fonts of Android).
- PENDING (owner): the tray menu in a Windows with another UI language (`auto`), for example German.

## M20 — flip, limits widget, one-click updates (2026-11-21)

SUPERSEDED by 0.81.0
- PENDING (owner): T20.1 on the phone: with `Turn → Auto`, put it on its other side (charging port up, then down): the screen flips within a second and stays; the layout orientation (portrait/landscape) never changes. With a phone on USB: `adb shell dumpsys window | findstr mCurrentAppOrientation` changes between `0` and `8` (landscape). No phone was connected when this was written.
- DONE (screenshots, headless Chrome, `node tools/ai-shots.mjs`): `.tmp\shots\ai-2x1.png`, `ai-2x2.png`, `ai-4x2.png` (AMOLED) and `ai-2x2-material.png` on an 800x360 phone-sized deck: no cut text, nothing below 11 px; long session names and the `ctx` part are left out when they do not fit.
- PENDING (owner): the limits widget on the phone at 2x1, 2x2, 3x2 and 4x2 (ring colours at 70% / 90%, the `↻` and `⚠` lines, the details sheet on a tap).
- PENDING (owner): one-click update of the agent, on the NEXT release after 0.11.0 (0.11.1): More → About → `Update to 0.11.1` downloads, installs passively and restarts the agent. The update key is in `%USERPROFILE%\.decka-signing\updater.key` (password under DPAPI in `updater.pass`); back both up: without them installed agents cannot take later updates.
- PENDING (owner): update of the phone app from the PC, also on 0.11.1: the phone menu shows `Update Aisana to 0.11.1`, the progress, then Android's installer (the first time: allow installing from Aisana). The pairing stays because the APK has the same signature.

## M21 — voice control, PC side (C2, 2026-11-22)

SUPERSEDED by 0.81.0
Everything below needs a PC with a microphone and the voice models installed (`More → Voice → Turn on`); nothing of it could run without them.
- PENDING (owner): hotkey from the PC. With voice control `Ready`, press `Ctrl+Alt+Space` in any program: the pill appears at the top centre of the screen with the mouse cursor and says `Listening…`. Press the hotkey again: the recording ends. Change the hotkey in the window (for example `Ctrl+F9`): the old one stops working at once, the new one works without a restart. Turn voice control off: the hotkey does nothing.
- PENDING (owner): busy hotkey. Set a chord another program uses (for example one of a screenshot tool): the window shows an error under the hotkey (`The hotkey … is used by another program`), voice control still works from the phone; after choosing a free chord the error goes away.
- PENDING (owner): recording. Say `volume up` (the volume rises), `open calculator` (Calculator opens), `lock the computer` (see the confirmation below). Stay silent after speaking: the recording ends by itself after about a second. Speak for more than 30 s: it is cut and recognised. Press `Esc` while listening: the pill goes away, nothing is run. The first request after a pause shows `Loading…` while the models start; a later one is quick. The wave of the pill follows the voice.
- PENDING (owner): the pill does not steal the focus. Type in Notepad and start voice control with the hotkey: the cursor stays in Notepad, the typed text is not interrupted, the title bar of Notepad does not turn grey. Click `Yes` / `No` on the pill with the mouse: the focus stays where it was. The pill is not in the taskbar and not in `Alt+Tab`. It is gone about 4 s after the result (look in Task Manager: no extra `msedgewebview2` processes after that).
- PENDING (owner): confirmation of `lock`. Say `lock the computer`: the pill shows `Lock the computer` with `Yes (Enter)` and `No (Esc)`. `Enter` or a spoken `yes` locks Windows; `Esc`, `No` or waiting 10 s cancels (`Cancelled`) and the computer stays unlocked. After the answer `Enter` and `Esc` work normally again in other programs (they are caught only while the pill is asking).
- PENDING (owner): voice from the phone. With the phone paired, hold the microphone button and say `volume down`: the PC volume falls, the phone shows the result (in the language of the phone). A confirmation (`lock`) appears as a sheet on the phone; `Yes` on the phone locks, and the pill does NOT appear on the PC (the request is the phone's). Pressing the hotkey on the PC while the phone records is refused without breaking the phone's recording.
- PENDING (owner): no microphone. Disable the microphone in Windows (`Settings → Privacy → Microphone` off, or unplug the headset and choose it in the window first): the hotkey shows the pill with `No microphone found`, then it goes away; the hotkey keeps working. Choose a microphone in the window that is later unplugged: the default one is used.
- PENDING (owner): language of the texts. Switch the language of the window to Russian: `Didn't catch that` on the pill becomes `Не расслышал`, the lock question is `Заблокировать компьютер`; the phone shows the same words in its own language.
- PENDING (owner): tools without an action of their own (C3, 2026-11-22). Say each with the PC hotkey: `set volume to 30 percent` (the volume of Windows becomes 30 and an unmuted state); `switch to Chrome` with Chrome minimised (it comes to the front); `close Notepad` with an unsaved Notepad (Notepad asks to save, nothing is lost); `move this window to the other monitor` on two monitors (the window keeps its relative place; a maximised window stays maximised) and on one monitor (`There is only one monitor`); `which monitor is this` (`Monitor 1 of 2`); `set a timer for 1 minute` (a notification `Timer · 1 min` on the PC and a toast on the phone after a minute); `start dictation`, then click into Notepad and say a phrase that is also a command, e.g. `volume up` (the text `volume up` is typed, the volume does not change); `go to page <name of a page>` with a phone connected (the phone swipes to that page).
- PENDING (owner): AI path (C4). With the models installed, say a phrase that is not in the table, e.g. `make it a bit quieter, I'm on a call` (volume down) or `pull up the weather in Almaty` (a web search). The first request after a pause shows `Loading the model…`; a nonsense phrase ends with `Didn't get that — try again` and nothing happens.
- PENDING (owner): phone voice (C5). On the phone hold the microphone button, say `turn the volume up` (the same result as from the PC); first use asks for the microphone permission (refuse it once: the hint `Allow the microphone for Aisana in Android settings`); say `lock the computer` and answer the sheet with Yes / No; turn Wi-Fi off in the middle of a phrase (nothing happens on the PC, the button returns to idle).
- PENDING (owner): 0.20.1 voice, tap and silence (T21.8). With voice control `Ready`: (1) press `Ctrl+Alt+Space`, say `volume up`, stay silent: the wave moves while you speak (the bars lie low in silence), about 2 s after the last word the pill goes to `Thinking…` and the command runs by itself; (2) press the hotkey and stay silent: after 5 s `Didn't hear anything`; (3) press the hotkey, say `write hello` / `type hello` with Notepad in focus, then click the stop button (or anywhere on the pill) at once: the recording ends, `hello` is typed into Notepad (the focus stays in Notepad); (4) on the phone TAP the microphone button (no hold): it listens, the icon becomes `stop`, the ring follows the voice, silence for 2 s ends it by itself, a second tap ends it at once; (5) hold the button 250 ms or more: walkie-talkie, release ends it, silence does not; (6) drag the button more than 8 px: it moves and snaps to the edge, no voice starts; (7) hold the button for a long time: no context menu, no text selection, no long-press sheet of the page; (8) unplug or mute the microphone: `Microphone is unavailable`; (9) the pill never stays in `Listening…` more than 30 s (it ends with `Something went wrong, try again`).- PENDING (owner): 0.20.3 voice on the PC and the phone (T21.11). (1) `Ctrl+Alt+Space`, say `open calculator`: the pill stays, the wave moves, the calculator opens (with the slow recognition of M21-4 it can take about 20 s); (2) on the phone hold a key: no context menu, no text selection; (3) say a phrase on the phone and check `%LOCALAPPDATA%\Aisana\logs\voice.log`: `chunk ...` lines and `event AudioEnd` appear (the voice_chunk of the phone reach the PC).

- PENDING (owner): T22.10 smart dictation. Voice control Ready; Notepad in focus: (1) press and release Ctrl twice quickly: the pill listens, say "ну привет как бы я завтра приду э-э позже": about 2 s after the last word the cleaned text ("Привет, я завтра приду позже.") is typed; (2) Ctrl+C and Ctrl+V do NOT start it; (3) one tap of Ctrl while it listens ends the recording, Esc cancels; (4) dictate more than 300 characters: the text arrives through the clipboard and your earlier clipboard text is back after a second. The trigger (double Ctrl / a chord / off), the mode (clean / raw) and the dictionary have no controls in the window yet: they are read from dictation.json in the configuration folder (UI follow-up, see BLOCKERS).
- PENDING (owner): T22.11 selected text. In Notepad type "i has a apple", select it, press the voice hotkey and say "fix the errors": the selection becomes "I have an apple." and your earlier clipboard text is back; "translate to German" replaces with a German text; "summarize" / "explain" leave the text and show the answer on the pill and the phone; with nothing selected: "Select text first"; Ctrl+Z in Notepad undoes a replacement. The model chooses the tool from the phrase; phrases for the fast path are the job of T22.11b (second agent).
- PENDING (owner): T22.12 help with the screen. Checked without running a model (2026-11-25): the Qwen3.5 repositories (unsloth/Qwen3.5-4B-GGUF and -2B-GGUF) have mmproj-F16.gguf under Apache-2.0 (672 MB / 668 MB, SHA-256 in shared/ai/manifest.json), and llama-server b12602 has --mmproj. Live: open a window with an error message, press the voice hotkey, say "what does this error mean" (the model chooses screen_ask): the first time the pill asks "Download the Screen help package (about 0.7 GB)?"; Yes downloads it (no progress bar yet: the pill stays in Thinking for a few minutes), restarts the model server and answers in at most 120 words (cut to 300 characters on the pill). Nothing of the screen is saved: check that %LOCALAPPDATA%\Aisana has no new picture and voice.log has no text of the window. The icon of a camera in the pill ("Looking at the screen") is not drawn yet.
- PENDING (owner): T22.13 reminders and lists. Say "remind me in 2 minutes to check the oven": a toast, a line in the notification strip of the phone and the pill after 2 minutes (the reminder fires within 20 s of its time); "remind me tomorrow at nine to pay rent" then "what are my reminders" lists both; "add milk to the shopping list" (the list is made on the first use), "what is on the shopping list", "remove milk from the shopping list"; "delete the shopping list" asks first. Close Aisana, wait past a reminder, start Aisana: one notification Missed: .... Files: reminders.json and lists.json in the configuration folder. The widgets of the phone (reminders, list) and the window More -> Reminders are not built yet: see BLOCKERS 2026-11-25.
- PENDING (owner): T22.14 brief of the day. With weather and mail on and a reminder for today, say "good morning" / "what do I have today" (the model chooses day_brief): the pill shows 3-5 sentences with only your own numbers and names; if the model writes anything that is not in the data, the plain facts are shown instead; with nothing to tell: "Nothing to report". The sheet on the phone (cards by section) and the setting Morning brief on the phone at the first unlock of the day are not built yet: see BLOCKERS 2026-11-25 (T22.14).
- PENDING (owner): T22.15 memory. Say "remember that Aigerim is my wife" ("Remembered: ..."), then "write to Aigerim" with a field in focus: the model uses the name from memory; "forget Aigerim" asks first and then "Forgot: ..."; a phrase without "remember" never adds anything. The file is memory.json in the configuration folder (at most 200 facts, no phrases are recorded). The list More -> Voice -> Memory is not built yet: see BLOCKERS 2026-11-25 (T22.15).
- PENDING (owner): T22.16 phone widgets (2026-11-25). In the editor add `Reminders` and `List` (Library, 2x2 by default, 2x1 smallest; the list has a drop-down of the names of your lists). Say "add milk to the shopping list" and "remind me in 10 minutes ...": both appear on the phone within a second. Tap a row of the list: the tick shows at once, the item goes to the bottom, struck through at half opacity; tap again: it comes back; with the agent stopped the tick rolls back on the next patch. A deleted list shows `List not found`, an empty one `List is empty`, no reminders `No reminders`. Rows are cut to one line with an ellipsis; the time is `HH:mm` today, otherwise `Wed 09:00` (the weekday in the language of the phone).
- PENDING (owner): T22.17 PC windows and pill (2026-11-25). `More -> Reminders`: add a reminder with a date-time and text (a past time is refused), edit the text in place (click, Enter), change the time, delete with the bin; `Show done` shows finished ones; `Lists`: new list, tick, add and delete items, rename, delete a list (asks first). `More -> Voice`: `Dictation` (Double Ctrl / Shortcut with the key field / Off, Clean / Raw, the dictionary one phrase per line) takes effect at once (the trigger is re-registered; check that Off stops the double Ctrl); `Memory` lists the facts with `N / 200`, edit in the row, bin, `Forget all` asks first. The pill says `Dictating...` with a microphone while a dictation listens, and `Looking at the screen` with an eye while the screen help works; a due reminder shows its text on the pill for 5 s (not while a voice request runs). The harness pictures (`node tools/voice-shots.mjs`, scenes `m22-*`) show blank bins because the harness does not serve the Phosphor files; the app does.

- PENDING (owner): 0.23 phone widgets and screens (T23.5b / T23.R3). Pair the phone and look at the same page in each of the four themes (AMOLED, Studio, Material, Glass), landscape and portrait: widgets share one look (a small header, the same corners and padding), the empty and waiting states are quiet (`WidgetEmpty`, skeletons), numbers move smoothly, the cover colour of `Now playing` tints its tile and never makes the text unreadable. The `Keys` editor of the window shows the same widgets in its preview.
- PENDING (owner): 0.23 hourly weather (T24.1). With weather on, the `weather` widget in a size with room for it shows the next six hours (`HH:mm`, icon, temperature) starting with the next full hour; around midnight the list continues into the next day; with the PC offline for 3 hours the widget goes empty as before. Say `good morning` when rain or snow is forecast within six hours: the brief says `Rain expected around HH:mm` (only a time that is in the data).
- PENDING (owner): 0.23 lyrics (T24.2, off by default). (1) With `Integrations -> Lyrics` OFF play a song: nothing is sent (check the Windows firewall log or Resource Monitor: no connection to lrclib.net). (2) Switch it ON (the card says that the artist and the title go to lrclib.net): the first request goes out when the next song starts, not before; the text appears on the large `Now playing` widget (4x2 and up) with the current line bright and the neighbours dim; a song from YouTube in the browser (`Artist - Title (Official Video)`) is found too. (3) Long press the text: the pills `-0.5 s` / `+0.5 s` appear for 4 s, tap them: the lines move, the shift is kept for this song (play it again tomorrow); a video that is longer than the record by more than 3 s shows the text without a highlight. (4) Switch it OFF: the text disappears from the phone at once. Files: `%LOCALAPPDATA%\Aisana\lyrics\` (cache, at most 500 files), `lyrics_offsets.json`.
- PENDING (owner): 0.23 recurring reminders (T24.4). Say `remind me every day at 9 am to take pills`, `напомни по будням в 8:30 вставать`, `remind me every Monday at 10 am to plan the week`: each is one line in `More -> Reminders` with its next time; when it fires the line stays and moves to the next time (a daily one tomorrow, weekdays skip Saturday and Sunday, a weekly one a week later). Delete the line: the whole series goes. Close Aisana for a day or more, start it: one `Missed` notification per series, not one per day. The window's time panel (`Once · Daily · Weekdays · Weekly`) and the repeat icon in the row are the follow-up of the second agent if they are not there yet.
- PENDING (owner): 0.23 keyboard in the settings window (T24.3b). Press Tab from the first element through every page (Keys, Look, Phone, Voice, Reminders, Integrations, Actions, Settings, About): the focus is always visible, never lost in a hidden element, Enter / Space press buttons and switches, Esc closes dialogs and pickers, the search box opens with its shortcut and a result is chosen with the arrows and Enter (the page scrolls to the setting and highlights it for about a second).
- PENDING (owner): 0.23 onboarding (T24.3b). Run `About -> Run setup again`: the new steps look like the rest of the window (light and dark), the phone is paired from the QR step, the apps step adds buttons, the voice step offers the download without starting it by itself.
- PENDING (owner): 0.23 calc and short answers (T23.B). With the AI pack: `54 умножить на 114` shows `54 × 114 = 6156`; `how many days in a leap year` is answered in a few words; `what is the bitcoin price today` asks `I can't know that offline, search the web?` and opens the search only after Yes; `напомни в 22.14 сделать дизайн` is saved for 22:14.
- PENDING (owner): 0.50 guide on Word "save as PDF" (T27.5, 4B and then 9B). Open a document, say `как сохранить как PDF` / `how do I save as PDF`: the island shows a card (goal, "Step 1", the hint, Back, Stop), a frame with a bubble lights the element, and after you press it the next step appears. Say `дальше` / `назад` / `стоп`. After a successful guide save it (`remember how to ...`); the second time it must go without the model (no "~N s").
- PENDING (owner): 0.50 guide in Windows Settings "dark theme" (T27.5, 4B and 9B). Same card; the steps lead Personalization -> Colors -> Choose your mode -> Dark. Partly checked by the agent (2026-11-26, 4B, `cargo run -p aisana-core --example guide_demo`): the window was read through UI Automation (82 elements in 0.3 s) and the model chose a real element of the list as step one ("Personalization"); the loop itself (highlight window, waiting for the click, next steps) was not driven by hand.
- PENDING (owner): 0.50 guide in Chrome "clear browsing history" (T27.5, 4B and 9B). Chrome exposes its page to UI Automation only with accessibility on: if the list is empty the guide says it cannot see the buttons (the vision fallback is not built, see BLOCKERS).
- PENDING (owner): 0.50 find and press (T27.3/T27.4). `где сохранить` highlights the element; `не то` goes to the next one; `нажми это` presses it; `нажми на экране удалить` (a dangerous name) asks for a `да` first and presses nothing before it; `прокрути вниз`, `закрой вкладку` work in a browser.
- PENDING (owner): 0.50 highlight window (T27.2). The frame follows the element on a second monitor too, is click-through, and goes away on a click into it, on another window, on `стоп` and after 30 s.
- PENDING (owner): 0.50 read aloud (T27.9): select a paragraph, `прочитай вслух` reads it with the Windows voice; `стоп` cuts it; with nothing selected the text under the mouse is read.
- PENDING (owner): 0.50 work modes (T27.10): `запомни расклад как работа` with a few programs open, close them, `рабочий режим` starts and places them; the settings list shows, edits and deletes modes. The focus timer of a mode is not started yet (see BLOCKERS).
- PENDING (owner): 0.50 notices (T27.8): fill the memory/CPU or lower a Bluetooth device charge; a short note appears on the island, not twice within 30 minutes, not over a full-screen program; the switch in Settings -> Voice turns it off.
- PENDING (owner): 0.50 extended model (T27.7): on a PC with 16 GB RAM the settings offer "Extended"; the download size is shown first; after it the server restarts and the 4B file is removed.
- PENDING (owner): 0.50.1 voice on a weak PC (T28.R, work PC with 8 GB RAM and 2 GB video memory) — **publish the release only after this**. (1) Install the draft, Settings -> Voice: with the 4B model the line "For this PC the light 2B model is better" and its button are shown; nothing switches by itself. (2) `Check voice` with 4B, then with 2B: all four steps are OK with their times; speak when the second step says "Speak now". (3) Say a command by the hotkey: the island shows Heard -> Understood -> the answer. (4) Attach `%LOCALAPPDATA%\Aisana\logs\voice.log` if a step fails, and say which reason the panel shows. Watch in particular: on a 2 GB **NVIDIA** card the speech recognition still runs on the card (the rule is unchanged) — a step 2 failure there is the first thing to report.
- PENDING (owner): 0.50.1 CPU of the island and the M27 live run (T27.F items 2 and 3, not done on the development PC).

## 0.51.0 (M29)

SUPERSEDED by 0.81.0

- PENDING (owner): 0.51 (1) Диктовка в Блокноте: поставь курсор в текст, начни диктовку, скажи «раз, два, три» → у курсора маленький орб (большого острова нет), текст напечатан в этом же поле, Блокнот остаётся активным.
- PENDING (owner): 0.51 (2) Диктовка в поле на сайте; пока идёт распознавание, щёлкни по пустому месту страницы → пузырь «Скопировано: вставь Ctrl+V», `Ctrl+V` вставляет сказанное.
- PENDING (owner): 0.51 (3) Раскладка русская: выдели фразу, скажи «переведи выделенный текст на английский» → выделение заменяется переводом (не словами «this text»), прежний буфер обмена на месте.
- PENDING (owner): 0.51 (4) Пакет «Помощь по экрану» удалён: «что на экране» → вопрос с кнопками «Да» / «Нет» внутри панели; скажи «да» → полоса загрузки с процентами, потом ответ про окно.
- PENDING (owner): 0.51 (5) Включи музыку, нажми клавишу голоса → музыка тише (около 20 %), после записи прежняя; выключатель «Приглушать музыку» отключает это.
- PENDING (owner): 0.51 (6) Играет музыка → у верхнего края полоса 10 px; наведи и подожди → три строки песни; убери мышь → снова полоса; в полноэкранном видео полосы нет; высота и позиция из настроек действуют.
- PENDING (owner): 0.51 (7) «включи светлую тему», потом «включи тёмную тему» → меняется тема Windows, остров говорит, какую включил; «тема Aisana» → открываются настройки вида Aisana.
- PENDING (owner): 0.51 (8) «сделай скриншот», «скриншот окна», «снимок области» (выдели мышью, потом ещё раз с `Esc`) → картинка вставляется `Ctrl+V` и лежит в `%TEMP%\Aisana\shots`; после `Esc` ничего не создано.
- PENDING (owner): 0.51 (9) «добавь кнопку блокировки» → в острове черновик (значок, подпись, страница) → «да» → кнопка на телефоне; на полной странице → «На странице нет места»; «добавь кнопку открыть сайт» → окно настроек с этим пунктом.
- PENDING (owner): 0.51 (10) Настройки → Голос → «Отвечать голосом» вкл; «сколько свободной памяти» → ответ читается вслух, музыка на это время тише; нажатие клавиши голоса прерывает чтение.
- PENDING (owner): 0.51 (11) Настройки → Голос → «Что можно сказать» → 11 свёрнутых групп; поиск «скриншот» раскрывает нужную; пометки «без ИИ / нужен ИИ» видны.
- PENDING (owner): 0.51 (12) Меню → «Помощь по экрану»: переключатель, «Скачать» показывает проценты, «Удалить» удаляет; Интеграции: карточки всех интеграций с верным состоянием «подключено / не настроено». В Блокноте скажи «где кнопка Файл» → вокруг «Файл» фиолетовая рамка с подписью, остров отвечает «Вот: Файл».
- PENDING (owner): 0.51 (13) Библиотека → «Вебхук»: адрес `https://…` или `http://192.168.…` → нажатие на телефоне срабатывает (ошибочный код показывается тостом); `http://example.com` не сохраняется.
- PENDING (owner): 0.51 (14) Настройки → Голос → «Выгружать модель при простое» → «Через 1 мин»: через 1–1,5 минуты без голоса `llama-server` и `whisper-server` пропали из диспетчера задач; следующая команда загружает их (в острове «Загружаю модель… ~N с») и выполняется.
- PENDING (owner): 0.51 (15) «заблокируй компьютер» → нажми мышью «Нет» в острове → «Отменено», активное окно не изменилось, компьютер не заблокирован.

## 0.51.1 (T29.P)

SUPERSEDED by 0.81.0

Обнови и ПК, и APK на телефоне.

- PENDING (owner): 0.51.1 (1) Открой на телефоне вторую страницу, скажи ПК или телефону «добавь кнопку блокировки», затем «да» → кнопка появилась на этой странице.
- PENDING (owner): 0.51.1 (2) Вебхук на несуществующий адрес своего сервера (`https://…/нет-такого`), нажми на телефоне → тост «Вебхук ответил кодом 404»; на выключенный адрес `http://192.168.…` → «Вебхук не ответил».
- PENDING (owner): 0.51.1 (3) Вебхук с заголовком `Authorization: проверка123` → сохрани, открой `actions.json` → вместо значения `dpapi:…`; в окне он показан как `••••••`; сохрани без изменений → вебхук всё ещё срабатывает.
- PENDING (owner): 0.51.1 (4) Удали из папки `icons` картинку одной кнопки, перезапусти Aisana → раскладка на месте, у этой кнопки простой квадрат.
- PENDING (owner): 0.51.1 (5) Телефон по Wi-Fi и по USB подключается как раньше; в браузере ПК `http://localhost:<порт>/` открывается, а `http://127.0.0.1.nip.io:<порт>/` отвечает «this address is not allowed». Если ходишь по своему имени (VPN, домен) — добавь его в `server.allowedHosts`.
- PENDING (owner): 0.51.1 (6) Скопируй картинку, выдели фразу и скажи «переведи выделенный текст на английский»; потом вставь `Ctrl+V` в Paint → вставляется картинка. То же с файлом, скопированным в Проводнике.
- PENDING (owner): 0.51.1 (7) Продиктуй длинную фразу или переведи выделенное, открой `Win+V` → временного текста и перевода там нет (сама выделенная фраза может быть: её копирует программа по `Ctrl+C`).
- PENDING (owner): 0.51.1 (8) После музыки и команды подожди минуту, посмотри память `msedgewebview2` у Aisana → меньше, чем сразу после команды; «где кнопка Файл» в Блокноте дважды с паузой в минуту → рамка появляется оба раза.
- PENDING (owner): 0.51.1 (9) Настройки → Голос → «Лёгкое распознавание» вкл → идёт загрузка ~0,2 ГБ, потом голос работает; оцени, насколько хуже понимает; выключи → вернётся большая модель (загрузка 0,6 ГБ).
- PENDING (owner): 0.51.1 (10) Выгрузка «Через 1 мин», подожди, затем в Блокноте «где кнопка Файл» → остров «Загружаю модель… ~N с», после этого рамка вокруг «Файл».

## 0.60.0 (T29.P2, M30)

SUPERSEDED by 0.81.0

Обнови и ПК, и APK на телефоне.

- PENDING (owner): 0.60.0 (T29.P2) Настройки → «Помощь по экрану» выкл → спроси «что это за ошибка на экране» → остров спрашивает «Включить „Помощь по экрану“?», после «да» отвечает. Выключи снова и сравни память `llama-server` после следующей команды (должна быть примерно на 1 ГБ меньше).
- PENDING (owner): 0.60.0 (T29.P2) На ПК без видеокарты NVIDIA при новой установке голоса: Настройки → Голос → «Лёгкое распознавание» уже включено, подпись «распознавание идёт на процессоре».
- PENDING (owner): 0.60.0 (T30.1) Скажи «начни заметку» (первый раз остров просит предупредить участников) → в острове и в верхней полосе красная точка с таймером; запусти ролик в браузере, говори сам 2–3 минуты; «стоп заметка» → «Заметка сохранена»; Настройки → «Заметки»: в тексте есть и твои слова, и слова ролика, есть «Кратко / Решения / Задачи / Вопросы».
- PENDING (owner): 0.60.0 (T30.1) Та же заметка кнопками: «Заметка» из каталога на телефоне (кнопка краснеет «Стоп»), кнопка ■ в острове, подсказка «Начать заметку» в острове при вопросе голосом.
- PENDING (owner): 0.60.0 (T30.1) «Заметки»: поиск, «Открыть папку», «Удалить» с подтверждением; «Хранить звук» вкл → после следующей заметки рядом лежит `.wav`, выкл → звука нет.
- PENDING (owner): 0.60.0 (T30.1) Заметка во время настоящего звонка (Zoom/Teams/Meet) в наушниках: слышно ли собеседников в тексте; не мешает ли запись самому звонку.
- PENDING (owner): 0.60.0 (T30.2) «Что ест память?» → 5 программ с человеческими названиями («Google Chrome»), МБ справа; «Закрой <имя>» → «да» → программа закрылась или предложила сохранить; для программы, которая не закрывается (трей), через 5 с второй вопрос «Закрыть принудительно?».
- PENDING (owner): 0.60.0 (T30.2) Кнопка «Закрыть» в списке острова тоже сначала спрашивает «да?». Займи память выше 90 % на 2 минуты → остров «Память занята…» с кнопкой «Показать, что ест».
- PENDING (owner): 0.60.0 (T30.3) Виджет батареи на телефоне и ПК показывает телефон; «заряд телефона» голосом; разряди ниже 15 % без зарядки → в острове «Телефон: N %». Проверь, шлёт ли заряд APK на твоём телефоне (нужен `navigator.getBattery`).
- PENDING (owner): 0.60.0 (T30.4) В `modes.json` у режима задай `"focusMinutes": 1` → «включи режим <имя>» → через минуту заметка в острове и тост на телефоне «Фокус закончен».
- PENDING (owner): 0.60.0 (T30.5) «Как сохранить как PDF» в Word/Блокноте: шаги переходят после твоих действий без заметной задержки.
- PENDING (owner): 0.60.0 (T30.6) В игре или программе без кнопок для экранного диктора: «где кнопка <надпись>» → рамка на надписи; «нажми <надпись>» → клик в её центр. Нужен язык распознавания Windows (Параметры → Язык).
- PENDING (owner): 0.60.0 (T30.7) По 10 своих русских фраз (списки, напоминания по будням, «что нового в мире», «открой калькулятор») → понимает лучше, чем 0.51.1.
- PENDING (owner): 0.60.0 (T30.8) Настройки → Интеграции → Home Assistant: адрес и долгоживущий токен → «Проверить подключение», отметь устройства, сохрани. Кнопка «Свет» из каталога переключает лампу и меняет цвет по её состоянию (и когда лампу переключили не из Aisana).
- PENDING (owner): 0.60.0 (T30.8) Голосом «включи свет в <комната>» (только отмеченные); «открой замок/ворота» спрашивает «да?»; неверный токен → понятная ошибка на кнопке.

## 0.61.0 (M31)

SUPERSEDED by 0.81.0

Обнови и ПК, и APK на телефоне.

- PENDING (owner): 0.61.0 (T31.2) Интеграции → Почта → свой ящик → «Проверить подключение» → пять шагов (адрес, соединение, шифрование, вход, «Входящие») с временем и «Подключение работает. Непрочитанных: N».
- PENDING (owner): 0.61.0 (T31.2) Задай неверный пароль → «Проверить подключение» → ошибка на шаге «Вход», причина и что сделать (Gmail, Яндекс, Mail.ru, iCloud — «нужен пароль приложения»); затем верни верный → снова работает. В `%APPDATA%\Aisana\logs\aisana.log` пароля нет.
- PENDING (owner): 0.61.0 (T31.2) Сервер `imap.example.invalid` → ошибка на шаге «Адрес сервера»; порт 143 → ошибка на «Шифровании» или «не ответил вовремя». Пришли архитектору текст ошибки своего ящика, если он не работает.
- PENDING (owner): 0.61.0 (T31.3) О программе → «Сохранить отчёт о проблеме», когда включится микрофон — скажи «открой калькулятор» → на рабочем столе `aisana-report-….zip`; внутри нет `dpapi:`, паролей, твоей почты, сказанной фразы; ничего не открылось.
- PENDING (owner): 0.61.0 (T31.4) Настройки → «Сохранить копию…» → файл `.decka` в выбранном месте.
- PENDING (owner): 0.61.0 (T31.4) Переименуй кнопку → «Восстановить из копии…» → список изменений → «Применить» → имя вернулось, пароли почты и OBS на месте, в `%APPDATA%\Aisana\backups` лежит `before-restore-….decka`.
- PENDING (owner): 0.61.0 (T31.4) Восстанови копию на другом ПК (или другом пользователе Windows) → список «введите заново» совпадает с тем, что было с паролями; кнопки, режимы и гиды на месте.
- PENDING (owner): 0.61.0 (T31.4b) О программе → «Пройти настройку заново» → 3 шага (телефон, голос, готово), «Пропустить» на каждом; на шаге «Голос» пометка «Рекомендуется» по твоему железу и размер у выбранной модели.
- PENDING (owner): 0.61.0 (T31.5) Закрой и открой окно из трея несколько раз → меню появляется без долгой белой паузы; в `aisana.log` строки `settings window: first frame N ms` (на этом ПК около 800 мс).
- PENDING (owner): 0.61.0 (T31.7b) Телефон альбомно → сетка на весь экран с полями около 8 px; свайп показывает имя страницы на 1 с; кнопки из каталога подписаны по-русски, свои подписи не изменились.
- PENDING (owner): 0.61.0 (T31.7b) Поверни телефон в книжную ориентацию (при альбомной раскладке) → сетка 4 × 7, порядок кнопок тот же, плитки не налезают друг на друга.
- PENDING (owner): 0.61.0 (T31.3b) Тема AMOLED → фон чёрный, у виджетов тёмная подложка и тонкая рамка; точка записи и шеврон не касаются края.
- PENDING (owner): 0.61.0 (T31.8b) Удерживай кнопку с подтверждением → кольцо идёт по краю всей плитки около 0,6 с; отпустил раньше — действие не выполнилось.
- PENDING (owner): 0.61.0 (T31.8b) Меню телефона: у всех строк значки (не пустые квадраты); тост убирается свайпом и ничего не открывает; заставка показывает часы и дату, трек — только пока музыка играет.
- PENDING (owner): 0.61.0 (T31.5b) «Заметки» → новая заметка: сверху карточка с кратким, решениями, задачами и вопросами, «Показать полный текст» раскрывает расшифровку, в шапке дата и «N мин». У заметки, записанной раньше этой сборки, длительности в шапке нет — строка «дата · N мин» остаётся в карточке.
- PENDING (owner): 0.61.0 (T31.R) Светлая тема окна, акцент по умолчанию → выделения и кнопки фиолетовые, не синие; свой акцент в «Вид» применяется как раньше.
- PENDING (owner): 0.61.0 (T31.R) Добавь кнопку из каталога на русском, поставь на телефоне английский → подпись английская; переименуй кнопку → на любом языке твоя подпись.
- PENDING (owner): 0.61.0 (T31.R) Виджет таймера 1×1 на телефоне, 25 мин и 90 мин → цифры не касаются кольца и читаются.
- PENDING (owner): 0.61.0 (T31.R) «Вид» → «Тема» в узком и широком окне, альбомная и книжная ориентация → превью занимает всю ширину карточки (книжное — по центру), ничего не обрезано.

## M32 — 0.70.0 (T32.R)

SUPERSEDED by 0.81.0

«Aisana» (не замерена и не запускалась с моделью, см. BLOCKERS T32.1):
- PENDING (owner): Настройки → Голос → «Слово-пробуждение» включить → идёт «Скачивается N %» (около 38 МБ), потом «Проверить „Aisana“» доступна; на значке в трее красная точка; в диспетчере задач второй процесс aisana-agent — записать его память (цель ≤ 80 МБ) и ЦП в тишине и под музыку (цель ≤ 3 % одного ядра).
- PENDING (owner): «Проверить „Aisana“» → сказать «Aisana» → «Сработало», запрос не начинается. 10 раз подряд по «Aisana» / «Эй, Aisana» / «Aisana» → открывается голос; записать, сколько раз из 10.
- PENDING (owner): 30 мин с музыкой и обычной речью без слова «Aisana» → записать число ложных срабатываний (цель ≤ 1 в час). Повторить на «Низкой» и «Высокой» чувствительности.
- PENDING (owner): начать заметку и открыть игру на весь экран → «Пауза», значок микрофона Windows гаснет; после — снова слушает. Выключить переключатель → точка и второй процесс исчезают.

Календарь:
- PENDING (owner): Интеграции → Календарь: вставить свою ссылку ICS (Google: «Секретный адрес в формате iCal») → показана только маска, события за 7 дней, время совпадает с календарём (повторяющиеся и перенесённые — тоже).
- PENDING (owner): виджет «Ближайшие события» 1×1, 2×1, 2×2 на телефоне; «Подключиться» открывает встречу на ПК.
- PENDING (owner): голосом «что у меня сегодня», «что у меня завтра», «когда следующая встреча»; за 5 мин до встречи строка на острове (не поверх полноэкранной программы).

Мини-панель:
- PENDING (owner): левый клик по значку → панель над треем, активное окно не меняется (курсор в редакторе остаётся); клик мимо, Esc и повторный клик по значку закрывают; правый клик — меню. Проверить на масштабе 125–150 % и на втором мониторе.
- PENDING (owner): плеер, громкость, микрофон, избранное («Заблокировать» и «Выключить» просят второе нажатие), «Открыть настройки»; через минуту после закрытия в диспетчере задач память панели освободилась.
- PENDING (owner): Настройки → «Избранные действия мини-панели»: выбрать 6, седьмое не выбирается; панель показывает их в этом порядке.

Несколько ПК и кнопки (телефон, APK 0.70.0):
- PENDING (owner): обновить приложение → прежнее сопряжение осталось. Меню → ПК → «Добавить ПК», сопрячь второй → в списке два; переключение без кода; после перезапуска открыт последний выбранный.
- PENDING (owner): выключить Aisana на текущем ПК → через ~8 с карточка предлагает «Переключиться на …»; «Отключить» забывает только текущий ПК.
- PENDING (owner): значки и подписи кнопок на телефоне (значок 40 % высоты, подпись 13) читаются на твоей сетке.

## 0.70.1 (T32.F, T32.G, T32.H)

SUPERSEDED by 0.81.0

Сделай → должно быть:
1. PENDING (owner): обнови приложение на телефоне до 0.70.1, нажми микрофон, скажи «открой калькулятор» → калькулятор открылся на ПК, в пузыре на телефоне ответ.
2. PENDING (owner): выключи на ПК голосовое управление, на телефоне нажми клавишу «Голос» на сетке (плавающую кнопку тоже выключи) → пузырь «На ПК выключено голосовое управление»; выключи Wi-Fi телефона и повтори → «Нет связи с ПК».
3. PENDING (owner): в Блокноте, Word, поле ввода Chrome и Telegram Desktop выдели фразу и скажи «переведи выделенный текст на английский» → текст заменён и «Готово»; если не заменён — сообщение «результат в буфере» или «проверить не смог», но не «Готово».
4. PENDING (owner): выдели обычный текст страницы в Chrome и попроси перевод → перевод в буфере, «Скопировано: вставь Ctrl+V».
5. PENDING (owner): скажи «что ест память», затем «закрой хром» (можно невнятно) → вопрос «Закрыть …?»; без «да» ничего не закрывается.
6. PENDING (owner): после голосового запроса «Выход» в трее → через 10 с в диспетчере задач нет aisana-agent, llama-server, whisper-server; то же после «Снять задачу» у aisana-agent (через 2 с нет помощников).
7. PENDING (owner): играет музыка, остров полосой и развёрнутым → ЦП всех процессов Aisana заметно ниже, чем в 0.70.0 (замер исполнителя: полоса ≈ 7 %, compact и expanded ≈ 12–13 % одного ядра; в диспетчере задач это делится на число ядер).
8. PENDING (owner): «Кнопки» с телефоном в книжной ориентации → плитки внутри 7 рядов, пунктир совпадает с плитками, перетаскивание ставит туда, где подсветка; если раскладка не влезает — предупреждение; у кнопок есть подписи (проверь «EC» у глобуса).
9. PENDING (owner): «Aisana» включена: 10 раз подряд «Aisana» → не меньше 8 срабатываний; 30 минут музыки без этого слова → не больше 1 ложного; запиши ЦП и память второго процесса.

## 0.71.0 (T33.2, T33.R; голоса Windows)

SUPERSEDED by 0.81.0

Сделай → должно быть:
1. PENDING (owner): Настройки → Голос → «Отвечать голосом» включить, спросить «какая погода» → ответ читается: числа и градусы словами, без «звёздочек» и адресов.
2. PENDING (owner): выдели абзац со ссылкой, списком и эмодзи, скажи «прочитай вслух» → вместо адреса «ссылка», эмодзи и разметка не читаются, между строками паузы.
3. PENDING (owner): выдели «Свободно 43 ГБ из 512 ГБ, встреча 28.11.2026 в 14:30» → читается словами и грамотно; запиши, где ударения или падежи режут слух.
4. PENDING (owner): под английским интерфейсом «прочитай вслух» русский текст → читает русский голос.
5. PENDING (owner): Настройки → Голос → «Скорость речи» на 1.30 и 0.80 → темп заметно меняется; «Reset (1.05)» возвращает обычный; после перезапуска значение сохраняется.
6. PENDING (owner): «говори быстрее» несколько раз → ответ с новым значением, на 130 % «Быстрее не говорю»; «говори медленнее» → обратно.
7. PENDING (owner): «смени голос» → если в Windows один голос языка, «нет другого голоса»; если два и больше — следующий ответ другим голосом.
8. PENDING (owner): во время чтения длинного текста скажи «стоп» или нажми клавишу голоса → чтение обрывается сразу; музыка на время чтения тише.
9. PENDING (owner): послушай записи `.tmp\voices\windows-ru-1…3.wav` и `windows-en-1…3.wav` → решить, нужен ли нейросетевой голос (BLOCKERS T33.1: нужен выбор по espeak-ng).

## 0.71.1 (M34)

SUPERSEDED by 0.81.0

Сделай → должно быть:
1. PENDING (owner): включи «Aisana», помолчи 2 минуты, скажи «Aisana» 10 раз с паузами по 5 с, на гарнитуре MCHOSE → сколько раз сработало из 10 (запиши); в Настройки → Голос под переключателем «Слушает…» или «…микрофон передаёт тишину», не «Не запущено».
2. PENDING (owner): выключи гарнитуру на минуту и включи снова → в настройках «Не запущено: …», не позже чем через минуту после включения снова «Слушает», «Aisana» срабатывает.
3. PENDING (owner): выдели длинный абзац, «прочитай вслух», во время чтения скажи «стоп»; то же с «хватит» и «Aisana» → чтение обрывается за ≈ 1 с; на острове «Остановить: «стоп» или Esc». Повтори с выключенной «Aisana» (файлы скачаны).
4. PENDING (owner): «Отвечать голосом», спроси «что в календаре», во время ответа нажми Esc → ответ обрывается.
5. PENDING (owner): чтение вслух на колонках без наушников, длинный текст без слов «стоп»/«хватит» → не обрывается само.
6. PENDING (owner): выдели фразу в Блокноте, «переведи на английский» → текст заменён; если нет — на острове перевод и «Скопировано — вставь Ctrl+V», Ctrl+V вставляет перевод. То же в Word, Chrome (поле ввода) и Telegram. Пришли строки `transform` из `%LOCALAPPDATA%\Aisana\logs\voice.log` (в них нет текста).
7. PENDING (owner): выдели текст на обычной веб-странице, переведи длинный абзац → карточка до 6 строк, прокручивается, висит ≈ 20 с.
8. PENDING (owner): музыка играет, остров полосой, compact и раскрытый; Диспетчер задач → ЦП Aisana вместе с WebView2 заметно ниже, чем в 0.71.0; орб в compact двигается реже, но без рывков, которые раздражают.
9. PENDING (owner): «смени голос» с одним голосом Windows → «…один голос. Добавить: Параметры → Время и язык → Речь».
10. PENDING (owner): окно настроек в светлой теме → угол содержимого у боковой панели прямой.

## 0.71.2 (M35)

SUPERSEDED by 0.81.0

Первый черновик проверен владельцем 2026-11-29: установка, APK, тишина на гарнитуре, «Проверить голос», чтение вслух, остров, запрос разрешения из VS Code — пройдены. Найденное исправлено (T35.9, T35.10, T35.2c). Ниже — проверки нового черновика.

Сделай → должно быть:
1. PENDING (owner): поставь новый черновик установщиком поверх прежнего и новый APK на телефон (номер версии тот же, поэтому само не обновится) → настройки, кнопки и телефон на месте.
2. PENDING (owner): включи в колонках музыку, нажми микрофон на телефоне один раз, скажи команду и замолчи → через 1–2 с телефон сам перестаёт слушать и выполняет; до 30 с запись не тянется.
3. PENDING (owner): нажми микрофон, скажи команду и сразу нажми ещё раз → запись отправляется, «ПК занят» не появляется. Держи кнопку и говори без долгих пауз → отпускание отправляет.
4. PENDING (owner): «сверни все окна» и «покажи рабочий стол» → показывается рабочий стол, без вопросов о блокировке и сне.
5. PENDING (owner): «прочитай вслух на колонках» (текст выделен) → читает; ни заметка, ни спящий режим не предлагаются.
6. PENDING (owner): «какая погода на завтра» → прогноз на завтра; «включи режим игры» (такого режима нет) → «Нет режима «игры»» по-русски.
7. PENDING (owner): «заблокируй компьютер» → Aisana спрашивает подтверждение (ответь «нет»); «начни заметку» и «стоп заметка» → записывает и останавливает.
8. PENDING (owner): окно настроек → «Назад» не прижат к верху; «Вид» в книжной ориентации — четыре темы в ряд, превью целиком; «Действия» — поиск и строки в одну линию; «Голос» — пустые разделы в один ряд.
9. PENDING (owner): перезагрузи ПК и сразу задай с телефона свободный вопрос («расскажи, что ты умеешь») → сначала «Загружаю модель…» (это нормально, ждать до пары минут), потом ответ.
10. PENDING (owner): если стоит RivaTuner: в нём добавь программу `msedgewebview2.exe` и поставь ей «Application detection level: None» (чтобы он не рисовал поверх окон Aisana) → за день окно и остров не пропадают.

## 0.72.0 (M33, M36)

SUPERSEDED by 0.81.0

Сначала поставь черновик на ПК и новый APK на телефон.

Сделай → должно быть:
1. PENDING (owner): спроси «который час», потом «какое сегодня число» → сразу время и дата с днём недели, без «Думаю…».
2. PENDING (owner): открой несколько окон и скажи «сверни всё» → виден рабочий стол.
3. PENDING (owner): на телефоне зажми кнопку микрофона, скажи полфразы, помолчи 3 секунды, договори и отпусти → выполнена вся фраза, запись не оборвалась на паузе.
4. PENDING (owner): Настройки → Голос → «Голос ответа»: выбери русский голос, нажми «Скачать» → идут проценты, затем нажми «Послушать» → новый живой голос здоровается.
5. PENDING (owner): включи «Отвечать голосом», спроси с ПК «который час» → отвечает новым голосом сразу, без долгой паузы; выдели длинный текст, «прочитай вслух», во время чтения скажи «стоп» → замолкает.
6. PENDING (owner): послушай записи в папке `.tmp\tts\samples` репозитория (по три на каждый голос) → речь разборчива; напиши, какие голоса звучат плохо.
7. PENDING (owner): скажи «как отключить спящий режим» и «не блокируй экран» → ПК не засыпает и не блокируется, вопроса об этом нет.
8. PENDING (owner): скажи пять обычных своих команд (музыка, громкость, открыть программу, напоминание, список покупок) → каждая выполнена с первого раза; что не вышло — напиши точную фразу.

## 0.73.0 (M37)

SUPERSEDED by 0.81.0

Сначала поставь черновик на ПК и новый APK на телефон. Пункты 1 и 3 — только там, где Aisana или голос ставятся впервые.

Сделай → должно быть:
1. PENDING (owner): поставь Aisana на ПК, где её ещё не было → в окне первого запуска кнопки «Пропустить» и «Дальше» видны сразу и ничем не закрыты, есть ссылка на страницу с приложением для телефона.
2. PENDING (owner): Настройки → «Телефон» → «Подключить телефон» и наведи камеру настоящего телефона на квадратный код → код виден целиком, телефон подключается, в окне «Подключено».
3. PENDING (owner): Настройки → «Голос» → скачай голос, на середине нажми «Приостановить», потом включи снова → видно «Осталось около … мин», скачивание продолжается с того же места; когда кончится, сразу спроси «сколько планет в Солнечной системе» → ответ, а не «Что-то пошло не так».
4. PENDING (owner): «О программе» → «Сообщить о проблеме» → раскрой aisana.log и voice.log: своего имени пользователя Windows и своих фраз там нет; «Сохранить отчёт о проблеме» → архив появился на рабочем столе.
5. PENDING (owner): задай голосовой вопрос и сразу, пока Aisana «загружает модель», нажми на значок в трее → «Выход» → значок пропадает за несколько секунд; в «Диспетчере задач» нет llama-server и whisper-server.
6. PENDING (owner): на телефоне открой меню, настройки и экран сопряжения → кнопки нажимаются с первого раза, нижние пункты не прячутся за краем экрана.
7. PENDING (owner): переключи язык на казахский, потом на немецкий, пролистай окно на ПК и меню на телефоне → нет английских строк, подписи не обрезаны и не вылезают.

## 0.74.0 (M38)

SUPERSEDED by 0.81.0

Сначала поставь черновик на ПК и новый APK на телефон.

Сделай → должно быть:
1. PENDING (owner): на компьютере, где Aisana ещё нет (или в виртуальной машине), в PowerShell в папке с установщиком запусти `.\Decka-Setup-0.74.0.exe /S` → окна установщика не появляются, через минуту в меню «Пуск» есть Aisana, она открывается, и язык её окна — язык Windows.
2. PENDING (owner): включи музыку или ролик в браузере и скажи «перемотай на 30 секунд», потом «отмотай на минуту назад» → песня прыгает вперёд, потом назад; если плеер не умеет — Aisana так и говорит.
3. PENDING (owner): открой Блокнот, напечатай букву и по очереди скажи «разверни окно», «сверни окно», снова открой его и скажи «закрой окно» → окно разворачивается, сворачивается, а при закрытии Блокнот сам спрашивает про сохранение или закрывается.
4. PENDING (owner): скажи «выключи микрофон», потом «включи микрофон» → в параметрах звука Windows микрофон выключается и включается, Aisana отвечает, что с ним сейчас.
5. PENDING (owner): скажи «что ты умеешь» → открываются настройки на списке «Что можно сказать»; потом выдели длинный текст, скажи «прочитай вслух» и во время чтения «хватит читать» → чтение замолкает.
6. PENDING (owner): скажи десять своих обычных команд своими словами, как придётся («а сделай-ка потише», «глянь, что там по погоде») → выполняются с первого раза; что не получилось или сделалось не то — запиши точную фразу.
7. PENDING (owner): на ПК, где голос ещё не скачан, начни скачивание, на середине нажми «Приостановить» → на кнопке написано «Продолжить (осталось … ГБ)», и после нажатия скачивание идёт дальше с того же места.
8. PENDING (owner): Настройки → «Телефон» → под строкой USB написано, подключён ли телефон кабелем; «Подключить телефон» → длинной ссылки под квадратным кодом не видно, пока не нажмёшь «Показать ссылку». На телефоне в маленьком виджете «Сейчас играет» название песни не наезжает на заголовок.

## T38.F — исправления 0.74.0 (каждая проверка меньше минуты)

SUPERSEDED by 0.81.0

Сначала поставь новый черновик 0.74.0 на ПК.

Сделай → должно быть:
1. PENDING (owner): скажи «открой Spotify», потом «открой ватсап» → программы открываются; «открой фотошоп» (если его нет) → «Не нашёл программу фотошоп».
2. PENDING (owner): выдели абзац на странице в браузере и в Telegram, скажи «прочитай выделенный текст» → читается именно выделенное, а то, что было скопировано раньше, вставляется как прежде.
3. PENDING (owner): включи песню с текстом, скажи «скрой текст песни», потом «покажи текст песни» → в острове происходит то же, что от кнопки «Текст»: слова пропадают и возвращаются, плеер остаётся.

## 0.75.0 (M43; каждая проверка меньше минуты)

SUPERSEDED by 0.81.0

Сначала поставь черновик 0.75.0 на ПК. На телефоне — приложение из пересобранного черновика 0.74.0.

Сделай → должно быть:
1. PENDING (owner): скажи «Aisana, открой блокнот и сделай громче» → открывается Блокнот, и после этого звук становится громче.
2. PENDING (owner): закрой Spotify и скажи «включи музыку в Спотифай» → Spotify открывается и музыка начинает играть.
3. PENDING (owner): скажи «включи Bohemian Rhapsody в Спотифай» → в Spotify открывается поиск и играет первый трек из него; если не заиграл — Aisana говорит «Открыл поиск».
4. PENDING (owner): скажи «включи на ютубе lofi» → в браузере открывается поиск YouTube и сам включается первый ролик.
5. PENDING (owner): скажи «Aisana, который час», дождись ответа и без слова «Aisana» скажи «сделай потише» → выполняется; пока Aisana ждёт, в острове убывает тонкая полоска. После следующего ответа скажи «спасибо» → остров сразу закрывается.
6. PENDING (owner): нажми Ctrl+Alt+Space и сразу говори «открой калькулятор» → слышен короткий мягкий сигнал из двух нот, команда понята. Выключи «Звук при запуске» в настройках голоса → сигнала нет.
7. PENDING (owner): включи песню с текстом, скажи «Aisana, покажи текст песни» → остров открывается со словами и не сворачивается; скажи «Aisana, убери» → остров становится тонкой полоской; наведи мышь → слова снова видны.
8. PENDING (owner): подключи телефон (приложение 0.74.0) к ПК 0.75.0 и открой меню на телефоне → внизу видны обе версии, надписи «Обновите приложение телефона» нет.

## 0.76.0 (M44 и хвосты 0.75.0; черновик с APK; каждая проверка меньше минуты)

SUPERSEDED by 0.81.0

Сделай → должно быть:
1. PENDING (owner): подключи телефон со старым приложением (0.74 или 0.75) к ПК 0.76.0 → на телефоне надпись «Обновите приложение телефона»; обнови → на телефоне 0.76.0, надписи больше нет.
2. PENDING (owner): в окне Aisana открой кнопку в редакторе → под «Действие» есть «Ещё жесты»; выбери «Двойное нажатие» → «Калькулятор». На телефоне нажми кнопку дважды быстро → открывается Калькулятор; один раз → её обычное действие; в углу кнопки маленькая точка.
3. PENDING (owner): у той же кнопки выбери «Удержание» → «Блокнот». На телефоне держи кнопку полсекунды → телефон слегка вздрагивает, вокруг бежит круг, открывается Блокнот.
4. PENDING (owner): на телефоне открой меню → «Батарея телефона» → видно совет включить защиту батареи для твоей марки телефона, без ссылок на чужие сайты.
5. PENDING (owner): скажи «Aisana, открой блокнот и сделай громче», потом «сделай из этого кнопку» → в острове вопрос «Добавить кнопку …?»; скажи «да» → на странице телефона новая кнопка; нажми её → открывается Блокнот и звук становится громче.
6. PENDING (owner): скажи нарочно невнятно «Aisana, откро спотифа» → Aisana спрашивает «Открыть Spotify?»; скажи «да» → Spotify открывается. Ещё раз, но ответь «нет» → Aisana просит сказать иначе.
7. PENDING (owner): скажи «Aisana, не включай ничего на ютубе» → ничего не открывается, Aisana отвечает «Хорошо, не буду».
8. PENDING (owner): включи музыку, скажи «Aisana, который час», дослушай ответ и молчи → во время ожидания музыка не становится тише; скажи без «Aisana» «следующий трек» → музыка тише, только пока ты говоришь, трек переключается.

## 0.77.0 (лицо «Кольцо» и тренировка голоса; черновик с APK; каждая проверка меньше минуты)

SUPERSEDED by 0.81.0

Сделай → должно быть:
1. PENDING (owner): подключи телефон с приложением 0.76.0 к ПК 0.77.0 → на телефоне надпись «Обновите приложение телефона»; обнови → на телефоне 0.77.0, надписи больше нет.
2. PENDING (owner): посмотри на остров ПК, мини-панель и значок в трее, ничего не говоря → везде спокойное кольцо. Скажи «Aisana, который час» → кольцо слушает (дышит под твой голос), потом думает, потом говорит ответ, в конце коротко радуется; значок в трее меняется вместе с ним.
3. PENDING (owner): повтори то же, глядя на телефон (экран голоса) → лицо на телефоне делает то же, что на ПК, в то же время; под лицом подпись по-русски.
4. PENDING (owner): на экране голоса телефона, пока Aisana слушает, коснись лица → запись останавливается.
5. PENDING (owner): скажи нарочно невнятно «Aisana, откро спотифа» → лицо на ПК и телефоне меняется на «Переспрашиваю», виден вопрос «Открыть Spotify?». Выключи микрофон в Aisana → лицо показывает «Микрофон выключен»; включи обратно.
6. PENDING (owner): оставь телефон без касаний до заставки → во весь экран чёрный фон и спящее лицо, **без** надписи «Спит»; коснись → снова кнопки.
7. PENDING (owner): в настройках телефона поставь ночь так, чтобы сейчас было ночное время → телефон гаснет до спящего лица; коснись → кнопки на 30 секунд. Верни время ночи обратно.
8. PENDING (owner): в окне Aisana «Голос» → «Научить Aisana вашему голосу» → прочитай 3–4 фразы, нажми «Завершить» → видно «Aisana учится вашему голосу…» с кольцом, потом итог «понимает N из M фраз (было K)» и что записи удалены.

## 0.78.0 (виджет «Помощник», выключатель, свечение лица, лицо на светлом фоне; черновик с APK; каждая проверка меньше минуты)

SUPERSEDED by 0.81.0

Сделай → должно быть:
1. PENDING (owner): подключи телефон с приложением 0.77.0 к ПК 0.78.0 → на телефоне надпись «Обновите приложение телефона»; обнови → на телефоне 0.78.0, надписи больше нет.
2. PENDING (owner): в окне Aisana открой редактор страницы, добавь из каталога виджет «Помощник» → он встаёт размером 3×2 (в книжной ориентации — 2×3). Попробуй добавить второй на ту же страницу → не даёт.
3. PENDING (owner): коснись виджета на телефоне и скажи «Aisana, который час» → лицо на виджете слушает, думает, отвечает, под ним видна фраза и ответ.
4. PENDING (owner): скажи «Aisana, выключи компьютер» → на виджете кнопки «Да» и «Нет»; нажми «Нет» → ничего не выключается.
5. PENDING (owner): в настройках панели выключи «Голосовой помощник» → на телефоне нет кнопки голоса и виджета «Помощник»; дождись заставки → на ней нет лица. Остров на ПК и «Aisana» голосом на ПК работают как раньше. Включи обратно → кнопка и виджет вернулись.
6. PENDING (owner): в настройках «Свечение лица» выбери «Мягко», потом «Выкл.» → на превью и на экране голоса телефона свечение слабее, потом его нет, кольцо видно.
7. PENDING (owner): включи светлую тему Windows → лицо на острове и в мини-панели тёмное, хорошо видно на светлом, без размытого свечения; верни тему.

## 0.80.0 (новые команды Windows и «Недавно»; каждая проверка меньше минуты)

SUPERSEDED by 0.81.0

Сделай → должно быть:
1. PENDING (owner): скажи «Айсана, выключи блютуз» → блютуз в Windows выключился. Скажи «Айсана, включи блютуз» → включился.
2. PENDING (owner): скажи «Айсана, выключи вайфай», потом «включи вайфай» (лучше на ПК с проводом) → вайфай выключается и включается.
3. PENDING (owner): включи музыку или видео в браузере, скажи «Айсана, тише в Chrome» → тише стал только браузер, общая громкость не изменилась.
4. PENDING (owner): скажи «Айсана, к какому вайфаю я подключён» → в ответе название твоей сети.
5. PENDING (owner): скажи «Айсана, список аудиоустройств» → названы твои колонки и наушники. Скажи «переключи вывод звука» → открылись настройки звука Windows.
6. PENDING (owner): в «Голос» нажми «Это была команда…» у непонятой фразы → появляется список команд; выбери нужную → фраза пропадает из списка, и в следующий раз она срабатывает.

### 0.80.0 — новое имя Aisana (T48.R3; сначала поставь черновик на ПК поверх 0.79.0 и новый APK на телефон)

Сделай → должно быть:
1. PENDING (owner): после установки посмотри на рабочий стол и в меню «Пуск» → один ярлык Aisana, второго (Decka) нет; кнопки и телефон на месте.
2. PENDING (owner): открой Aisana, нажми «Поговорить» → кольцо слушает (голубое, реагирует на голос), скажи «громче» → звук громче.
3. PENDING (owner): выключи голос, нажми «Поговорить» → голос включается и кольцо слушает.
4. PENDING (owner): скажи «Айсана» → появляется остров и слушает. Скажи «Алиса» или «Аиса» → ничего не происходит.
5. PENDING (owner): нажми Ctrl+Alt+Space и молчи → остров «Ничего не услышал» с кнопкой «Повторить»; нажми её → кольцо снова слушает.
6. PENDING (owner): открой окно с текстом и вызови остров (масштаб Windows 125 % или 150 %) → текст под островом не просвечивает, кольцо целое, не обрезано.
7. PENDING (owner): открой мини-панель из трея и нажми на кольцо → пока кольцо слушает, надпись «Скажи «Aisana»» серая, не красная.
8. PENDING (owner): на телефоне → значок и подпись приложения — Aisana; оставь телефон без дела до заставки → кольцо в виде месяца.

## 0.90.0 (новый вид окна и новый установщик; черновик без APK; каждая проверка меньше минуты)

Сначала: удали ярлык Aisana с рабочего стола, скачай `Aisana-Setup-0.90.0.exe` из черновика и запусти поверх своей Aisana.

Сделай → должно быть:
1. + (владелец 2026-12-14): в окне установщика нажми «Обновить» → кольцо заполняется до 100, потом «Готово»; нажми «Запустить» → открывается Aisana в новом виде. Ярлык на рабочем столе не появился.
2. + (владелец 2026-12-14): «Настройки» → «Вид окна» → «Стиль окна»: выбери по очереди «Луна», «Графит», «Классика» → окно сразу меняет вид, текст везде читается.
3. + (владелец 2026-12-14): там же переключи оформление на светлое, потом на тёмное (в каждом из трёх стилей хотя бы раз) → ничего не сливается с фоном, кнопки и переключатели видны.
4. + (владелец 2026-12-14): открой «Главная» → приветствие с твоим именем, строки «Сейчас» ровные, ничего не обрезано.
5. + (владелец 2026-12-14): скажи «Айсана, какая погода» → сверху появляется остров в новом виде: кольцо, потом ответ; остров в том же стиле, что и окно.
6. + (владелец 2026-12-14): нажми на значок Aisana у часов → панель открывается в новом виде, в стиле окна; кольцо и кнопки на месте.
7. + (владелец 2026-12-14): открой «Команды», набери в поиске «громк» → остаются только команды про громкость, найденное слово подсвечено; очисти поиск → снова все группы.
8. + (владелец 2026-12-14): «Голос» → языки речи: у скачанного языка нажми «Удалить распознавание» и подтверди → язык помечен как не скачанный, место освободилось; скачай его снова → снова работает.

## M63, T63.1 «Покажи один раз», сторона ПК (проверять в сборке 0.92.0 или в dev; каждая меньше минуты)

Сделай → должно быть:
1. «Настройки» → «Ещё» → «Действия» → кнопка «Показать», открой Блокнот и Калькулятор, поставь их рядом, нажми «Запомнить» → список: «Открыть …» две строки и «Разложить окна: 2».
2. Впиши название «проба», нажми «Сохранить» → на телефоне появилась кнопка «Проба». Закрой Блокнот и Калькулятор, нажми её → обе программы открылись и встали на прежние места.
3. Скажи «Айсана, смотри», открой программу, скажи «Айсана, запомни как работа» → открылось окно Aisana с карточкой шагов.
4. Скажи «Айсана, смотри», потом «Айсана, отмена» → остров говорит, что запись отменена, кнопка не появилась.

Известно: программы из Microsoft Store (новый Блокнот, Калькулятор) не проверены вживую — если после нажатия кнопки такая программа не открылась, это отдельная доработка.


## 0.93.0 (только ПК, без нового APK; поставь черновик поверх 0.92.0; каждая проверка меньше минуты)

Первые четыре — голос Aisana (T68.2), следующие четыре — вопросы и опасные команды (M67).

Черновик пересобран 2026-12-18 (T68.3). Два окна и два голоса давала тестовая копия AisanaTest, оставшаяся в автозагрузке: она остановлена и убрана оттуда. После установки нового черновика проверь ещё: скажи «Айсана» один раз → окно «Слушаю…» одно; задай вопрос → отвечает один голос.

Сделай → должно быть:
1. «Голос» → «Голос ответа» → у строки Aisana нажми «Скачать», дождись конца → вместо «Скачать» появились «Послушать» и «Удалить»; если раньше стояли голоса Piper — сверху вопрос «Новый голос Aisana», и ответы не меняются, пока не нажмёшь «Переключить».
2. Выбери Aisana, нажми «Послушать» → женский голос говорит по-русски. Смени тембр на F2 и нажми ещё раз → голос другой.
3. Спроси «Айсана, который час» (озвучивание ответов включено) → отвечает тем же голосом, примерно через секунду.
4. Скачай «Heart — только английский», выбери его → английский ответ звучит другим голосом, русский — по-прежнему Aisana.
5. Скажи «Айсана, закрой Chrome» (Chrome открыт) → на острове вопрос «Закрыть Google Chrome?». Не отвечай 6 секунд → вопрос пропал, Chrome остался открытым.
6. Скажи «Айсана, почему небо голубое?» → Aisana отвечает голосом, ни громкость, ни окна, ни программы не меняются.
7. Поставь громкость 40, скажи «Айсана, не делай тише» → громкость осталась 40.
8. Включи казахский в «Язык речи» и скажи казахскую команду, например «Айсана, дыбысты елу пайыз» → ответ звучит голосом Raya (не русским и не голосом Windows).
## 0.93.1 — ответ не обрывается — пройдено на 0.94.0 (владелец 2026-12-19)
1. Скажи «Айсана, который час?» → она отвечает время целиком, последнее слово не обрезано. Повтори по-английски: «Aisana, what time is it?» → ответ по-английски целиком.
2. Задай длинный вопрос, например «Айсана, почему небо голубое?» → ответ звучит до конца, в журнале голоса `voice.log` нет строки «voice model: HTTP 400».