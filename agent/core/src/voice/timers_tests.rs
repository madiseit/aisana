//! T78.1: the table of phrases of the timers (written before the rules), then the book of timers itself.
//!
//! What a phrase reads as: `set:<seconds>[:<name>]`, `add:<seconds>[:<name>]`, `left[:<name>]`, `cancel[:<name>]`,
//! `cancel_all`, `-` (not a command about timers: the tables and the model decide as before).

use super::*;
use crate::voice::matcher::Table;

fn table(lang: &str) -> Table {
    Table::parse(crate::voice::host::table_text(lang)).unwrap()
}

fn running(labels: &[&str]) -> Vec<Running> {
    labels.iter().enumerate().map(|(i, l)| Running { id: i.to_string(), label: (!l.is_empty()).then(|| l.to_string()), total_sec: 300, ends_at: 1_000_000 + i as u64 }).collect()
}

fn read(table: &Table, phrase: &str, timers: &[Running]) -> String {
    let Some(args) = table.timer(phrase, timers) else { return "-".into() };
    let name = args.get("label").and_then(|l| l.as_str()).map(|l| format!(":{l}")).unwrap_or_default();
    let seconds = args.get("seconds").and_then(|s| s.as_u64());
    match args.get("op").and_then(|o| o.as_str()) {
        None => format!("set:{}{name}", seconds.unwrap()),
        Some("add") => format!("add:{}{name}", seconds.unwrap()),
        Some(op) => format!("{op}{name}"),
    }
}

fn check(lang: &str, timers: &[&str], rows: &[(&str, &str)]) {
    let (table, timers) = (table(lang), running(timers));
    let wrong: Vec<String> = rows.iter().filter_map(|(said, want)| {
        let got = read(&table, said, &timers);
        (got != *want).then(|| format!("{lang} {said:?}: {got} instead of {want}"))
    }).collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn t781_setting_a_timer_in_russian_and_english() {
    check("ru", &[], &[
        ("таймер на 30 секунд", "set:30"),
        ("поставь таймер на полтора часа", "set:5400"),
        ("таймер на час двадцать", "set:4800"),
        ("таймер на полчаса", "set:1800"),
        ("таймер на чай 5 минут", "set:300:чай"),
        ("засеки 10 минут для пасты", "set:600:пасты"),
        ("Айсана, поставь таймер на пять минут", "set:300"),
        ("таймер на 2 часа 15 минут", "set:8100"),
        ("таймер на минуту", "set:60"),
        ("таймер на час с половиной", "set:5400"),
        ("поставь таймер на 24 часа", "set:86400"),
        ("напомни через 5 минут таймером", "set:300"),
        ("таймер на яйца 7 минут", "set:420:яйца"),
        ("таймер на 500 минут", "set:30000"),
        ("таймер на 2 секунды", "-"),
        ("таймер на 25 часов", "-"),
        ("выключи компьютер через 30 минут", "-"),
        ("таймер выключения на 10 минут", "-"),
        ("напомни через 5 минут выключить плиту", "-"),
        ("поставь будильник на 7 утра", "-"),
        ("каждый день в 9 поставь таймер на 5 минут", "-"),
        ("открой почту", "-"),
    ]);
    check("en", &[], &[
        ("set a timer for 90 seconds", "set:90"),
        ("timer for half an hour", "set:1800"),
        ("set a timer for an hour and a half", "set:5400"),
        ("tea timer 5 minutes", "set:300:tea"),
        ("set a 10 minute timer for pasta", "set:600:pasta"),
        ("set a timer for 1 hour 20 minutes", "set:4800"),
        ("timer for a minute", "set:60"),
        ("shut down the computer in 10 minutes", "-"),
        ("set an alarm for 7", "-"),
    ]);
}

#[test]
fn t781_asking_adding_and_cancelling() {
    check("ru", &["чай", "пасты"], &[
        ("сколько осталось", "left"),
        ("сколько осталось до чая", "left:чая"),
        ("сколько еще осталось на таймере", "left"),
        ("добавь 5 минут", "add:300"),
        ("добавь минуту к чаю", "add:60:чаю"),
        ("отмени таймер чая", "cancel:чая"),
        ("отмени таймер", "cancel"),
        ("отмени все таймеры", "cancel_all"),
        ("останови таймер пасты", "cancel:пасты"),
        ("сколько осталось до конца фильма", "-"),
        ("добавь молоко в список", "-"),
        ("отмени", "-"),
    ]);
    check("ru", &[], &[("сколько осталось", "-"), ("добавь 5 минут", "-"), ("сколько осталось на таймере", "left"), ("отмени таймер", "cancel")]);
    check("en", &["tea", "pasta"], &[
        ("how much time is left", "left"),
        ("how long is left on the tea timer", "left:tea"),
        ("add 5 minutes", "add:300"),
        ("add a minute to the tea", "add:60:tea"),
        ("cancel the tea timer", "cancel:tea"),
        ("cancel all timers", "cancel_all"),
        ("stop the timer", "cancel"),
    ]);
}

#[test]
fn t781_words_that_only_look_like_a_timer() {
    check("en", &[], &[("turn off monitor sleep timer", "-")]);
    check("en", &["tea"], &[("cancel the green pasta timer", "-"), ("cancel the pasta timer", "cancel:pasta")]);
    check("ar", &[], &[("وقف الموسيقى مؤقتا", "-"), ("اضبط مؤقتا لمدة 5 دقائق", "set:300")]);
}

#[test]
fn t781_the_other_languages() {
    check("kk", &[], &[("таймерді 5 минутқа қой", "set:300"), ("30 секундқа таймер", "set:30"), ("жарты сағатқа таймер қой", "set:1800")]);
    check("kk", &["шай"], &[("таймерді болдырма", "cancel"), ("қанша қалды", "left")]);
    check("de", &[], &[("timer auf 30 sekunden", "set:30"), ("stell einen timer auf eine halbe stunde", "set:1800"), ("timer für tee 5 minuten", "set:300:tee")]);
    check("de", &["tee"], &[("wie viel zeit ist noch übrig", "left"), ("brich den tee timer ab", "cancel:tee"), ("5 minuten dazu", "add:300")]);
    check("es", &[], &[("temporizador de 90 segundos", "set:90"), ("pon un temporizador de media hora", "set:1800"), ("temporizador de 5 minutos para el té", "set:300:té")]);
    check("es", &["té"], &[("cuánto queda", "left"), ("añade 2 minutos", "add:120"), ("cancela todos los temporizadores", "cancel_all")]);
    check("fr", &[], &[("minuteur de 30 secondes", "set:30"), ("mets un minuteur d'une demi heure", "set:1800"), ("minuteur de 5 minutes pour le thé", "set:300:thé")]);
    check("fr", &["thé"], &[("combien de temps reste", "left"), ("ajoute 2 minutes", "add:120"), ("annule le minuteur du thé", "cancel:thé")]);
    check("pt", &[], &[("temporizador de 30 segundos", "set:30"), ("coloca um temporizador de meia hora", "set:1800"), ("temporizador de 5 minutos para o chá", "set:300:chá")]);
    check("pt", &["chá"], &[("quanto falta", "left"), ("adiciona 2 minutos", "add:120"), ("cancela todos os temporizadores", "cancel_all")]);
    check("hi", &[], &[("30 सेकंड का टाइमर", "set:30"), ("आधा घंटा का टाइमर लगाओ", "set:1800"), ("5 मिनट का टाइमर लगाओ", "set:300")]);
    check("hi", &["चाय"], &[("कितना समय बचा", "left"), ("टाइमर रद्द करो", "cancel"), ("2 मिनट और जोड़ो", "add:120")]);
    check("ja", &[], &[("30秒のタイマー", "set:30"), ("30分タイマー", "set:1800"), ("タイマーを1時間半", "set:5400")]);
    check("ja", &[""], &[("あとどのくらい", "left"), ("タイマーをキャンセル", "cancel"), ("5分追加", "add:300")]);
    check("zh", &[], &[("30秒计时器", "set:30"), ("半小时的计时器", "set:1800"), ("设一个5分钟的计时器", "set:300")]);
    check("zh", &[""], &[("还剩多久", "left"), ("取消计时器", "cancel"), ("加5分钟", "add:300")]);
    check("ar", &[], &[("مؤقت 30 ثانية", "set:30"), ("اضبط مؤقت نصف ساعة", "set:1800"), ("مؤقت 5 دقائق", "set:300")]);
    check("ar", &[""], &[("كم بقي", "left"), ("ألغ المؤقت", "cancel"), ("أضف 5 دقائق", "add:300")]);
}

/// T78.15: a minute and a half is ninety seconds in every language, not a minute with a name.
#[test]
fn t7815_a_minute_and_a_half_is_ninety_seconds() {
    check("ru", &[], &[("поставь таймер на полторы минуты", "set:90"), ("таймер на минуту с половиной", "set:90"), ("таймер на чай полторы минуты", "set:90:чай")]);
    check("en", &[], &[("set a timer for a minute and a half", "set:90"), ("set a timer for one and a half minutes", "set:90")]);
    check("de", &[], &[("timer auf anderthalb minuten", "set:90"), ("timer auf eineinhalb minuten", "set:90")]);
    check("es", &[], &[("temporizador de un minuto y medio", "set:90")]);
    check("fr", &[], &[("minuteur d'une minute et demie", "set:90")]);
    check("pt", &[], &[("temporizador de um minuto e meio", "set:90")]);
    check("kk", &[], &[("бір жарым минутқа таймер қой", "set:90")]);
    check("hi", &[], &[("डेढ़ मिनट का टाइमर", "set:90")]);
    check("ja", &[], &[("1分半のタイマー", "set:90")]);
    check("zh", &[], &[("一分半钟的计时器", "set:90")]);
    check("ar", &[], &[("مؤقت دقيقة ونصف", "set:90")]);
}

#[test]
fn t781_two_timers_with_similar_names_are_told_apart() {
    let timers = running(&["чай", "чайник"]);
    let ids = |said: &str| named(&timers, Some(said)).iter().map(|t| t.id.clone()).collect::<Vec<_>>();
    assert_eq!(ids("чая"), ["0"]);
    assert_eq!(ids("чайника"), ["1"]);
    assert_eq!(ids("чай"), ["0"]);
    assert_eq!(ids("суп"), Vec::<String>::new());
    let timers = running(&["паста", "паста"]);
    assert_eq!(named(&timers, Some("пасты")).len(), 2, "both are meant: the question is asked");
    assert!(!same_name("tea", "ten"));
    assert!(same_name("egg", "eggs") && same_name("яйца", "яиц"));
}

#[test]
fn t781_the_book_outlives_a_restart_and_a_sleep() {
    let dir = tempfile::tempdir().unwrap();
    let start = 1_800_000_000_000_u64;
    let book = Timers::load(dir.path());
    let tea = book.add(Some("чай".into()), 300, start).unwrap();
    let eggs = book.add(None, 3600, start).unwrap();
    assert_eq!(book.list().iter().map(|t| t.id.clone()).collect::<Vec<_>>(), [tea.id.clone(), eggs.id.clone()]);
    // A restart before the end: both are there, with the same ends.
    let book = Timers::load(dir.path());
    assert!(book.take_missed(start + 10_000).is_empty());
    assert_eq!(book.list().len(), 2);
    // The PC slept through the end of the first one: it ends at the first tick after, once.
    let done = book.tick(start + 900_000);
    assert_eq!(done.iter().map(|t| t.id.clone()).collect::<Vec<_>>(), [tea.id.clone()]);
    assert!(book.tick(start + 901_000).is_empty());
    assert_eq!(book.views(), [View { id: tea.id.clone(), label: Some("чай".into()), ends_at: start + 300_000, total_sec: 300, done: Some(true) }, View { id: eggs.id.clone(), label: None, ends_at: start + 3_600_000, total_sec: 3600, done: None }]);
    // A finished one leaves the list after a minute.
    book.tick(start + 961_000);
    assert_eq!(book.list().len(), 1);
    // A restart after the end: said once, and gone.
    let book = Timers::load(dir.path());
    let missed = book.take_missed(start + 4_000_000);
    assert_eq!(missed.iter().map(|t| (t.id.clone(), t.ends_at)).collect::<Vec<_>>(), [(eggs.id.clone(), start + 3_600_000)]);
    assert!(Timers::load(dir.path()).list().is_empty() && book.take_missed(start + 4_000_000).is_empty());
}

#[test]
fn t781_extending_cancelling_and_the_limit() {
    let dir = tempfile::tempdir().unwrap();
    let book = Timers::load(dir.path());
    let t = book.add(None, 60, 0).unwrap();
    assert!(book.extend(&t.id, 60, 10_000));
    assert_eq!((book.list()[0].ends_at, book.list()[0].total_sec), (120_000, 120));
    // A finished timer counts anew from now.
    assert_eq!(book.tick(130_000).len(), 1);
    assert!(book.extend(&t.id, 300, 140_000));
    assert_eq!((book.list()[0].ends_at, book.list()[0].done_at), (440_000, None));
    assert!(book.cancel(&t.id).is_some() && book.cancel(&t.id).is_none() && !book.extend(&t.id, 60, 0));
    for _ in 0..MAX_TIMERS {
        assert!(book.add(None, 60, 0).is_some());
    }
    assert!(book.add(None, 60, 0).is_none());
    assert_eq!(book.cancel_all(), MAX_TIMERS);
    assert!(book.list().is_empty());
}

#[test]
fn t781_a_damaged_file_starts_an_empty_book_and_keeps_the_copy() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("timers.json"), b"[{\"id\":").unwrap();
    let book = Timers::load(dir.path());
    assert!(book.list().is_empty());
    assert!(book.add(None, 60, 0).is_some());
    assert!(dir.path().join("timers.json.broken").exists());
}

#[test]
fn t781_the_clock_of_a_duration() {
    assert_eq!([clock(5), clock(300), clock(3599), clock(3600), clock(86_400)], ["0:05", "5:00", "59:59", "1:00:00", "24:00:00"]);
}
