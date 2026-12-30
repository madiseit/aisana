//! T75.8: one table of everything said with a time in Russian and English - reminders, alarms, timers, the shutdown
//! after a while and schedules - and what the rules answer to each. `model` is a phrase the rules leave to the model.

use super::matcher::{Match, Table};
use crate::assistant::Local;
use crate::automations::said::{read, Read, When};

/// What the rules answer, said short.
fn answer_at(table: &Table, phrase: &str, hour: u32) -> String {
    // 2026-11-24, a Tuesday.
    let now = Local::new(2026, 11, 24, hour, 0).unwrap();
    match read(phrase) {
        Read::Schedule(said) => {
            if let When::Time { at, days } = &said.when {
                let steps: Vec<String> = said.steps.iter().map(|s| format!("{s:?}")).collect();
                return format!("schedule {} x{} {}", at.as_deref().unwrap_or("?"), days.len(), steps.join(" + "));
            }
        }
        Read::Reminder | Read::No => {}
        other => return format!("{other:?}"),
    }
    match table.matches_at(phrase, &now) {
        Match::Hit(i) => {
            let s = |k: &str| i.args.get(k).and_then(|v| v.as_str()).map(String::from);
            let n = |k: &str| i.args.get(k).and_then(serde_json::Value::as_u64);
            match i.tool.as_str() {
                "remind" => {
                    let text = s("text").unwrap_or_default();
                    // T78.12: a day and no hour waits for "at what time?".
                    if i.args.get("askTime").is_some() {
                        let on = [s("day"), s("at"), s("part")].into_iter().flatten().collect::<Vec<_>>().join(" ");
                        return format!("when? {on} «{text}»");
                    }
                    // T76.3: a bare 5 or 6 on a named day or in a series waits for "morning or evening?".
                    if i.args.get("half").is_some() {
                        let day = s("day").map(|d| format!("{d} ")).unwrap_or_default();
                        let on = s("at").unwrap_or_else(|| format!("{}{day}{}", s("repeat").map(|r| format!("{r} ")).unwrap_or_default(), s("time").unwrap_or_default()));
                        return format!("ask {on} «{text}»");
                    }
                    // T77.3: a date the keeper refuses is said to be too far, whatever it was asked for.
                    if let Some(at) = s("at").and_then(|at| Local::parse_iso(&at)) {
                        if crate::assistant::resolve(&crate::assistant::When::At(at), &now) == Err(crate::assistant::TOO_FAR) {
                            return format!("too far «{text}»");
                        }
                    }
                    if let Some(at) = s("at") {
                        return format!("remind {at} «{text}»");
                    }
                    match (n("inMinutes"), s("repeat")) {
                        (Some(m), _) => format!("remind +{m} «{text}»"),
                        (_, Some(r)) => format!("remind {r} {}{} «{text}»", s("day").map(|d| format!("{d} ")).unwrap_or_default(), s("time").unwrap_or_default()),
                        _ => format!("remind {} {} «{text}»", s("day").unwrap_or_default(), s("time").unwrap_or_default()),
                    }
                }
                "alarm" => match s("at").and_then(|at| super::extra::clock(&at)) {
                    Some((h, m)) => format!("alarm {h:02}:{m:02}"),
                    None => format!("alarm {}", serde_json::Value::Object(i.args.clone())),
                },
                tool => format!("{tool} {}", serde_json::Value::Object(i.args.clone())),
            }
        }
        Match::None => "model".into(),
        other => format!("{other:?}"),
    }
}

const RU: &[(&str, &str)] = &[
    // T75.8 p. 1: the part of the day in front of the hour.
    ("напомни завтра вечером в 7 позвонить маме", "remind tomorrow 19:00 «позвонить маме»"),
    ("напомни в пятницу вечером в 8 забрать посылку", "remind fri 20:00 «забрать посылку»"),
    ("напомни завтра днём в 3 позвонить", "remind tomorrow 15:00 «позвонить»"),
    ("напомни сегодня вечером в 9 позвонить", "remind today 21:00 «позвонить»"),
    ("напомни сегодня вечером в 9:30 позвонить", "remind today 21:30 «позвонить»"),
    ("напомни вечером в 9 часов позвонить", "remind today 21:00 «позвонить»"),
    ("напомни завтра вечером в 9 часов позвонить", "remind tomorrow 21:00 «позвонить»"),
    ("напомни вечером в пятницу в 8 забрать посылку", "remind fri 20:00 «забрать посылку»"),
    ("напомни завтра утром в 7 позвонить", "remind tomorrow 07:00 «позвонить»"),
    ("напомни вечером позвонить маме в 7", "remind today 19:00 «позвонить маме»"),
    ("напомни завтра вечером позвонить", "when? tomorrow вечера «позвонить»"),
    ("напомни поздравить с днём рождения в 9", "remind today 21:00 «поздравить с днём рождения»"),
    // T75.8 p. 2: the night.
    ("напомни ночью в 3 проверить", "remind tomorrow 03:00 «проверить»"),
    ("напомни в 3 ночи проверить", "remind tomorrow 03:00 «проверить»"),
    ("напомни ночью в 6 проверить", "remind tomorrow 06:00 «проверить»"),
    ("напомни в 7 ночи проверить", "remind today 19:00 «проверить»"),
    ("напомни в 11 ночи проверить", "remind today 23:00 «проверить»"),
    ("напомни ночью в 9 проверить", "remind today 21:00 «проверить»"),
    ("напомни в 12 ночи спать", "remind tomorrow 00:00 «спать»"),
    ("каждую ночь в 6 открой калькулятор", r#"schedule 06:00 x7 Open("калькулятор")"#),
    ("каждую ночь в 3 открой калькулятор", r#"schedule 03:00 x7 Open("калькулятор")"#),
    ("каждую ночь в 7 открой калькулятор", r#"schedule 19:00 x7 Open("калькулятор")"#),
    ("каждую ночь в 11 открой калькулятор", r#"schedule 23:00 x7 Open("калькулятор")"#),
    ("каждый день в 6 ночи открой калькулятор", r#"schedule 06:00 x7 Open("калькулятор")"#),
    ("каждый день ночью в 9 открой калькулятор", r#"schedule 21:00 x7 Open("калькулятор")"#),
    ("каждый день вечером в 9 открой калькулятор", r#"schedule 21:00 x7 Open("калькулятор")"#),
    ("каждый день в 9 вечера открой калькулятор", r#"schedule 21:00 x7 Open("калькулятор")"#),
    // T75.8 p. 3: a number that is no time.
    ("напомни завтра зайти в 2 магазина", "model"),
    ("напомни в субботу съездить в 3 банка", "model"),
    ("напомни зайти в 2 магазина", "model"),
    ("напомни завтра в 2 раза больше воды выпить", "model"),
    ("напомни в пятницу в 9 отчёт", "model"),
    ("напомни в 9 позвонить маме", "remind today 21:00 «позвонить маме»"),
    ("напомни позвонить в 9", "remind today 21:00 «позвонить»"),
    ("напомни в 9 завтра позвонить", "remind tomorrow 09:00 «позвонить»"),
    ("напомни завтра в 9 пожалуйста", "remind tomorrow 09:00 «пожалуйста»"),
    ("напомни позвонить завтра в 9 пожалуйста", "remind tomorrow 09:00 «позвонить пожалуйста»"),
    ("напомни завтра в 9 про встречу", "remind tomorrow 09:00 «про встречу»"),
    ("напомни завтра в 9 позвони маме", "remind tomorrow 09:00 «позвони маме»"),
    ("напомни мне в 5 яблок", "model"),
    // T75.8 p. 4 and T75.9 p. 2: a bare hour of 1..4 is the day's, 5..12 is as said.
    ("напомни завтра в 3 позвонить", "remind tomorrow 15:00 «позвонить»"),
    ("напомни в 3 позвонить", "remind today 15:00 «позвонить»"),
    ("напомни в 3 часа позвонить", "remind today 15:00 «позвонить»"),
    ("напомни в три позвонить", "remind today 15:00 «позвонить»"),
    ("напомни в 6 позвонить", "remind today 18:00 «позвонить»"),
    ("напомни в 7 позвонить", "remind today 19:00 «позвонить»"),
    ("напомни в 12 позвонить", "remind tomorrow 12:00 «позвонить»"),
    ("напомни в 3:00 позвонить", "remind today 15:00 «позвонить»"),
    ("напомни в 03:00 позвонить", "remind tomorrow 03:00 «позвонить»"),
    ("напомни в 3 утра позвонить", "remind tomorrow 03:00 «позвонить»"),
    ("напомни в 3 ночи позвонить", "remind tomorrow 03:00 «позвонить»"),
    ("напомни в 3 часа 30 минут позвонить", "remind today 15:30 «позвонить»"),
    ("напомни каждый день в 3 пить воду", "remind daily 15:00 «пить воду»"),
    ("разбуди меня в 6", "alarm 06:00"),
    ("будильник на 3", "alarm 03:00"),
    ("каждый день в 3 открой калькулятор", r#"schedule 03:00 x7 Open("калькулятор")"#),
    // T75.8 p. 6: quieter and louder are not "play".
    ("каждый вечер в 11 поставь музыку потише", r#"schedule 23:00 x7 Other("поставь музыку потише")"#),
    ("каждый вечер в 11 поставь музыку тише", r#"schedule 23:00 x7 Other("поставь музыку тише")"#),
    ("каждый день в 9 включи музыку погромче", r#"schedule 09:00 x7 Other("включи музыку погромче")"#),
    ("каждый день в 9 включи музыку громче", r#"schedule 09:00 x7 Other("включи музыку громче")"#),
    ("каждый день в 9 поставь музыку", "schedule 09:00 x7 Music"),
    ("каждый день в 9 включи музыку и поставь громкость 20", "schedule 09:00 x7 Music + Volume(20)"),
    ("каждый вечер в 11 выключи музыку", r#"schedule 23:00 x7 Other("выключи музыку")"#),
    // What was said before (T75.6, T75.7 and earlier).
    ("напомни мне в 2215 сделать дюзен", "remind today 22:15 «сделать дюзен»"),
    ("напомни в 22.14 сделать дизайн", "remind today 22:14 «сделать дизайн»"),
    ("напомни мне в 22:14 сделать дизайн", "remind today 22:14 «сделать дизайн»"),
    ("напомни сделать дизайн в 22,14", "remind today 22:14 «сделать дизайн»"),
    ("в 22 14 напомни сделать дизайн", "remind today 22:14 «сделать дизайн»"),
    ("напомни мне в 10 вечера позвонить маме", "remind today 22:00 «позвонить маме»"),
    ("напомни мне в десять вечера позвонить маме", "remind today 22:00 «позвонить маме»"),
    ("напомни в 7 утра выпить воду", "remind tomorrow 07:00 «выпить воду»"),
    ("напомни завтра в 9 утра про встречу", "remind tomorrow 09:00 «про встречу»"),
    ("напомни в пятницу в 15:30 забрать посылку", "remind fri 15:30 «забрать посылку»"),
    ("напомни мне через 5 минут проверить чайник", "remind +5 «проверить чайник»"),
    ("напомни через два часа выключить духовку", "remind +120 «выключить духовку»"),
    ("напомни через час позвонить", "remind +60 «позвонить»"),
    ("напомни завтра в девять позвонить", "remind tomorrow 09:00 «позвонить»"),
    ("напомни ноль часов пять минут лечь спать", "remind tomorrow 00:05 «лечь спать»"),
    ("напомни в десять часов вечера выключить свет", "remind today 22:00 «выключить свет»"),
    ("напомни каждый день в 9 утра выпить воду", "remind daily 09:00 «выпить воду»"),
    ("напомни мне по будням в 8:30 вставать", "remind weekdays 08:30 «вставать»"),
    ("напомни по рабочим дням в 18.00 закрывать задачи", "remind weekdays 18:00 «закрывать задачи»"),
    ("напомни каждый понедельник в 10 вечера выносить мусор", "remind weekly mon 22:00 «выносить мусор»"),
    ("напомни каждую пятницу в 18:00 подводить итоги", "remind weekly fri 18:00 «подводить итоги»"),
    ("напомни в 7:15 ежедневно делать зарядку", "remind daily 07:15 «делать зарядку»"),
    ("напомни каждый день пить воду", "model"),
    ("напомни мне купить хлеб", "model"),
    ("напомни мне в 2215", "model"),
    ("напомни в 25:99 сделать", "model"),
    ("поставь будильник на 7:30", "alarm 07:30"),
    ("разбуди меня в 7 30", "alarm 07:30"),
    ("заведи таймер на 10 минут", "model"),
    ("выключи компьютер через 30 минут", r#"system {"minutes":30,"op":"shutdown_in"}"#),
    ("выключи компьютер через час", r#"system {"minutes":60,"op":"shutdown_in"}"#),
    ("выключи компьютер через полчаса", r#"system {"minutes":30,"op":"shutdown_in"}"#),
    ("Таймер выключения на 30 минут.", r#"system {"minutes":30,"op":"shutdown_in"}"#),
    ("каждый день ноль часов пять минут открой калькулятор", r#"schedule 00:05 x7 Open("калькулятор")"#),
    ("каждый день двенадцать часов ночи и пять минут открой калькулятор", r#"schedule 00:05 x7 Open("калькулятор")"#),
    ("каждый день в двадцать два тридцать открой калькулятор", r#"schedule 22:30 x7 Open("калькулятор")"#),
    ("каждый день в девять часов пятнадцать минут утра открой калькулятор", r#"schedule 09:15 x7 Open("калькулятор")"#),
    ("каждый день девять вечера открой калькулятор", r#"schedule 21:00 x7 Open("калькулятор")"#),
    ("каждый день в полночь открой калькулятор", r#"schedule 00:00 x7 Open("калькулятор")"#),
    ("каждый день в полдень открой калькулятор", r#"schedule 12:00 x7 Open("калькулятор")"#),
    ("каждый вечер в 12 открой калькулятор", r#"schedule 00:00 x7 Open("калькулятор")"#),
    ("каждое утро в 9 открой почту и скажи погоду", r#"schedule 09:00 x7 Open("почту") + Weather"#),
    ("по будням в 8:30 открой календарь, поставь громкость 30 и расскажи сводку", r#"schedule 08:30 x5 Open("календарь") + Volume(30) + Brief"#),
    ("по понедельникам и пятницам в 7 вечера включи режим работа", r#"schedule 19:00 x2 Mode("работа")"#),
    ("каждый вечер в 11 выключи компьютер", r#"schedule 23:00 x7 Other("выключи компьютер")"#),
];

const EN: &[(&str, &str)] = &[
    // T75.8 p. 1.
    ("remind me tomorrow evening at 7 to call mom", "remind tomorrow 19:00 «call mom»"),
    ("remind me tonight at 9 to call mom", "remind today 21:00 «call mom»"),
    ("remind me to call mom at 9 tonight", "remind today 21:00 «call mom»"),
    ("remind me tomorrow morning at 7 to run", "remind tomorrow 07:00 «run»"),
    ("remind me tomorrow afternoon at 3 to call", "remind tomorrow 15:00 «call»"),
    ("remind me on friday evening at 8 to pick up the parcel", "remind fri 20:00 «pick up the parcel»"),
    ("remind me in the evening at 7 to call mom", "remind today 19:00 «call mom»"),
    ("remind me this evening at 7:30 to call mom", "remind today 19:30 «call mom»"),
    ("remind me to plan movie night at 8 tomorrow", "remind tomorrow 08:00 «plan movie night»"),
    // T75.8 p. 3 and 4.
    ("remind me tomorrow to look at 2 shops", "model"),
    ("remind me tomorrow at 3 to call", "remind tomorrow 15:00 «call»"),
    ("remind me tomorrow at 9 call mom", "remind tomorrow 09:00 «call mom»"),
    ("remind me tomorrow at 3 am to call", "remind tomorrow 03:00 «call»"),
    ("remind me tomorrow at 3:00 to call", "remind tomorrow 03:00 «call»"),
    ("wake me at 6", "alarm 06:00"),
    // T75.8 p. 2 and 6.
    ("every night at 6 open the calculator", r#"schedule 18:00 x7 Open("calculator")"#),
    ("every night at 12 open the calculator", r#"schedule 00:00 x7 Open("calculator")"#),
    ("every evening at 11 turn down the music", r#"schedule 23:00 x7 Other("turn down the music")"#),
    ("every day at 9 turn up the music", r#"schedule 09:00 x7 Other("turn up the music")"#),
    ("every day at 9 play the music louder", r#"schedule 09:00 x7 Other("play the music louder")"#),
    ("every day at 9 play quieter music, lower", r#"schedule 09:00 x7 Other("play quieter music lower")"#),
    ("every day at 9 play the music", "schedule 09:00 x7 Music"),
    // What was said before.
    ("remind me to call mom at 10 pm", "remind today 22:00 «call mom»"),
    ("remind me at 9:30 to send the report", "remind today 21:30 «send the report»"),
    ("remind me in half an hour to stretch", "remind +30 «stretch»"),
    ("remind me to stand up in 45 minutes", "remind +45 «stand up»"),
    ("remind me to call mom at 9", "model"),
    ("remind me every day at 7 am to take pills", "remind daily 07:00 «take pills»"),
    ("remind me on weekdays at 8:30 to stretch", "remind weekdays 08:30 «stretch»"),
    ("remind me every Monday at 9:15 to plan the week", "remind weekly mon 09:15 «plan the week»"),
    ("set an alarm for 7 30", "alarm 07:30"),
    ("wake me at 7 30", "alarm 07:30"),
    ("set a timer for 15 minutes", r#"timer {"minutes":15}"#),
    ("shut down in 30 minutes", r#"system {"minutes":30,"op":"shutdown_in"}"#),
    ("Shut down the pc in 30 minutes!", r#"system {"minutes":30,"op":"shutdown_in"}"#),
    ("Schedule a shutdown in 30 minutes.", r#"system {"minutes":30,"op":"shutdown_in"}"#),
    ("every evening at 9 open the calculator", r#"schedule 21:00 x7 Open("calculator")"#),
    ("every day at nine thirty open the calculator", r#"schedule 09:30 x7 Open("calculator")"#),
    ("every morning at 9 open mail and tell me the weather", r#"schedule 09:00 x7 Open("mail") + Weather"#),
    ("every evening at 11 turn off the music", r#"schedule 23:00 x7 Other("turn off the music")"#),
];

#[test]
fn t758_the_table_of_the_times() {
    let mut wrong = Vec::new();
    for (lang, rows) in [("ru", RU), ("en", EN)] {
        let table = Table::parse(super::host::table_text(lang)).unwrap();
        for (phrase, expected) in rows {
            let got = answer_at(&table, phrase, 12);
            if got != *expected {
                wrong.push(format!("{phrase} => {got}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// T75.9: the reviewer's phrases and the examples of the task, each with the time of "now" (2026-11-24, a Tuesday).
const PARTS: &[(u32, &str, &str, &str)] = &[
    (12, "ru", "напиши в телеграме Асету: до встречи", r#"type_text {"text":"в телеграме асету до встречи"}"#),
    (12, "ru", "каждую ночь в 6 открой телеграм", r#"schedule 06:00 x7 Open("телеграм")"#),
    (12, "ru", "каждый день напомни принять 2 таблетки в 9 и открой телеграм", r#"schedule 09:00 x7 Remind("принять 2 таблетки") + Open("телеграм")"#),
    (12, "ru", "напомни завтра в 9 позвонить", "remind tomorrow 09:00 «позвонить»"),
    (12, "ru", "напомни в пятницу купить билеты в 1 ряд", "model"),
    (12, "ru", "напомни в субботу съездить в 3 банка и забрать карту", "model"),
    (12, "ru", "напомни в 7", "model"),
    (12, "ru", "напомни через 20 минут выключить чайник", "remind +20 «выключить чайник»"),
    (12, "ru", "напомни в 22 15 позвонить", "remind today 22:15 «позвонить»"),
    (12, "ru", "напомни в 2215 позвонить", "remind today 22:15 «позвонить»"),
    (12, "ru", "напомни в 10 вечера позвонить", "remind today 22:00 «позвонить»"),
    (12, "ru", "напомни в час дня позвонить", "remind today 13:00 «позвонить»"),
    (12, "ru", "напомни завтра утром в 9 позвонить", "remind tomorrow 09:00 «позвонить»"),
    (12, "ru", "разбуди меня в 7", "alarm 07:00"),
    (12, "ru", "разбуди меня завтра в 7 утра", "model"),
    (12, "ru", "поставь будильник на 7", "alarm 07:00"),
    (12, "ru", "поставь таймер на 5 минут", r#"timer {"minutes":5}"#),
    (12, "ru", "поставь таймер на час", "model"),
    (12, "ru", "выключи компьютер в 11", "model"),
    (12, "ru", "напомни на 5 минут раньше выйти", "model"),
    (12, "en", "remind me tomorrow at 9 to call mom", "remind tomorrow 09:00 «call mom»"),
    (12, "en", "remind me at 9 to call mom", "model"),
    (12, "en", "remind me tomorrow to buy a 5 pack", "when? tomorrow «buy a 5 pack»"),
    (12, "en", "set a timer for 5 minutes", r#"timer {"minutes":5}"#),
    (12, "ru", "напечатаю позже", "model"),
    (12, "ru", "печатай", "model"),
    (12, "ru", "напечатаю отчёт завтра", "model"),
    (12, "ru", "на печатай привет", "model"),
    (12, "ru", "не печатай привет", "model"),
    (12, "ru", "открой телеграм, выключи музыку", r#"open_app {"name":"телеграм выключи музыку"}"#),
    (12, "ru", "если придёт Асет, открой телеграм", "model"),
    (12, "ru", "не открывай телеграм, открой спотифай", "model"),
    (12, "ru", "открой телеграм, пожалуйста", r#"open_app {"name":"телеграм"}"#),
    (12, "ru", "включи музыку, а то скучно", "model"),
    (12, "ru", "найди в гугле как открыть банку, выключить свет", "model"),
    (12, "ru", "переведи на английский привет, открой дверь", "model"),
    (12, "ru", "запиши заметку купить хлеб, выключи звук", "model"),
    (12, "ru", "скажи, открой телеграм", "model"),
    (12, "ru", "открой блокнот и напечатай привет, выключи звук", r#"open_app {"name":"блокнот и напечатай привет выключи звук"}"#),
    (12, "ru", "открой хром, напиши письмо Асету", r#"open_app {"name":"хром напиши письмо асету"}"#),
    (12, "ru", "открой спотифай, напечатаю позже", r#"open_app {"name":"спотифай напечатаю позже"}"#),
    (12, "ru", "громче, громче", "model"),
    (12, "en", "open telegram, turn off the music", r#"open_app {"name":"telegram turn off the music"}"#),
    (12, "en", "if she comes, open telegram", "model"),
    (12, "en", "search for how to open a jar, close the door", r#"web_search {"query":"how to open a jar close the door","site":"web"}"#),
    (12, "ru", "расскажи почему каждый человек спит", "Unclear"),
    (12, "ru", "напомни вечером в 9 позвонить", "remind today 21:00 «позвонить»"),
    (12, "ru", "напомни сегодня в 9 вечера позвонить", "remind today 21:00 «позвонить»"),
    (12, "ru", "напомни сегодня вечером в 9 часов позвонить", "remind today 21:00 «позвонить»"),
    (12, "en", "remind me today at 9 pm to call mom", "remind today 21:00 «call mom»"),
    (12, "ru", "каждый день вечером в 9 открой телеграм", r#"schedule 21:00 x7 Open("телеграм")"#),
    (12, "ru", "по пятницам вечером в 8 открой телеграм", r#"schedule 20:00 x1 Open("телеграм")"#),
    (12, "ru", "открой папку отчеты 2024", r#"open_app {"name":"папку отчеты 2024"}"#),
    (12, "ru", "открой файл договор 12", r#"open_app {"name":"файл договор 12"}"#),
    (12, "ru", "открой хром и напиши письмо Асету", r#"open_app {"name":"хром и напиши письмо асету"}"#),
    (12, "ru", "найди в интернете рецепт борща, открой телеграм", r#"web_search {"query":"рецепт борща открой телеграм","site":"web"}"#),
    (12, "ru", "найди в интернете рецепт борща и открой телеграм", r#"web_search {"query":"рецепт борща и открой телеграм","site":"web"}"#),
    (16, "ru", "напомни сегодня в 3 позвонить", "remind today 15:00 «позвонить»"),
    (12, "ru", "напомни ночью в 12 позвонить", "remind tomorrow 00:00 «позвонить»"),
    (12, "ru", "напомни завтра ночью в 12 позвонить", "remind thu 00:00 «позвонить»"),
    (12, "ru", "напомни сегодня ночью в 12 позвонить", "remind tomorrow 00:00 «позвонить»"),
    (22, "ru", "напомни сегодня ночью в 2 проверить сервер", "remind tomorrow 02:00 «проверить сервер»"),
    (22, "ru", "напомни ночью в 2 проверить сервер", "remind tomorrow 02:00 «проверить сервер»"),
    (12, "ru", "напомни в 6 утра позвонить", "remind tomorrow 06:00 «позвонить»"),
    (12, "ru", "напомни завтра в 6 утра позвонить", "remind tomorrow 06:00 «позвонить»"),
    (12, "ru", "напомни завтра утром в 6 позвонить", "remind tomorrow 06:00 «позвонить»"),
    (12, "ru", "напомни завтра с утра в 6 выпить таблетку", "remind tomorrow 06:00 «выпить таблетку»"),
    (12, "ru", "напомни завтра с утра в 9 выпить таблетку", "remind tomorrow 09:00 «выпить таблетку»"),
    (12, "ru", "напомни завтра рано утром в 5 выехать", "remind tomorrow 05:00 «выехать»"),
    (12, "ru", "напомни завтра с утра пораньше в 6 выехать", "remind tomorrow 06:00 «выехать»"),
    (12, "ru", "напомни завтра утром выпить таблетку в 6", "remind tomorrow 06:00 «выпить таблетку»"),
    (12, "ru", "напомни мне пожалуйста завтра утром выпить таблетку в 6", "remind tomorrow 06:00 «выпить таблетку»"),
    (12, "ru", "напомни выпить таблетку завтра утром в 6", "remind tomorrow 06:00 «выпить таблетку»"),
    (12, "ru", "напомни маме завтра утром позвонить в 6", "remind tomorrow 06:00 «маме позвонить»"),
    (12, "ru", "напомни завтра в 6 встать", "remind tomorrow 06:00 «встать»"),
    (12, "ru", "напомни завтра в 5 30 выехать в аэропорт", "remind tomorrow 05:30 «выехать в аэропорт»"),
    (12, "ru", "напомни завтра в 5:30 выехать в аэропорт", "remind tomorrow 05:30 «выехать в аэропорт»"),
    (12, "ru", "напомни завтра в 5 часов утра выехать", "remind tomorrow 05:00 «выехать»"),
    (12, "ru", "напомни завтра утром часов в 6 выехать", "remind tomorrow 06:00 «выехать»"),
    (12, "ru", "напомни завтра днём в 12 позвонить", "remind tomorrow 12:00 «позвонить»"),
    (12, "ru", "напомни днём в 12 позвонить", "remind tomorrow 12:00 «позвонить»"),
    (12, "ru", "напомни днём в 11 позвонить", "remind tomorrow 11:00 «позвонить»"),
    (12, "ru", "напомни в 11 дня позвонить", "remind tomorrow 11:00 «позвонить»"),
    (12, "ru", "напомни в 12 дня позвонить", "remind tomorrow 12:00 «позвонить»"),
    (12, "ru", "напомни вечером в 12 позвонить", "remind tomorrow 00:00 «позвонить»"),
    (12, "ru", "напомни завтра вечером в 12 позвонить", "remind thu 00:00 «позвонить»"),
    (12, "ru", "напомни в пятницу вечером в 12 позвонить", "remind sat 00:00 «позвонить»"),
    (12, "ru", "напомни завтра в 12 ночи позвонить", "remind thu 00:00 «позвонить»"),
    (12, "ru", "напомни завтра в полночь позвонить", "remind thu 00:00 «позвонить»"),
    (12, "ru", "напомни завтра утром в 12 позвонить", "remind tomorrow 12:00 «позвонить»"),
    (12, "ru", "напомни вечером в 19 позвонить", "remind today 19:00 «позвонить»"),
    (12, "ru", "напомни вечером в 19:30 позвонить", "remind today 19:30 «позвонить»"),
    (12, "ru", "напомни вечером в 5 позвонить", "remind today 17:00 «позвонить»"),
    (12, "ru", "напомни завтра после обеда в 3 позвонить", "remind tomorrow 15:00 «позвонить»"),
    (12, "ru", "напомни завтра к 3 подготовить отчёт", "remind tomorrow 15:00 «подготовить отчёт»"),
    (12, "ru", "напомни завтра в 9 с мамой созвониться", "model"),
    (12, "ru", "напомни завтра в 9 утра зайти в 2 магазина", "remind tomorrow 09:00 «зайти в 2 магазина»"),
    (12, "ru", "напомни завтра зайти в 2 магазина в 10", "remind tomorrow 10:00 «зайти в 2 магазина»"),
    (12, "ru", "напомни вечером купить молоко", "model"),
    (12, "ru", "напомни вечером в 7 купить 2 молока", "remind today 19:00 «купить 2 молока»"),
    (12, "ru", "напомни завтра вечером принять 2 таблетки в 9", "remind tomorrow 21:00 «принять 2 таблетки»"),
    (12, "ru", "напомни каждый день утром в 6 пить воду", "remind daily 06:00 «пить воду»"),
    (12, "ru", "напомни каждый день в 6 делать зарядку", "remind daily 06:00 «делать зарядку»"),
    (12, "ru", "напомни каждое утро в 6 делать зарядку", "remind daily 06:00 «делать зарядку»"),
    (12, "ru", "напомни каждый вечер в 9 пить таблетки", "remind daily 21:00 «пить таблетки»"),
    (12, "ru", "напомни каждый понедельник в 5 сдать отчёт", "ask weekly mon 05:00 «сдать отчёт»"),
    (12, "ru", "будильник на 6", "alarm 06:00"),
    (12, "ru", "поставь будильник на 6 вечера", "alarm 18:00"),
    (12, "ru", "разбуди меня завтра утром в 6", "model"),
    (12, "ru", "разбуди меня вечером в 7", "model"),
    (12, "ru", "разбуди меня в 5 30", "alarm 05:30"),
    (12, "ru", "поставь таймер на 3 минуты", "model"),
    (12, "ru", "таймер на час", "model"),
    (12, "ru", "выключи компьютер вечером в 11", "model"),
    (12, "ru", "выключи компьютер через 2 часа", r#"system {"minutes":120,"op":"shutdown_in"}"#),
    (12, "ru", "каждый день утром в 6 открой калькулятор", r#"schedule 06:00 x7 Open("калькулятор")"#),
    (12, "ru", "завтра вечером в 9 открой калькулятор", "model"),
    (12, "ru", "каждый вечер в 6 открой калькулятор", r#"schedule 18:00 x7 Open("калькулятор")"#),
    (12, "ru", "каждый день днём в 3 открой калькулятор", r#"schedule 15:00 x7 Open("калькулятор")"#),
    (12, "ru", "каждый день вечером в 12 открой калькулятор", r#"schedule 00:00 x7 Open("калькулятор")"#),
    (12, "en", "remind me tonight at 6 to call mom", "remind today 18:00 «call mom»"),
    (12, "en", "remind me tonight at 6:30 to call mom", "remind today 18:30 «call mom»"),
    (12, "en", "remind me at 6 tonight to call mom", "remind today 18:00 «call mom»"),
    (12, "en", "remind me to call mom at 6 tonight", "remind today 18:00 «call mom»"),
    (12, "en", "remind me tonight at 5 to call mom", "remind today 17:00 «call mom»"),
    (12, "en", "remind me tonight at 7 to call mom", "remind today 19:00 «call mom»"),
    (12, "en", "remind me tonight at 12 to call mom", "remind tomorrow 00:00 «call mom»"),
    (12, "en", "remind me tonight at 2 to call mom", "remind tomorrow 02:00 «call mom»"),
    (12, "en", "remind me tomorrow night at 6 to call mom", "remind tomorrow 18:00 «call mom»"),
    (12, "en", "remind me tomorrow night at 8 to call mom", "remind tomorrow 20:00 «call mom»"),
    (12, "en", "remind me at 6 at night to call mom", "remind today 18:00 «call mom»"),
    (12, "en", "remind me tonight to call mom", "model"),
    (12, "en", "remind me tomorrow at 12 to call mom", "remind tomorrow 12:00 «call mom»"),
    (12, "en", "remind me tomorrow at 6 to wake up", "remind tomorrow 06:00 «wake up»"),
    (12, "en", "remind me early tomorrow morning at 6 to run", "remind tomorrow 06:00 «run»"),
    (12, "en", "remind me tomorrow at 6 in the morning to run", "remind tomorrow 06:00 «run»"),
    (12, "en", "remind me tomorrow at 5 people come", "ask tomorrow 05:00 «people come»"),
    (12, "en", "set an alarm for 6", "alarm 06:00"),
    (12, "en", "wake me tonight at 6", "model"),
    (12, "en", "wake me up tomorrow morning at 6", "model"),
    (12, "en", "set a timer for 3 minutes", r#"timer {"minutes":3}"#),
    (12, "en", "every night at 10 open the calculator", r#"schedule 22:00 x7 Open("calculator")"#),
    (12, "ru", "напомни завтра утром позвонить маме в 6", "remind tomorrow 06:00 «позвонить маме»"),
    (12, "ru", "напомни каждый вечер звонить маме в 7", "remind daily 19:00 «звонить маме»"),
    (12, "ru", "напомни завтра в 3 сказать, что вечером встреча", "remind tomorrow 15:00 «сказать, что вечером встреча»"),
    (12, "ru", "напомни завтра в 3 сказать, что утром встреча", "remind tomorrow 15:00 «сказать, что утром встреча»"),
    (12, "ru", "напомни в 5 30 выехать", "remind today 17:30 «выехать»"),
    (12, "ru", "напомни в пятницу ночью в 12 позвонить", "remind sat 00:00 «позвонить»"),
    (12, "ru", "напомни завтра в 6 утра", "model"),
    (12, "ru", "напомни утром завтра в 6", "model"),
    (12, "ru", "завтра в 6 напомни утром выпить таблетку", "remind tomorrow 06:00 «выпить таблетку»"),
    (12, "ru", "напомни с утра позвонить в 3", "remind tomorrow 03:00 «позвонить»"),
    (12, "ru", "напомни рано встать в 4", "remind tomorrow 04:00 «рано встать»"),
    (12, "ru", "напомни завтра рано в 3 выехать", "remind tomorrow 03:00 «рано выехать»"),
    (12, "ru", "напомни сказать что вечером будет дождь в 7", "remind today 19:00 «сказать что вечером будет дождь»"),
    (12, "ru", "напомни что вечером позвонить маме в 7", "remind today 19:00 «позвонить маме»"),
    (12, "ru", "напомни вечером что нужно позвонить в 7", "remind today 19:00 «позвонить»"),
    (12, "ru", "напомни вечером рано лечь спать в 11", "remind today 23:00 «рано лечь спать»"),
    (12, "ru", "напомни вечером зайти в 2 магазина", "model"),
    (12, "ru", "напомни утром позвонить в 12", "remind tomorrow 12:00 «позвонить»"),
    (12, "ru", "напомни в 3:30 позвонить", "remind today 15:30 «позвонить»"),
    (12, "ru", "напомни в 03:30 позвонить", "remind tomorrow 03:30 «позвонить»"),
    (12, "ru", "напомни в 3 30 позвонить", "remind today 15:30 «позвонить»"),
    (12, "ru", "напомни в 4 позвонить", "remind today 16:00 «позвонить»"),
    (12, "ru", "напомни в 5 позвонить", "remind today 17:00 «позвонить»"),
    (12, "ru", "напомни сегодня в 3 ночи позвонить", "remind tomorrow 03:00 «позвонить»"),
    (12, "ru", "напомни сегодня в полночь позвонить", "remind tomorrow 00:00 «позвонить»"),
    (12, "ru", "напомни каждую пятницу вечером в 12 выносить мусор", "remind weekly sat 00:00 «выносить мусор»"),
    (12, "ru", "напомни купить батарейки для часов в 5", "remind today 17:00 «купить батарейки для часов»"),
    (12, "en", "remind me tomorrow night at 12 to call mom", "remind thu 00:00 «call mom»"),
    (12, "en", "remind me tomorrow night at 2 to call mom", "remind thu 02:00 «call mom»"),
    (12, "en", "remind me on friday night at 6 to call mom", "remind fri 18:00 «call mom»"),
    (12, "en", "remind me tonight to call mom at 6", "remind today 18:00 «call mom»"),
    (12, "en", "remind me in the evening to call mom at 7", "remind today 19:00 «call mom»"),
    (12, "en", "remind me tomorrow morning to call mom at 3", "remind tomorrow 03:00 «call mom»"),
    (12, "en", "remind me tomorrow at 3 to say good morning", "remind tomorrow 15:00 «say good morning»"),
    (12, "en", "remind me to join the evening class at 7", "remind today 19:00 «join the evening class»"),
    (12, "en", "remind me at midnight tomorrow to call", "remind thu 00:00 «call»"),
    // Word order (T75.9).
    (12, "ru", "напомни утром завтра в 6 позвонить", "remind tomorrow 06:00 «позвонить»"),
    (12, "ru", "напомни позвонить в 6 завтра вечером", "remind tomorrow 18:00 «позвонить»"),
    (12, "ru", "напомни в 7 завтра вечером забрать посылку", "remind tomorrow 19:00 «забрать посылку»"),
    (12, "ru", "каждый вечер напомни в 7 звонить маме", "remind daily 19:00 «звонить маме»"),
    (12, "ru", "напомни с вечера подготовить сумку и завтра в 6 выйти", "ask tomorrow 06:00 «с вечера подготовить сумку и выйти»"),
    (12, "en", "remind me at 6 tomorrow night to call mom", "remind tomorrow 18:00 «call mom»"),
    (12, "en", "remind me that tonight I call mom at 6", "remind today 18:00 «I call mom»"),
    (12, "en", "remind me at 9 that i am late", "model"),
    (12, "en", "remind me to say that the evening is free at 7", "model"),
    // Items 6-9 of the task: a series with its part of the day, the English night, midnight, "11 дня".
    (12, "ru", "напомни по утрам в 8 пить воду", "remind daily 08:00 «пить воду»"),
    (12, "ru", "напомни по вечерам в 9 пить таблетки", "remind daily 21:00 «пить таблетки»"),
    (12, "ru", "напомни каждую ночь в 6 проветрить", "remind daily 06:00 «проветрить»"),
    (12, "ru", "напомни каждый день по вечерам в 8 гулять", "remind daily 20:00 «гулять»"),
    (12, "ru", "напомни каждое утро в 3 проверить", "remind daily 03:00 «проверить»"),
    (12, "en", "remind me every morning at 6 to run", "remind daily 06:00 «run»"),
    (12, "en", "remind me every evening at 9 to call mom", "remind daily 21:00 «call mom»"),
    (12, "en", "remind me every night at 6 to call mom", "remind daily 18:00 «call mom»"),
    (12, "en", "remind me every night at 12 to sleep", "remind daily 00:00 «sleep»"),
    (12, "en", "remind me tomorrow at 2 at night to call", "remind tomorrow 02:00 «call»"),
    (12, "en", "every night at 5 open the calculator", r#"schedule 17:00 x7 Open("calculator")"#),
    (12, "en", "every night at 2 open the calculator", r#"schedule 02:00 x7 Open("calculator")"#),
    (12, "ru", "по ночам в 6 открой калькулятор", r#"schedule 06:00 x7 Open("калькулятор")"#),
    (12, "ru", "по утрам в 9 открой калькулятор", r#"schedule 09:00 x7 Open("калькулятор")"#),
    (12, "ru", "каждый день в 11 дня открой калькулятор", r#"schedule 11:00 x7 Open("калькулятор")"#),
    (12, "ru", "напомни завтра в 00:00 позвонить", "remind tomorrow 00:00 «позвонить»"),
    (12, "ru", "напомни вечером купить молоко на утро в 6", "remind today 18:00 «купить молоко на утро»"),
    (12, "ru", "напомни поздравить с днём рождения в 3", "remind today 15:00 «поздравить с днём рождения»"),
    (12, "ru", "напомни перед вечером позвонить в 3", "remind today 15:00 «перед вечером позвонить»"),
    (12, "ru", "напомни пожелать доброго утра в 9", "remind today 21:00 «пожелать доброго утра»"),
    // In the morning.
    (8, "ru", "напомни в 9 позвонить маме", "remind today 09:00 «позвонить маме»"),
    (8, "ru", "напомни утром позвонить в 9", "remind today 09:00 «позвонить»"),
    (8, "ru", "напомни в 6 позвонить", "remind today 18:00 «позвонить»"),
    (8, "ru", "напомни в 3 позвонить", "remind today 15:00 «позвонить»"),
    (8, "ru", "напомни вечером позвонить маме в 7", "remind today 19:00 «позвонить маме»"),
    (8, "ru", "напомни каждое утро в 6 делать зарядку", "remind daily 06:00 «делать зарядку»"),
    (8, "ru", "напомни сегодня ночью в 12 позвонить", "remind tomorrow 00:00 «позвонить»"),
    (8, "ru", "напомни в пятницу ночью в 12 позвонить", "remind sat 00:00 «позвонить»"),
    (8, "en", "remind me tonight at 6 to call mom", "remind today 18:00 «call mom»"),
    (8, "en", "remind me tonight at 2 to call mom", "remind tomorrow 02:00 «call mom»"),
    (8, "en", "remind me tomorrow night at 12 to call mom", "remind thu 00:00 «call mom»"),
    // Late in the evening.
    (22, "ru", "напомни в 9 позвонить маме", "remind tomorrow 09:00 «позвонить маме»"),
    (22, "ru", "напомни вечером в 12 позвонить", "remind tomorrow 00:00 «позвонить»"),
    (22, "ru", "напомни сегодня вечером в 12 позвонить", "remind tomorrow 00:00 «позвонить»"),
    (22, "ru", "напомни сегодня ночью в 12 позвонить", "remind tomorrow 00:00 «позвонить»"),
    (22, "ru", "напомни завтра вечером в 12 позвонить", "remind thu 00:00 «позвонить»"),
    (22, "ru", "напомни ночью в 3 проверить", "remind tomorrow 03:00 «проверить»"),
    (22, "ru", "напомни завтра в 6 встать", "remind tomorrow 06:00 «встать»"),
    (22, "en", "remind me tonight at 11 to call mom", "remind today 23:00 «call mom»"),
    (22, "en", "remind me tonight at 12 to call mom", "remind tomorrow 00:00 «call mom»"),
    (22, "en", "remind me tonight at 2 to call mom", "remind tomorrow 02:00 «call mom»"),
    // After midnight the night is still ahead.
    (1, "ru", "напомни сегодня ночью в 2 проверить сервер", "remind today 02:00 «проверить сервер»"),
    (1, "en", "remind me tonight at 2 to call mom", "remind today 02:00 «call mom»"),
];

#[test]
fn t759_the_part_of_the_day_and_the_bare_hour() {
    let mut wrong = Vec::new();
    for (hour, lang, phrase, expected) in PARTS {
        let table = Table::parse(super::host::table_text(lang)).unwrap();
        let got = answer_at(&table, phrase, *hour);
        if got != *expected {
            wrong.push(format!("{hour}h {phrase} => {got}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// T75.10: a bare 5..11 with no day or with "today" is the nearest of its two times; a morning word in the text of the
/// reminder says nothing about the hour.
const NEAREST: &[(u32, &str, &str, &str)] = &[
    (12, "ru", "напомни сегодня в 6 позвонить", "remind today 18:00 «позвонить»"),
    (12, "ru", "напомни в 5 позвонить", "remind today 17:00 «позвонить»"),
    (12, "ru", "напомни в 9 позвонить", "remind today 21:00 «позвонить»"),
    (12, "ru", "напомни сегодня в 6 30 позвонить", "remind today 18:30 «позвонить»"),
    (12, "ru", "напомни сегодня в 6:30 позвонить", "remind today 18:30 «позвонить»"),
    (12, "ru", "напомни сегодня в 6 часов позвонить", "remind today 18:00 «позвонить»"),
    (12, "en", "remind me today at 6 to call mom", "remind today 18:00 «call mom»"),
    (5, "ru", "напомни в 7 позвонить", "remind today 07:00 «позвонить»"),
    (22, "ru", "напомни в 6 позвонить", "remind tomorrow 06:00 «позвонить»"),
    // The reminder tool refuses this one: both times of today have passed.
    (22, "ru", "напомни сегодня в 6 позвонить", "remind today 06:00 «позвонить»"),
    (12, "ru", "напомни завтра в 6 встать", "remind tomorrow 06:00 «встать»"),
    (12, "ru", "напомни утром позвонить в 6", "remind tomorrow 06:00 «позвонить»"),
    // What stays as it is said.
    (12, "ru", "напомни в 06:30 позвонить", "remind tomorrow 06:30 «позвонить»"),
    (12, "ru", "напомни сегодня в 6 утра позвонить", "remind today 06:00 «позвонить»"),
    (12, "ru", "напомни рано встать в 6", "remind tomorrow 06:00 «рано встать»"),
    (12, "ru", "напомни в 6 часов рано встать", "remind tomorrow 06:00 «рано встать»"),
    (12, "ru", "напомни в 12 позвонить", "remind tomorrow 12:00 «позвонить»"),
    (12, "ru", "напомни в пятницу в 6 позвонить", "ask fri 06:00 «позвонить»"),
    (12, "ru", "напомни каждый день в 6 позвонить", "ask daily 06:00 «позвонить»"),
    // A morning word counts after the hour only right behind it or behind the day that follows it.
    (12, "ru", "напомни завтра в 3 сказать, что утром встреча", "remind tomorrow 15:00 «сказать, что утром встреча»"),
    (12, "en", "remind me tomorrow at 3 to say good morning", "remind tomorrow 15:00 «say good morning»"),
    (12, "ru", "напомни в 3 утром позвонить", "remind tomorrow 03:00 «позвонить»"),
    (12, "ru", "напомни в 4 завтра рано утром позвонить", "remind tomorrow 04:00 «позвонить»"),
    (12, "ru", "напомни в 3 рано утром позвонить", "remind tomorrow 03:00 «позвонить»"),
    (12, "ru", "напомни сегодня в 6 сказать, что утром встреча", "remind today 18:00 «сказать, что утром встреча»"),
];

/// T76.3: far days, the question about a bare 5 or 6, "после обеда". 2026-11-24 is a Tuesday.
const FAR: &[(u32, &str, &str, &str)] = &[
    (12, "ru", "напомни послезавтра в 9 позвонить", "remind 2026-11-26T09:00 «позвонить»"),
    (12, "ru", "напомни послезавтра вечером в 7 позвонить", "remind 2026-11-26T19:00 «позвонить»"),
    (12, "ru", "напомни вечером послезавтра в 7 позвонить", "remind 2026-11-26T19:00 «позвонить»"),
    (12, "ru", "напомни послезавтра в 3 позвонить", "remind 2026-11-26T15:00 «позвонить»"),
    (12, "ru", "напомни через 2 дня в 10 позвонить", "remind 2026-11-26T10:00 «позвонить»"),
    (12, "ru", "напомни через два дня в 10 позвонить", "remind 2026-11-26T10:00 «позвонить»"),
    (12, "ru", "напомни через неделю в 9 позвонить", "remind 2026-12-01T09:00 «позвонить»"),
    (12, "ru", "напомни позвонить через неделю в 9 утра", "remind 2026-12-01T09:00 «позвонить»"),
    (12, "ru", "напомни послезавтра вечером в 12 позвонить", "remind 2026-11-27T00:00 «позвонить»"),
    (12, "ru", "напомни через неделю позвонить", "when? 2026-12-01T00:00 «позвонить»"),
    (12, "ru", "напомни послезавтра позвонить", "when? 2026-11-26T00:00 «позвонить»"),
    (12, "ru", "напомни в 9 сказать что отчёт через 2 дня", "remind today 21:00 «сказать что отчёт через 2 дня»"),
    (12, "en", "remind me the day after tomorrow at 9 to call mom", "remind 2026-11-26T09:00 «call mom»"),
    (12, "en", "remind me in 3 days at 9 to call mom", "remind 2026-11-27T09:00 «call mom»"),
    (12, "en", "remind me to call mom in a week at 9", "remind 2026-12-01T09:00 «call mom»"),
    (12, "en", "remind me in a week to call mom", "when? 2026-12-01T00:00 «call mom»"),
    // A bare 5 or 6 on a named day or in a series: one question.
    (12, "ru", "напомни завтра в 6 позвонить", "ask tomorrow 06:00 «позвонить»"),
    (12, "ru", "напомни в пятницу в 5 позвонить", "ask fri 05:00 «позвонить»"),
    (12, "ru", "напомни завтра в 6:00 позвонить", "ask tomorrow 06:00 «позвонить»"),
    (12, "ru", "напомни послезавтра в 6 позвонить", "ask 2026-11-26T06:00 «позвонить»"),
    (12, "en", "remind me tomorrow at 6 to call mom", "ask tomorrow 06:00 «call mom»"),
    (12, "en", "remind me every Monday at 5 to send the report", "ask weekly mon 05:00 «send the report»"),
    // No question: the morning is said by what is to be done, or the clock is written so, or there is no other day.
    (12, "ru", "напомни завтра в 6 проснуться", "remind tomorrow 06:00 «проснуться»"),
    (12, "ru", "напомни каждый понедельник в 6 зарядка", "remind weekly mon 06:00 «зарядка»"),
    (12, "en", "remind me tomorrow at 6 to get up", "remind tomorrow 06:00 «get up»"),
    (12, "ru", "напомни завтра в 06:00 позвонить", "remind tomorrow 06:00 «позвонить»"),
    (12, "ru", "напомни завтра в 7 позвонить", "remind tomorrow 07:00 «позвонить»"),
    (12, "ru", "напомни сегодня в 5 позвонить", "remind today 17:00 «позвонить»"),
    (12, "ru", "напомни в 6 позвонить", "remind today 18:00 «позвонить»"),
    // "после обеда" is the day and no part of the text.
    (12, "ru", "напомни после обеда в 4 позвонить", "remind today 16:00 «позвонить»"),
    (12, "ru", "напомни завтра в 5 после обеда позвонить", "remind tomorrow 17:00 «позвонить»"),
    (12, "ru", "напомни после обеда позвонить", "model"),
    (12, "ru", "напомни в 9 сказать что после обеда встреча", "remind today 21:00 «сказать что после обеда встреча»"),
];

/// T77.3: a series said in the plural with a clock hour, and spans of months and years. 2026-11-24 is a Tuesday.
const SERIES_AND_YEARS: &[(u32, &str, &str, &str)] = &[
    (12, "ru", "напомни по пятницам в 5 позвонить", "ask weekly fri 05:00 «позвонить»"),
    (12, "ru", "напомни позвонить по пятницам в 5", "ask weekly fri 05:00 «позвонить»"),
    (12, "ru", "напомни по будням в 6 позвонить", "ask weekdays 06:00 «позвонить»"),
    (12, "ru", "напомни по понедельникам и средам в 9 позвонить", "remind weekly mon,wed 09:00 «позвонить»"),
    (12, "ru", "напомни по понедельникам и средам в 6 позвонить", "ask weekly mon,wed 06:00 «позвонить»"),
    (12, "ru", "напомни по понедельникам, средам и пятницам в 8 утра выпить таблетку", "remind weekly mon,wed,fri 08:00 «выпить таблетку»"),
    (12, "ru", "напомни каждый понедельник и среду в 9 позвонить", "remind weekly mon,wed 09:00 «позвонить»"),
    (12, "ru", "напомни по понедельникам в 6 зарядка", "remind weekly mon 06:00 «зарядка»"),
    (12, "ru", "напомни по выходным в 10 позвонить", "remind weekly sat,sun 10:00 «позвонить»"),
    (12, "ru", "напомни по субботам в 7 вечера позвонить маме", "remind weekly sat 19:00 «позвонить маме»"),
    (12, "ru", "напомни в 9 сказать что по пятницам выходной", "remind today 21:00 «сказать что по пятницам выходной»"),
    (12, "en", "remind me on Fridays at 5 to call mom", "ask weekly fri 05:00 «call mom»"),
    (12, "en", "remind me on Mondays and Fridays at 9 to send the report", "remind weekly mon,fri 09:00 «send the report»"),
    (12, "en", "remind me on weekends at 10 to call mom", "remind weekly sat,sun 10:00 «call mom»"),
    (12, "ru", "напомни через год в 9 позвонить", "remind 2027-11-24T09:00 «позвонить»"),
    (8, "ru", "напомни через год в 9 позвонить", "remind 2027-11-24T09:00 «позвонить»"),
    (12, "ru", "напомни через месяц в 9 позвонить", "remind 2026-12-24T09:00 «позвонить»"),
    (12, "ru", "напомни через 2 месяца в 6 позвонить", "ask 2027-01-24T06:00 «позвонить»"),
    (12, "ru", "напомни через пару месяцев в 9 позвонить", "remind 2027-01-24T09:00 «позвонить»"),
    (12, "ru", "напомни через полгода в 10 позвонить", "remind 2027-05-24T10:00 «позвонить»"),
    (12, "en", "remind me in a year at 9 to call mom", "remind 2027-11-24T09:00 «call mom»"),
    (12, "en", "remind me to call mom in a month at 9", "remind 2026-12-24T09:00 «call mom»"),
    (12, "ru", "напомни через 2 года в 9 позвонить", "too far «позвонить»"),
    (12, "ru", "напомни через два года позвонить", "too far «позвонить»"),
    (12, "ru", "напомни через пару лет в 9 позвонить", "too far «позвонить»"),
    (12, "ru", "напомни через несколько месяцев в 9 позвонить", "too far «позвонить»"),
    (12, "en", "remind me in 2 years at 9 to call mom", "too far «to call mom»"),
    (12, "ru", "напомни через месяц позвонить", "when? 2026-12-24T00:00 «позвонить»"),
    (12, "ru", "напомни в 9 сказать что отчёт через год", "remind today 21:00 «сказать что отчёт через год»"),
];

#[test]
fn t773_a_series_with_an_hour_and_spans_of_months_and_years() {
    let mut wrong = Vec::new();
    for (hour, lang, phrase, expected) in SERIES_AND_YEARS {
        let table = Table::parse(super::host::table_text(lang)).unwrap();
        let got = answer_at(&table, phrase, *hour);
        if got != *expected {
            wrong.push(format!("{hour}h {phrase} => {got}"));
        }
    }
    println!("rows: {}, wrong: {}", SERIES_AND_YEARS.len(), wrong.len());
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn t763_far_days_the_question_about_five_and_six_and_after_lunch() {
    let mut wrong = Vec::new();
    for (hour, lang, phrase, expected) in FAR {
        let table = Table::parse(super::host::table_text(lang)).unwrap();
        let got = answer_at(&table, phrase, *hour);
        if got != *expected {
            wrong.push(format!("{hour}h {phrase} => {got}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn t7510_a_bare_hour_of_today_is_the_nearest_one() {
    let mut wrong = Vec::new();
    for (hour, lang, phrase, expected) in NEAREST {
        let table = Table::parse(super::host::table_text(lang)).unwrap();
        let got = answer_at(&table, phrase, *hour);
        if got != *expected {
            wrong.push(format!("{hour}h {phrase} => {got}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// T77.3: a series of two days is two weekly reminders and one answer that names both.
#[test]
fn t773_two_days_are_two_weekly_reminders_named_in_one_answer() {
    use crate::assistant::{Assistant, Day, Repeat, When};
    let dir = tempfile::tempdir().unwrap();
    let keeper = Assistant::load(dir.path());
    // 2026-11-24, a Tuesday.
    let now = Local::new(2026, 11, 24, 12, 0).unwrap();
    let when = When::Day { day: Day::parse("mon,wed").unwrap(), hour: 9, minute: 0 };
    let first = keeper.add_reminder_repeat("позвонить", &when, Some(Repeat::Weekly), &now).unwrap();
    assert_eq!(first.at, "2026-11-25T09:00", "the nearer of the two");
    let kept: Vec<String> = keeper.upcoming(5).into_iter().map(|r| r.at).collect();
    assert_eq!(kept, ["2026-11-25T09:00", "2026-11-30T09:00"]);
    let line = super::worded::reminder_set_as(&first, &when, &now, "ru");
    assert!(line.contains("понедельник") && line.contains("сред") && line.ends_with("позвонить"), "{line}");
    assert!(Day::parse("mon,mon").is_none() && Day::parse("mon,").is_none());
}

/// T77.9: a day or a distance of its own wins over "по субботам" after the text; those words stay in the text.
/// 2026-11-24 is a Tuesday, 12:00.
const ONE_OFF_DAY: &[(&str, &str, &str)] = &[
    ("ru", "напомни завтра в 9 спросить про скидки по выходным", "remind tomorrow 09:00 «спросить про скидки по выходным»"),
    ("ru", "напомни завтра в 10 узнать расписание по субботам", "remind tomorrow 10:00 «узнать расписание по субботам»"),
    ("ru", "напомни завтра в 9 узнать про занятия по средам", "remind tomorrow 09:00 «узнать про занятия по средам»"),
    ("ru", "напомни сегодня в 18 написать про встречу по понедельникам", "remind today 18:00 «написать про встречу по понедельникам»"),
    ("ru", "напомни через час спросить про уроки по субботам", "remind +60 «спросить про уроки по субботам»"),
    ("en", "remind me tomorrow at 9 to ask about parking on Sundays", "remind tomorrow 09:00 «ask about parking on Sundays»"),
    ("en", "remind me tomorrow at 9 to check the shop hours on weekends", "remind tomorrow 09:00 «check the shop hours on weekends»"),
    // An hour without a day, the series after the text: as in 0.98.0.
    ("en", "remind me at 9 pm to book the class on Mondays", "remind today 21:00 «book the class on Mondays»"),
    // Before the text, or next to the hour, it is a series as T77.3 made it.
    ("ru", "напомни по пятницам в 18 про отчёт", "remind weekly fri 18:00 «про отчёт»"),
    ("ru", "напомни по субботам в 9 узнать что завтра", "model"),
    ("ru", "напомни позвонить по пятницам в 18", "remind weekly fri 18:00 «позвонить»"),
    ("en", "every Friday remind me at 18:00 to report", "remind weekly fri 18:00 «report»"),
];

#[test]
fn t779_a_day_of_its_own_wins_over_a_series_after_the_text() {
    let mut wrong = Vec::new();
    for (lang, phrase, expected) in ONE_OFF_DAY {
        let table = Table::parse(super::host::table_text(lang)).unwrap();
        let got = answer_at(&table, phrase, 12);
        if got != *expected {
            wrong.push(format!("{phrase} => {got}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The same for the answer of the model: no repeat is forced on it when the phrase names a day of its own.
#[test]
fn t779_the_model_is_not_given_a_series_for_a_one_off_day() {
    let table = Table::parse(super::host::table_text("ru")).unwrap();
    let ctx = super::tools::Context::default();
    let forced = |phrase: &str| {
        let call = super::tools::RawCall { tool: "remind".into(), args: serde_json::json!({ "text": "x", "day": "tomorrow", "time": "09:00" }) };
        super::llm::adjust(call, phrase, &table, &ctx, "ru").args.get("repeat").is_some()
    };
    let mut wrong: Vec<&str> = ONE_OFF_DAY.iter().take(8).map(|(_, p, _)| *p).filter(|p| forced(p)).collect();
    wrong.extend(["напомни в пятницу в 9 отчёт по субботам", "напомни 5 декабря в 9 про отчёт по субботам"].into_iter().filter(|p| forced(p)));
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    for series in ["напомни по пятницам отчёт сдавать к обеду", "напомни мне по субботам поливать цветы в девять утра на даче", "remind me every Monday to plan the week"] {
        assert!(forced(series), "{series}");
    }
}

/// T77.12: where the words stand decides. The phrases of the verdict on draft 3 of 0.98.1: said, and as the model's
/// answer. "model": the rules leave it to the model, which is given the series. 2026-11-24 is a Tuesday, 12:00.
const KEPT_SERIES: &[(&str, &str, &str, &str)] = &[
    ("ru", "напомни собрать вещи на завтра по будням в 21", "model", "weekdays"),
    ("ru", "напоминай собрать вещи на завтра по будням в 21:00", "model", "weekdays"),
    ("ru", "напомни перевести бабушку через дорогу по будням в 8", "remind weekdays 08:00 «перевести бабушку через дорогу»", "weekdays"),
    ("ru", "напомни пить таблетки до 5 декабря по утрам в 8", "remind daily 08:00 «пить таблетки до 5 декабря»", "daily"),
    ("ru", "напомни с 1 декабря по будням в 9 пить витамины", "remind weekdays 09:00 «с 1 декабря пить витамины»", "weekdays"),
    ("ru", "напомни готовить обед на завтра по будням в 20", "model", "weekdays"),
    ("ru", "напомни отправить отчёт за сегодня по будням в 18", "model", "weekdays"),
    ("ru", "напомни записать расходы за сегодня по вечерам в 21", "model", "daily"),
    ("en", "remind me to pack lunch for tomorrow on weekdays at 9 pm", "model", "weekdays"),
    ("en", "remind me to send the report for today on weekdays at 6 pm", "model", "weekdays"),
];

#[test]
fn t7712_a_series_by_the_hour_stays_a_series() {
    let ctx = super::tools::Context::default();
    let mut wrong = Vec::new();
    for (lang, phrase, expected, repeat) in KEPT_SERIES {
        let table = Table::parse(super::host::table_text(lang)).unwrap();
        let got = answer_at(&table, phrase, 12);
        // A lead-in the table does not know ("напоминай") is the model's as well.
        if got != *expected {
            wrong.push(format!("{phrase} => {got}"));
        }
        let call = super::tools::RawCall { tool: "remind".into(), args: serde_json::json!({ "text": "x", "day": "tomorrow", "time": "09:00" }) };
        let made = super::llm::adjust(call, phrase, &table, &ctx, lang).args;
        if made.get("repeat").and_then(|r| r.as_str()) != Some(*repeat) {
            wrong.push(format!("{phrase} => the model's answer: {made}"));
        }
    }
    // Next to the hour a day of its own wins over a series away from it.
    let table = Table::parse(super::host::table_text("ru")).unwrap();
    let got = answer_at(&table, "напомни спросить про парковку по воскресеньям завтра в 9", 12);
    if got != "remind tomorrow 09:00 «спросить про парковку по воскресеньям»" {
        wrong.push(got);
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// T77.12: request × day × series × place of the hour. Compared with 0.98.0 when written: only the rows named below
/// differ, by rule 1 (a day of its own in front of the text) or rule 3 (a day next to the hour, the series away from it).
/// S is the series, H the hour, T the text.
#[test]
fn t7712_every_place_of_the_day_the_series_and_the_hour() {
    let languages: [(&str, &[&str], &str, &str, &str, &str); 2] = [
        ("напомни", &["по будням", "по вечерам"], "в 21", "собрать вещи", "собрать вещи на завтра", "завтра"),
        ("remind me to", &["on weekdays"], "at 9 pm", "pack lunch", "pack lunch for tomorrow", "tomorrow"),
    ];
    let mut wrong = Vec::new();
    for (request, series, hour, plain, with_day, day) in languages {
        for s in series {
            for layout in ["S H T", "H S T", "T S H", "T H S", "H T S", "S T H"] {
                for mode in ["none", "in the text", "after the request", "beside the hour"] {
                    let text = if mode == "in the text" { with_day } else { plain };
                    let h = if mode == "beside the hour" { format!("{day} {hour}") } else { hour.to_string() };
                    let mut words = vec![request.to_string()];
                    if mode == "after the request" {
                        words.push(day.to_string());
                    }
                    words.extend(layout.split(' ').map(|p| match p { "S" => s.to_string(), "H" => h.clone(), _ => text.to_string() }));
                    let phrase = words.join(" ");
                    let one_off = match mode {
                        // Rule 1.
                        "after the request" => true,
                        // Rule 1 or 3; in "T H S" both stand next to the hour: as 0.98.0.
                        "beside the hour" => layout != "T H S",
                        // Rule 3: "на завтра в 21" stands next to the hour.
                        "in the text" => layout == "S T H",
                        _ => false,
                    };
                    if super::timephrase::series_of(&phrase).is_none() != one_off {
                        wrong.push(phrase);
                    }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
/// The check of 0.99.0, p. 1: a time said in a way the rules do not read is the model's, as in 0.98.0, and is not asked
/// about while it sits in the text.
#[test]
fn t7812_a_time_said_otherwise_is_not_asked_about() {
    let said = [
        ("ru", "напомни завтра в полдевятого позвонить"), ("ru", "напомни завтра в половине девятого позвонить"), ("ru", "напомни завтра без пятнадцати девять позвонить"),
        ("ru", "напомни завтра 9.30 созвон"), ("ru", "напомни завтра 9 30 созвон"), ("ru", "напомни завтра девять тридцать созвон"), ("ru", "напомни завтра в 18-30 созвон"),
        ("ru", "напомни завтра на 9 записаться к врачу"), ("ru", "напомни завтра около 9 позвонить"), ("ru", "напомни завтра до 9 позвонить"), ("ru", "напомни завтра с 9 до 10 позвонить"),
        ("ru", "напомни завтра час дня позвонить"), ("ru", "напомни завтра в обед позвонить"), ("ru", "напомни завтра после обеда позвонить"),
        ("en", "remind me tomorrow at half past eight to call"), ("en", "remind me tomorrow at quarter to nine to call"), ("en", "remind me tomorrow around 9 to call"),
        ("en", "remind me tomorrow by 9 to call"), ("en", "remind me tomorrow at lunch to call"),
    ];
    let mut wrong = Vec::new();
    for (lang, phrase) in said {
        let table = Table::parse(super::host::table_text(lang)).unwrap();
        let got = answer_at(&table, phrase, 12);
        if got.starts_with("when?") {
            wrong.push(format!("{phrase} => {got}"));
        }
    }
    // A day and nothing about the hour is still asked about.
    let asked = [
        ("ru", "напомни завтра купить хлеб"), ("ru", "напомни через месяц оплатить"), ("ru", "напомни через 2 дня оплатить"), ("ru", "напомни через полторы недели позвонить"),
        ("ru", "напомни завтра купить 2 литра молока"), ("en", "remind me on Friday to call"),
    ];
    for (lang, phrase) in asked {
        let table = Table::parse(super::host::table_text(lang)).unwrap();
        let got = answer_at(&table, phrase, 12);
        if !got.starts_with("when?") {
            wrong.push(format!("{phrase} => {got}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}