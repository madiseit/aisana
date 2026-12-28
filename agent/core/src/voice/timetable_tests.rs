//! T75.8: one table of everything said with a time in Russian and English - reminders, alarms, timers, the shutdown
//! after a while and schedules - and what the rules answer to each. `model` is a phrase the rules leave to the model.

use super::matcher::{Match, Table};
use crate::assistant::Local;
use crate::automations::said::{read, Read, When};

/// What the rules answer, said short.
fn answer(table: &Table, phrase: &str) -> String {
    // 2026-11-24 12:00, a Tuesday.
    let now = Local::new(2026, 11, 24, 12, 0).unwrap();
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
    ("напомни завтра вечером позвонить", "model"),
    ("напомни поздравить с днём рождения в 9", "remind tomorrow 09:00 «поздравить с днём рождения»"),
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
    ("напомни в 9 позвонить маме", "remind tomorrow 09:00 «позвонить маме»"),
    ("напомни позвонить в 9", "remind tomorrow 09:00 «позвонить»"),
    ("напомни в 9 завтра позвонить", "remind tomorrow 09:00 «позвонить»"),
    ("напомни завтра в 9 пожалуйста", "remind tomorrow 09:00 «пожалуйста»"),
    ("напомни позвонить завтра в 9 пожалуйста", "remind tomorrow 09:00 «позвонить пожалуйста»"),
    ("напомни завтра в 9 про встречу", "remind tomorrow 09:00 «про встречу»"),
    ("напомни завтра в 9 позвони маме", "remind tomorrow 09:00 «позвони маме»"),
    ("напомни мне в 5 яблок", "model"),
    // T75.8 p. 4: a bare hour of 1..6 in a reminder.
    ("напомни завтра в 3 позвонить", "remind tomorrow 15:00 «позвонить»"),
    ("напомни в 3 позвонить", "remind today 15:00 «позвонить»"),
    ("напомни в 3 часа позвонить", "remind today 15:00 «позвонить»"),
    ("напомни в три позвонить", "remind today 15:00 «позвонить»"),
    ("напомни в 6 позвонить", "remind today 18:00 «позвонить»"),
    ("напомни в 7 позвонить", "remind tomorrow 07:00 «позвонить»"),
    ("напомни в 12 позвонить", "remind tomorrow 12:00 «позвонить»"),
    ("напомни в 3:00 позвонить", "remind tomorrow 03:00 «позвонить»"),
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
    ("every night at 6 open the calculator", r#"schedule 06:00 x7 Open("calculator")"#),
    ("every night at 12 open the calculator", r#"schedule 00:00 x7 Open("calculator")"#),
    ("every evening at 11 turn down the music", r#"schedule 23:00 x7 Other("turn down the music")"#),
    ("every day at 9 turn up the music", r#"schedule 09:00 x7 Other("turn up the music")"#),
    ("every day at 9 play the music louder", r#"schedule 09:00 x7 Other("play the music louder")"#),
    ("every day at 9 play quieter music, lower", r#"schedule 09:00 x7 Other("play quieter music lower")"#),
    ("every day at 9 play the music", "schedule 09:00 x7 Music"),
    // What was said before.
    ("remind me to call mom at 10 pm", "remind today 22:00 «call mom»"),
    ("remind me at 9:30 to send the report", "remind tomorrow 09:30 «send the report»"),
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
            let got = answer(&table, phrase);
            if got != *expected {
                wrong.push(format!("{phrase} => {got}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
