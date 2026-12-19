//! T70.9: fixed answers of the fast path that are written on the PC in the language of the phrase. They travel as plain
//! text without an i18n key, so that the pill, the voice and a phone with an older APK all say the same words.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Said<'a> {
    Opened(&'a str),
    Page(&'a str),
    Lyrics(bool),
    SayText,
    Reminder(&'a str),
    Mode(&'a str, usize),
    Focus(&'a str, u32),
    LayoutSaved(&'a str),
    Remembered(&'a str),
    Forgot(&'a str),
}

/// The templates of one language, in the order of `Said`; `{0}` and `{1}` are the arguments.
fn templates(lang: &str) -> [&'static str; 11] {
    match lang {
        "ru" => ["Открыла {0}", "Страница «{0}»", "Показала текст песни", "Скрыла текст песни", "Скажи, что напечатать", "Напоминание поставлено: {0}", "Режим «{0}», запущено программ: {1}", "{0}. Фокус: {1} мин", "Запомнила расположение окон: {0}", "Запомнила: {0}", "Забыла: {0}"],
        "kk" => ["{0} ашылды", "«{0}» беті", "Ән мәтінін көрсеттім", "Ән мәтінін жасырдым", "Не теру керек екенін айт", "Еске салғыш қойылды: {0}", "«{0}» режимі, іске қосылған бағдарламалар: {1}", "{0}. Фокус: {1} мин", "Терезелердің орналасуын сақтадым: {0}", "Есте сақтадым: {0}", "Ұмыттым: {0}"],
        "de" => ["{0} geöffnet", "Seite „{0}“", "Songtext eingeblendet", "Songtext ausgeblendet", "Sag den Text, den ich tippen soll", "Erinnerung gestellt: {0}", "Modus „{0}“, gestartete Programme: {1}", "{0}. Fokus: {1} Min.", "Fensteranordnung gespeichert: {0}", "Gemerkt: {0}", "Vergessen: {0}"],
        "es" => ["He abierto {0}", "Página «{0}»", "Letra mostrada", "Letra oculta", "Di el texto que quieres escribir", "Recordatorio puesto: {0}", "Modo «{0}», programas iniciados: {1}", "{0}. Concentración: {1} min", "Disposición guardada: {0}", "Recordado: {0}", "Olvidado: {0}"],
        "fr" => ["{0} est ouvert", "Page « {0} »", "Paroles affichées", "Paroles masquées", "Dites le texte à saisir", "Rappel programmé : {0}", "Mode « {0} », programmes lancés : {1}", "{0}. Concentration : {1} min", "Disposition enregistrée : {0}", "Retenu : {0}", "Oublié : {0}"],
        "pt" => ["Abri {0}", "Página “{0}”", "Letra exibida", "Letra oculta", "Diga o texto a digitar", "Lembrete criado: {0}", "Modo “{0}”, programas iniciados: {1}", "{0}. Foco: {1} min", "Disposição salva: {0}", "Guardado: {0}", "Esquecido: {0}"],
        "zh" => ["已打开{0}", "页面“{0}”", "已显示歌词", "已隐藏歌词", "请说出要输入的文字", "已设置提醒：{0}", "模式“{0}”，已启动程序：{1}", "{0}。专注：{1} 分钟", "已记住窗口布局：{0}", "记住了：{0}", "已忘记：{0}"],
        "ja" => ["{0}を開きました", "ページ「{0}」", "歌詞を表示しました", "歌詞を隠しました", "入力する文章を言ってください", "リマインダーを設定しました：{0}", "モード「{0}」、起動したプログラム：{1}", "{0}。集中：{1}分", "ウィンドウの配置を保存しました：{0}", "覚えました：{0}", "忘れました：{0}"],
        "hi" => ["{0} खोल दिया", "पेज “{0}”", "गाने के बोल दिखाए", "गाने के बोल छिपाए", "टाइप करने के लिए टेक्स्ट बोलें", "रिमाइंडर लगा दिया: {0}", "मोड “{0}”, शुरू हुए प्रोग्राम: {1}", "{0}। फ़ोकस: {1} मिनट", "विंडो का लेआउट सहेज लिया: {0}", "याद रख लिया: {0}", "भूल गया: {0}"],
        "ar" => ["تم فتح {0}", "صفحة «{0}»", "تم إظهار كلمات الأغنية", "تم إخفاء كلمات الأغنية", "قل النص المطلوب كتابته", "تم ضبط التذكير: {0}", "وضع «{0}»، البرامج التي بدأت: {1}", "{0}. التركيز: {1} دقيقة", "تم حفظ ترتيب النوافذ: {0}", "تم الحفظ: {0}", "تم النسيان: {0}"],
        _ => ["Opened {0}", "Page {0}", "Lyrics shown", "Lyrics hidden", "Say the text to type", "Reminder set: {0}", "Mode {0}: {1} program(s) started", "{0}. Focus: {1} min", "Remembered the layout as {0}", "Remembered: {0}", "Forgot: {0}"],
    }
}

/// Russian "открыла …" wants the accusative: only the feminine endings change, and only where the last word is the head
/// of the name (alone, after an adjective or after a brand); "Панель управления" stays as it is.
fn accusative(name: &str) -> String {
    let mut words: Vec<String> = name.split(' ').map(str::to_string).collect();
    let Some(last) = words.pop() else { return name.to_string() };
    let adjective = |w: &str| w.ends_with("ая") || w.ends_with("яя");
    let head = words.last().is_none_or(|w| adjective(w) || w.is_ascii() || w == "Яндекс");
    let turned = |w: &str| {
        for (from, to) in [("ая", "ую"), ("яя", "юю"), ("а", "у"), ("я", "ю")] {
            if let Some(stem) = w.strip_suffix(from) {
                return format!("{stem}{to}");
            }
        }
        w.to_string()
    };
    if !head {
        return name.to_string();
    }
    for w in words.iter_mut().filter(|w| adjective(w)) {
        *w = turned(w);
    }
    words.push(turned(&last));
    words.join(" ")
}

pub fn said(lang: &str, what: Said) -> String {
    let t = templates(lang);
    let (i, first, second) = match what {
        Said::Opened(name) => (0, if lang == "ru" { accusative(name) } else { name.to_string() }, String::new()),
        Said::Page(name) => (1, name.to_string(), String::new()),
        Said::Lyrics(show) => (if show { 2 } else { 3 }, String::new(), String::new()),
        Said::SayText => (4, String::new(), String::new()),
        Said::Reminder(text) => (5, text.to_string(), String::new()),
        Said::Mode(name, started) => (6, name.to_string(), started.to_string()),
        Said::Focus(done, minutes) => (7, done.to_string(), minutes.to_string()),
        Said::LayoutSaved(name) => (8, name.to_string(), String::new()),
        Said::Remembered(fact) => (9, fact.to_string(), String::new()),
        Said::Forgot(fact) => (10, fact.to_string(), String::new()),
    };
    // One pass: an argument that holds "{1}" is not filled again.
    match t[i].split_once("{1}") {
        Some((before, after)) => format!("{}{second}{}", before.replace("{0}", &first), after.replace("{0}", &first)),
        None => t[i].replace("{0}", &first),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_language_has_its_own_words_with_the_arguments() {
        for lang in ["ru", "kk", "de", "es", "fr", "pt", "zh", "ja", "hi", "ar"] {
            for what in [Said::Opened("Zed"), Said::Page("Zed"), Said::Lyrics(true), Said::Lyrics(false), Said::SayText, Said::Reminder("Zed"), Said::Mode("Zed", 2), Said::LayoutSaved("Zed"), Said::Remembered("Zed"), Said::Forgot("Zed")] {
                let text = said(lang, what);
                assert_ne!(text, said("en", what), "{lang} {what:?}");
                assert!(!text.contains('{'), "{lang} {what:?}: {text}");
                if !matches!(what, Said::Lyrics(_) | Said::SayText) {
                    assert!(text.contains("Zed"), "{lang} {what:?}: {text}");
                }
            }
            assert!(said(lang, Said::Focus("Zed", 25)).contains("25"));
        }
    }

    /// The owner's case and the frequent answers beside it, in the three languages of speech.
    #[test]
    fn a_phrase_is_answered_in_its_language() {
        let all = |lang| [Said::Opened("Яндекс Музыка"), Said::Page("Игры"), Said::Lyrics(true), Said::SayText].map(|w| said(lang, w));
        assert_eq!(all("ru"), ["Открыла Яндекс Музыку", "Страница «Игры»", "Показала текст песни", "Скажи, что напечатать"]);
        assert_eq!(all("kk"), ["Яндекс Музыка ашылды", "«Игры» беті", "Ән мәтінін көрсеттім", "Не теру керек екенін айт"]);
        assert_eq!(all("en"), ["Opened Яндекс Музыка", "Page Игры", "Lyrics shown", "Say the text to type"]);
    }

    #[test]
    fn russian_names_are_declined_only_where_it_is_safe() {
        for (name, after) in [("Опера", "Оперу"), ("Командная строка", "Командную строку"), ("Google Карты", "Google Карты"), ("Блокнот", "Блокнот"), ("Панель управления", "Панель управления"), ("Редактор реестра", "Редактор реестра"), ("Steam", "Steam"), ("", "")] {
            assert_eq!(accusative(name), after);
        }
    }
}
