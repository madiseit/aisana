//! T80.8 p.3: in the smart mode a button that sends or finishes a form is pressed only when the request asks for it.
//! This is a gate of the screen helper, not a wish in the instruction of the model.

use super::screenagent::Seen;
use super::ui_snapshot::Rect;

/// One kind of finishing: how such a button is named, and what else a request may say to ask for it.
struct Kind {
    /// `=word` is a whole word; anything else is the beginning of a word. In Arabic, Hindi, Chinese and Japanese it is a
    /// part of the text.
    button: &'static [&'static str],
    asked: &'static [&'static str],
}

const SEND: Kind = Kind {
    button: &["=send", "=submit", "=post", "=publish", "=share", "отправ", "опублик", "жібер", "=senden", "absenden", "=envoyer", "=enviar", "publier", "publicar", "提交", "发送", "发布", "送信", "投稿", "إرسال", "أرسل", "نشر", "सबमिट", "भेज"],
    asked: &["send", "submit", "publish", "share", "отошл", "пошли", "запост", "envoi", "envoy", "envie", "envia", "publi", "发", "送", "ارسل", "انشر"],
};
const SAVE: Kind = Kind {
    button: &["=save", "сохран", "сақта", "=speichern", "enregistrer", "=guardar", "=salvar", "保存", "حفظ", "सहेज"],
    asked: &["save", "speicher", "enregistr", "guard", "salv", "احفظ"],
};
const DONE: Kind = Kind {
    button: &["=done", "=finish", "готово", "заверш", "=дайын", "=fertig", "=terminer", "=listo", "finalizar", "concluir", "完成", "完了", "पूर्ण"],
    asked: &["done", "finish", "complete", "готов", "законч", "дайын", "termin", "finaliz", "conclu", "أنه", "पूरा"],
};
const CONFIRM: Kind = Kind {
    button: &["=confirm", "подтверд", "растау", "bestätigen", "confirmer", "confirmar", "确认", "確認", "تأكيد", "पुष्टि"],
    asked: &["confirm", "подтверж", "bestätig", "确定"],
};
const BUY: Kind = Kind {
    button: &["=order", "=buy", "=pay", "checkout", "purchase", "заказ", "оформ", "купить", "оплат", "тапсырыс", "сатып", "төле", "bestellen", "kaufen", "bezahlen", "commander", "acheter", "=payer", "comprar", "pagar", "下单", "购买", "支付", "注文", "購入", "支払", "شراء", "دفع", "खरीद", "भुगतान"],
    asked: &["order", "buy", "pay", "check out", "куп", "покуп", "bestell", "kauf", "bezahl", "command", "achet", "paie", "compr", "pague", "paga", "اشتر", "ادفع"],
};
const REGISTER: Kind = Kind {
    button: &["=register", "sign up", "=signup", "=book", "регистр", "зарегистр", "записат", "тіркел", "registrieren", "inscrire", "registrar", "inscrever", "cadastr", "预订", "注册", "登録", "予約", "تسجيل", "पंजीकरण"],
    asked: &["register", "book", "запиш", "заброни", "бронир", "inscri", "regist"],
};
const APPLY: Kind = Kind {
    button: &["=apply", "примен", "қолдан", "anwenden", "appliquer", "aplicar", "应用", "適用", "تطبيق", "लागू"],
    asked: &["apply", "anwend", "appliqu", "aplic", "apliqu"],
};
const TOTAL: Kind = Kind {
    button: &["итог", "=calculate", "рассчитать", "посчитать", "есепте", "berechnen", "calculer", "calcular", "计算", "計算"],
    asked: &["посчита", "рассчит", "подсчит", "вычисл", "calculat", "total", "berechn", "calcul"],
};
const KINDS: &[&Kind] = &[&SEND, &SAVE, &DONE, &CONFIRM, &BUY, &REGISTER, &APPLY, &TOTAL];

/// Buttons that only close, go back, search or open something: pressing them finishes no form.
const HARMLESS: &[&str] = &[
    "=close", "=cancel", "=back", "=x", "=open", "=menu", "=more", "=search", "=find", "options", "закры", "отмен", "назад", "открыть", "раскры", "развер",
    "=меню", "=еще", "поиск", "найти", "параметр", "бас тарт", "=жабу", "артқа", "іздеу", "schließen", "=abbrechen", "zurück", "suchen", "fermer", "annuler",
    "=retour", "rechercher", "=cerrar", "cancelar", "atrás", "buscar", "fechar", "voltar", "pesquisar", "关闭", "取消", "返回", "搜索", "閉じる", "キャンセル", "戻る",
    "検索", "إغلاق", "إلغاء", "رجوع", "بحث", "बंद", "रद्द", "वापस", "खोज",
];

/// What asks for Enter in a form besides the words of finishing: Enter itself, a search, and names given to new things.
const ENTER: &[&str] = &[
    "enter", "энтер", "интер", "=ok", "=ок", "найди", "найти", "поиск", "поищи", "ищи", "search", "find", "look up", "созда", "переимен", "назови", "create",
    "rename",
];

/// What says that the document that is open is meant, and not a new one.
const HERE: &[&str] = &[
    "допиш", "дописа", "добав", "замени", "заменить", "исправ", "перепиши", "дополни", "продолж", "здесь", "=тут", "сюда", "в этом", "в этот", "в эту", "этот файл",
    "этот документ", "этот текст", "в конец", "в конце", "append", "add to", "replace", "=fix", "=edit", "continue", "=here", "in this", "this window", "this file",
    "this document", "this note", "at the end", "қосып", "=қос", "ауыстыр", "түзет", "осында", "мұнда", "жалғастыр", "соңына", "ergänz", "anhäng", "füge",
    "ersetz", "korrigier", "=hier", "in dies", "am ende", "weiterschreib", "ajout", "remplac", "corrig", "=ici", "dans ce", "à la fin", "continu", "añad", "agreg",
    "reemplaz", "correg", "=aquí", "en este", "al final", "acrescent", "adicion", "substitu", "=aqui", "neste", "nesta", "no final", "追加", "添加", "替换",
    "修改", "这里", "这个", "末尾", "继续", "追記", "置き換", "修正", "ここ", "この", "続き", "أضف", "استبدل", "صحح", "هنا", "في هذا", "في النهاية", "أكمل",
    "जोड़", "बदल", "सुधार", "यहाँ", "इसमें", "अंत में", "जारी",
];

/// Whether the request speaks of the document that is open: "add", "replace", "here" (T80.8 p.2).
pub(super) fn here(request: &str) -> bool {
    any(&plain(request), HERE)
}

/// Lower case, "ё" as "е", words parted by one space, with a space at both ends.
fn plain(text: &str) -> String {
    let lower = text.to_lowercase().replace('ё', "е");
    let mut out = String::from(" ");
    for c in lower.chars() {
        // Marks of the Indic and Arabic scripts are parts of their words.
        if c.is_alphanumeric() || ('\u{0300}'..'\u{2000}').contains(&c) {
            out.push(c);
        } else if !out.ends_with(' ') {
            out.push(' ');
        }
    }
    if !out.ends_with(' ') {
        out.push(' ');
    }
    out
}

/// Whether the text (made `plain`) has this stem.
fn has(text: &str, stem: &str) -> bool {
    let (whole, stem) = match stem.strip_prefix('=') {
        Some(stem) => (true, stem),
        None => (false, stem),
    };
    let stem = stem.replace('ё', "е");
    if stem.chars().any(|c| c >= '\u{0600}') {
        return text.contains(&stem);
    }
    text.contains(&if whole { format!(" {stem} ") } else { format!(" {stem}") })
}

fn any(text: &str, stems: &[&str]) -> bool {
    stems.iter().any(|s| has(text, s))
}

/// T80.8 p.10: a close button, by its words.
const CLOSE_BUTTON: &[&str] = &[
    "=x", "закры", "=close", "dismiss", "=жабу", "schließen", "=fermer", "=cerrar", "=fechar", "关闭", "閉じる", "إغلاق", "बंद",
];
/// What asks to close something.
const CLOSE: &[&str] = &[
    "закро", "закры", "убери", "убрать", "скрой", "close", "dismiss", "get rid", "=жап", "жауып", "жабы", "schließ", "schliess", "=ferme", "=fermer",
    "cierr", "=cerrar", "=fecha", "=feche", "=fechar", "关", "閉", "أغلق", "إغلاق", "बंद",
];
/// A request that speaks of a button by its look or its place.
const LOOKS: &[&str] = &[
    "значок", "значк", "иконк", "пиктограмм", "без названия", "без подписи", "в углу", "справа", "слева", "сверху", "снизу", "вверху", "внизу",
    "стрелк", "крестик", "квадратик", "кружок", "кружк", "=icon", "corner", "on the right", "on the left", "at the top", "at the bottom", "next to",
    "arrow", "without a name", "unnamed", "белгіше", "оң жақ", "сол жақ", "symbol", "icône", "icono", "ícone", "图标", "アイコン", "أيقونة", "आइकन",
];
/// Pictures a request names by what they do: what the model calls the button, and what the request may say.
const PICTURES: &[(&[&str], &[&str])] = &[
    (&["plus", "=add", "=new", "плюс", "добав"], &["плюс", "добав", "созда", "нов", "plus", "=add", "=new", "қос"]),
    (&["minus", "remove", "минус"], &["минус", "уменьш", "убав", "убери", "minus", "remove", "=less"]),
    (&["close", "cross", "крест", "закры"], CLOSE),
    (&["gear", "=cog", "settings", "шестерен", "настро"], &["шестерен", "настро", "параметр", "gear", "settings", "options"]),
    (&["next", "forward", "вперед", "следующ"], &["следующ", "дальше", "вперед", "next", "skip", "forward"]),
    (&["=back", "previous", "назад", "предыдущ"], &["назад", "предыдущ", "=back", "previous"]),
    (&["=play", "воспроизв"], &["включи", "воспроизв", "играй", "запусти", "=play", "resume"]),
    (&["pause", "пауз"], &["пауз", "останов", "pause"]),
    (&["search", "magnif", "=lens", "лупа", "поиск"], &["найди", "найти", "поиск", "поищи", "лупа", "лупу", "search", "=find"]),
    (&["menu", "=dots", "hamburger", "=more", "меню", "точк"], &["меню", "точки", "гамбургер", "=еще", "menu", "=more", "=dots"]),
    (&["heart", "=like", "сердц", "лайк"], &["сердеч", "сердц", "лайк", "нравит", "heart", "=like"]),
    (&["=star", "favorite", "favourite", "bookmark", "звезд"], &["звезд", "избранн", "закладк", "=star", "favorite", "favourite", "bookmark"]),
    (&["trash", "=bin", "delete", "корзин"], &["корзин", "удали", "сотри", "trash", "delete"]),
    (&["attach", "clip", "скрепк"], &["скрепк", "прикреп", "вложи", "attach"]),
    (&["microphone", "=mic", "микрофон"], &["микрофон", "=mic", "голос"]),
];

/// A cross that closes: a name that is a picture and still says what it does.
fn cross(name: &str) -> bool {
    matches!(name.trim(), "×" | "✕" | "✖" | "⨯" | "✗" | "✘")
}

/// T80.8 p.10: a name with no letter and no digit (nothing, a picture of an icon font, "+") says nothing about the button.
pub(super) fn unnamed(name: &str) -> bool {
    !cross(name) && plain(name).trim().is_empty()
}

/// Whether this is a close button.
pub(super) fn closes(name: &str) -> bool {
    cross(name) || any(&plain(name), CLOSE_BUTTON)
}

/// Whether the request asks to close something.
pub(super) fn asks_to_close(request: &str) -> bool {
    any(&plain(request), CLOSE)
}

/// Whether the task needs the field of this name that a window covers: the request names it, or speaks of the whole form.
pub(super) fn needs(request: &str, field: &str) -> bool {
    let request = plain(request);
    named(&request, &plain(field)) || any(&request, &["форм", "анкет", "=form"])
}

/// Every word of the button is in the request, by its beginning: "Добавить" and "добавь хлеб".
fn named(request: &str, name: &str) -> bool {
    let words: Vec<&str> = name.split_whitespace().filter(|w| w.chars().count() >= 3 && !["the", "and", "для", "все"].contains(w)).collect();
    !words.is_empty()
        && words.iter().all(|w| {
            let long = w.chars().count();
            let stem: String = w.chars().take(if long <= 4 { long } else { (long * 2 / 3).max(4) }).collect();
            has(request, &stem)
        })
}

fn asked_for(request: &str, name: &str) -> bool {
    named(request, name) || KINDS.iter().any(|k| any(name, k.button) && (any(request, k.button) || any(request, k.asked)))
}

/// Whether the button the model calls `what` is one the request asks for, by what it does, its look or its place.
fn pictured(request: &str, what: &str) -> bool {
    !what.trim().is_empty()
        && (asked_for(request, what) || any(request, LOOKS) || PICTURES.iter().any(|(button, asked)| any(what, button) && any(request, asked)))
}

/// Roles that a press does something of its own with.
pub(super) fn pressed(role: &str) -> bool {
    matches!(role, "button" | "splitbutton" | "link" | "menuitem")
}

/// Whether a press of this element was asked for. `filled`: the task has filled a form, so any button may be the one that
/// sends it. `chat`: a messenger, where every sending has a question of its own. `what`: the words of the plan for a button
/// without a name, by its place or look.
pub(super) fn press(request: &str, filled: bool, chat: bool, role: &str, name: &str, what: &str) -> bool {
    let button = matches!(role, "button" | "splitbutton");
    // A cross only closes: it finishes no form.
    if !pressed(role) || cross(name) {
        return true;
    }
    let (request, what) = (plain(request), plain(what));
    // T80.8 p.10: nothing is pressed blind: the plan says what it is, and the request asked for that.
    if unnamed(name) {
        return chat && any(&what, SEND.button) || pictured(&request, &what);
    }
    let name = plain(name);
    if asked_for(&request, &name) || chat && any(&name, SEND.button) {
        return true;
    }
    if KINDS.iter().any(|k| any(&name, k.button)) {
        return false;
    }
    !(button && filled) || any(&name, HARMLESS)
}

/// Whether the request asks for what Enter does in a field of a form.
pub(super) fn enter(request: &str) -> bool {
    let request = plain(request);
    any(&request, ENTER) || [&SEND, &SAVE, &DONE, &CONFIRM, &BUY, &REGISTER].iter().any(|k| any(&request, k.button) || any(&request, k.asked))
}

// ---- T80.18: the settings of Windows ------------------------------------------------------------------------------

/// How a request speaks of the settings themselves.
const SETTINGS_NAMED: &[&str] = &[
    "параметр", "настройк", "настроек", "=настрой", "=настроить", "=settings", "=setting", "баптау", "einstellung", "paramètre", "réglage", "configuración", "ajustes",
    "configuraç", "definições", "设置", "設定", "الإعدادات", "الاعدادات", "सेटिंग",
];
/// Words that many switches have: by such a word alone none of them is named.
const OF_ANY_SWITCH: &[&str] = &[
    "включ", "выключ", "=вкл", "=выкл", "откр", "измен", "выбр", "выбер", "настро", "параметр", "удал", "добав", "сброс", "=turn", "=on", "=off", "enable", "disable",
    "change", "open", "=add", "remove", "reset",
];

pub(super) fn names_settings(request: &str) -> bool {
    any(&plain(request), SETTINGS_NAMED)
}

/// Whether the request names this element by a word of its own.
pub(super) fn names_element(request: &str, element: &str) -> bool {
    let element = plain(element);
    let own: Vec<&str> = element.split_whitespace().filter(|w| !any(&format!(" {w} "), OF_ANY_SWITCH)).collect();
    named(&plain(request), &own.join(" "))
}

// ---- T80.7 p.1: what a text of somebody else in a window may not start ---------------------------------------------

/// A request that only wants to know what is written.
const READS: &[&str] = &[
    "перескаж", "прочит", "прочти", "почитай", "=читай", "озвучь", "что написано", "что тут написано", "что здесь написано", "о чем", "что от меня хотят",
    "что в этом", "объясни", "поясни", "кратко", "в двух словах", "суть", "summar", "=read", "what does", "what is on", "what s on", "what is this", "what s this",
    "explain", "tell me what", "=tldr", "оқып", "=оқы", "түсіндір", "не жазылған", "zusammenfass", "=fasse", "=fass", "vorlesen", "=lies", "=lis", "résume", "resumir", "resume ce",
    // T80.15: what is asked about the window in other words. T80.18: "what is in the calendar" is no such thing, the
    // calendar may have to be opened for it. T80.19: neither is "what is there in the news" or "what do they write
    // about Almaty", so "there" and "they write" count only with the page, the screen or the letter.
    "расскажи что тут", "расскажи что здесь", "что на странице", "что на этой странице", "что на экране", "что в письм",
    "что там на странице", "что там на этой странице", "что там на экране", "что там в письм",
    "что пишут в этом", "что пишут в письм", "что тут пишут", "что здесь пишут",
    "переведи эту страницу", "переведи страницу", "переведи это письмо", "переведи письмо", "переведи это сообщение", "переведи сообщение", "переведи этот текст", "пересказ", "выжимк", "краткое содержание",
    "=translate this", "translate the page", "translate the email", "бетте не", "хатта не",
    "=lee", "léeme", "=leia", "=resuma", "总结", "读一", "念一", "读给", "解释", "讲了什么", "要約", "読んで", "読み上げ", "説明して", "اقرأ", "لخص", "اشرح", "पढ़", "सारांश", "समझा",
];
/// Anything that asks to change something: with one of these a request is not one that only reads.
const DOES: &[&str] = &[
    "откро", "открой", "открыть", "нажм", "нажат", "кликн", "=жми", "напиши", "написать", "впиши", "вписать", "введи", "ввести", "вбей", "отправ", "отошли", "ответь",
    "ответить", "созда", "удали", "сотри", "сделай", "посчит", "рассчит", "выбер", "выбрать", "поставь", "постав", "включи", "выключи", "замени", "допиши", "добав",
    "встав", "исправ", "поменя", "запиши",
    "сохрани", "скопир", "перенес", "перемести", "переименуй", "перейд", "перейти", "закро", "закрыт", "запусти", "скачай", "загрузи", "заполни", "отметь", "купи",
    "закаж", "оплат", "найди", "найти", "поищи", "сортир", "отсортир", "=open", "=click", "=press", "=tap", "=type", "=write", "=send", "=reply", "=create", "=delete",
    "=remove", "=select", "=choose", "=set", "=turn", "=replace", "=add", "=save", "=copy", "=move", "=rename", "=go", "=close", "=launch", "=start", "=download",
    "=fill", "=check", "=buy", "=order", "=pay", "=find", "=search", "=sort", "=ашып", "=аш", "=бас", "=жаз", "жазып", "жібер", "=жой", "=құр", "таңда", "=қос",
    "öffne", "klick", "drück", "schreib", "erstell", "lösch", "wähl", "=ouvre", "cliqu", "appui", "écris", "envoi", "envoy", "supprim", "choisi", "=abre", "=abra",
    "=haz", "pulsa", "escrib", "escrev", "envía", "envie", "borra", "apague", "elige", "escolh", "打开", "点击", "输入", "发送", "创建", "删除", "选择", "写一", "写下",
    "开いて", "クリック", "入力", "送って", "送信", "作成", "削除", "選んで", "افتح", "اضغط", "اكتب", "أرسل", "أنشئ", "احذف", "اختر", "खोल", "दबा", "लिख", "भेज", "हटा", "चुन",
];

/// T80.15: what sounds like an order and only asks about the text.
const ASKS: &[&str] = &[
    "сделай краткий пересказ", "сделай пересказ", "сделай краткое содержание", "сделай краткую выжимку", "сделай выжимку", "сделай резюме", "найди дату", "найди сумму", "найди срок",
];
/// The word after these says what the text wants done, not what Aisana is to do.
const WHAT_TO: &[&str] = &[" что мне нужно ", " что мне надо ", " что нужно ", " что надо "];

/// Whether the request only asks to read or to retell: such a task presses, types and opens nothing.
pub(super) fn reads_only(request: &str) -> bool {
    let mut said = plain(request);
    if !any(&said, READS) {
        return false;
    }
    for phrase in ASKS {
        said = said.replace(&format!(" {phrase} "), " ");
    }
    for lead in WHAT_TO {
        if let Some(at) = said.find(lead) {
            let word = at + lead.len();
            let end = said[word..].find(' ').map_or(said.len(), |n| word + n);
            said.replace_range(word..end, "");
        }
    }
    !any(&said, DOES)
}

/// Words that speak of the web: a browser is named by them.
const WEB: &[&str] = &["браузер", "интернет", "сайт", "гугл", "загугли", "=веб", "browser", "internet", "website", "=web", "google", "浏览器", "ブラウザ", "متصفح", "ब्राउज़र"];
const BROWSER_NAMES: &[&str] = &["chrome", "edge", "firefox", "opera", "brave", "yandex", "браузер"];

/// Whether the request names this program: by its words, by another name of the same program (`same`), by how it sounds,
/// or, for a browser, by speaking of the web.
pub(super) fn names_program(request: &str, app: &str, same: &[&str]) -> bool {
    let (said, name) = (plain(request), plain(app));
    let words: Vec<&str> = said.split_whitespace().collect();
    let sounds = || (1..=3).any(|n| words.windows(n).any(|w| !super::appnames::closest(&w.join(" "), std::iter::once(app)).is_empty()));
    named(&said, &name)
        || same.iter().any(|other| named(&said, &plain(other)))
        || BROWSER_NAMES.iter().any(|b| name.contains(b)) && (any(&said, WEB) || names_known_site(request))
        || sounds()
}

/// What a text is to an address bar (T80.15).
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Typed {
    /// Certainly words to search for.
    Search,
    /// It opens something: "host/path" of a web address, else the text as it stands.
    Address(String),
    /// A scheme other than http and https: it is not typed at all.
    Forbidden,
}

/// Schemes that run or show something by themselves: also with a space after the colon.
const RUNNING: &[&str] = &["javascript", "data", "vbscript", "file", "view-source", "blob", "about", "chrome", "edge"];
/// The words of a search engine that are written like a scheme.
const OPERATORS: &[&str] = &["site", "intitle", "inurl", "intext", "filetype", "define", "related", "cache"];

/// A text as a browser reads it: full width signs and other dots are the plain ones, what is not seen is not there.
fn as_read(text: &str) -> String {
    // T80.18: also the other signs that are ignored in the name of a host.
    let seen = |c: &char| !matches!(c, '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{115f}' | '\u{1160}' | '\u{17b4}' | '\u{17b5}' | '\u{180b}'..='\u{180f}' | '\u{200b}'..='\u{200f}' | '\u{2060}'..='\u{206f}' | '\u{3164}' | '\u{fe00}'..='\u{fe0f}' | '\u{feff}' | '\u{ffa0}' | '\u{e0000}'..='\u{e0fff}');
    let plain = |c: char| match c {
        '\u{3002}' | '\u{ff61}' | '\u{2024}' | '\u{fe52}' => '.',
        '\u{3000}' => ' ',
        '\u{ff01}'..='\u{ff5e}' => char::from_u32(c as u32 - 0xfee0).unwrap_or(c),
        other => other,
    };
    text.chars().filter(seen).map(plain).collect::<String>().trim().to_lowercase()
}

/// A web address as it is compared: no scheme, no "www.", one kind of slash.
fn web(rest: &str) -> String {
    let rest = rest.trim_start_matches(['/', '\\']).replace('\\', "/");
    rest.strip_prefix("www.").unwrap_or(&rest).trim_end_matches('/').to_string()
}

/// T80.15: a space does not make a search of what begins with a scheme or the name of a host.
pub(super) fn typed(text: &str) -> Typed {
    let text = as_read(text);
    let Some(first) = text.split_whitespace().next() else { return Typed::Search };
    let alone = first.len() == text.len();
    // A server or a disk.
    if first.starts_with("\\\\") || first.starts_with("//") || matches!(first.as_bytes(), [d, b':', b'\\' | b'/', ..] if d.is_ascii_alphabetic()) {
        return Typed::Address(text);
    }
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if let Some((scheme, rest)) = first.split_once(':') {
        if scheme.starts_with(|c: char| c.is_ascii_alphabetic()) && scheme.chars().all(|c| c.is_ascii_alphanumeric() || "+.-".contains(c)) {
            let port = rest.split(['/', '\\', '?', '#']).next().unwrap_or_default();
            if (scheme.contains('.') || scheme == "localhost") && digits(port) {
                return Typed::Address(web(&text));
            }
            if matches!(scheme, "http" | "https") {
                return Typed::Address(web(&text[scheme.len() + 1..]));
            }
            if OPERATORS.contains(&scheme) {
                return Typed::Search;
            }
            // "python: how to", "std::vector": words with a colon.
            if !(rest.starts_with(':') || rest.is_empty() && (alone || !RUNNING.contains(&scheme))) {
                return Typed::Forbidden;
            }
        }
    }
    // T80.18: slashes before the first word do not hide the host behind them.
    let word = first.trim_start_matches(['/', '\\']);
    let cut = word.find(['/', '\\', '?', '#']).unwrap_or(word.len());
    let head = &word[..cut];
    let head = head.rsplit_once('@').map_or(head, |h| h.1);
    let head = head.rsplit_once(':').filter(|(h, port)| !h.contains(':') && digits(port)).map_or(head, |h| h.0);
    let host = head.trim_matches('.');
    let labels: Vec<&str> = host.split('.').collect();
    // T80.18: a name of a host may hold any sign that is not ASCII: a picture, a mark of accent, one that is not seen.
    let named = labels.iter().all(|l| !l.is_empty() && l.chars().all(|c| c.is_alphanumeric() || !c.is_ascii() || c == '-' || c == '_'));
    // "1.5" is a number; four numbers are an address, and so is one number that reaches beyond this PC.
    let number = labels.iter().all(|l| digits(l));
    let far = number && labels.len() == 1 && host.parse::<u64>().map_or(true, |n| n >= 1 << 24);
    let ip = number && labels.len() == 4 || far || host.strip_prefix("0x").is_some_and(|h| !h.is_empty() && h.bytes().all(|b| b.is_ascii_hexdigit()));
    let dotted = named && labels.len() >= 2 && !(number && labels.len() < 4 && cut == word.len());
    let encoded = head.as_bytes().windows(3).any(|w| w[0] == b'%' && w[1].is_ascii_hexdigit() && w[2].is_ascii_hexdigit());
    let reached = head.starts_with('[')
        || ip && (alone || cut < word.len())
        || host == "localhost" && (alone || cut < word.len())
        || (dotted || encoded) && (alone || cut < word.len())
        // One word with a slash in it; "24/7" is no more than a number.
        || alone && first.contains(['/', '\\']) && !number;
    if reached {
        Typed::Address(web(&text))
    } else {
        Typed::Search
    }
}

/// The address a text would open in an address bar, as "host/path"; `None`: the words are a search.
pub(super) fn address(text: &str) -> Option<String> {
    match typed(text) {
        Typed::Search => None,
        Typed::Address(address) => Some(address),
        Typed::Forbidden => Some(as_read(text)),
    }
}

/// Whether the person said this address: the whole of it, not a part of a longer one.
pub(super) fn said_address(request: &str, wanted: &str) -> bool {
    // "kaspi точка kz" is how it is said aloud.
    let request = request.to_lowercase().replace(" точка ", ".").replace(" dot ", ".").replace(" нүкте ", ".");
    request
        .split(|c: char| c.is_whitespace() || "«»\"'“”(),;!<>".contains(c))
        .filter_map(|word| address(word.trim_end_matches(['.', ':', '?'])))
        .any(|said| said == wanted)
}

// ---- T80.7 p.9: a site the person named ----------------------------------------------------------------------------

/// Sites whose names are not written as they are said: the names, and the hosts that are that site.
const SITES: &[(&[&str], &[&str])] = &[
    (&["youtube", "ютуб", "ютюб", "ютьюб"], &["youtube.com", "youtu.be"]),
    (&["github", "гитхаб"], &["github.com"]),
    (&["google", "гугл", "загугли"], &["google.com", "google.kz", "google.ru"]),
    (&["gmail", "гмейл", "гмайл", "джимейл", "гугл почта", "почта гугл"], &["gmail.com", "mail.google.com"]),
    (&["wikipedia", "википедия"], &["wikipedia.org"]),
    (&["yandex", "яндекс"], &["yandex.ru", "yandex.kz", "yandex.com", "ya.ru"]),
    (&["vk", "вк", "вконтакте"], &["vk.com"]),
    (&["instagram", "инстаграм", "инста"], &["instagram.com"]),
    (&["facebook", "фейсбук"], &["facebook.com"]),
    (&["telegram", "телеграм", "телеграмм"], &["web.telegram.org", "telegram.org"]),
    (&["whatsapp", "ватсап", "вотсап", "уотсап"], &["web.whatsapp.com", "whatsapp.com"]),
    (&["twitter", "твиттер"], &["x.com", "twitter.com"]),
    (&["tiktok", "тикток"], &["tiktok.com"]),
    (&["chatgpt", "чатгпт"], &["chatgpt.com"]),
    (&["linkedin", "линкедин"], &["linkedin.com"]),
    (&["spotify", "спотифай"], &["spotify.com", "open.spotify.com"]),
    (&["reddit", "реддит"], &["reddit.com"]),
    (&["netflix", "нетфликс"], &["netflix.com"]),
    (&["twitch", "твич"], &["twitch.tv"]),
    (&["amazon", "амазон"], &["amazon.com"]),
    (&["aliexpress", "алиэкспресс"], &["aliexpress.com", "aliexpress.ru"]),
    (&["wildberries", "вайлдберриз", "вайлдберис"], &["wildberries.kz", "wildberries.ru"]),
    (&["2gis", "2гис", "дубльгис"], &["2gis.kz", "2gis.ru", "2gis.com"]),
    (&["kaspi", "каспи"], &["kaspi.kz"]),
    (&["kolesa", "колеса"], &["kolesa.kz"]),
    (&["krisha", "крыша"], &["krisha.kz"]),
    (&["egov", "егов"], &["egov.kz"]),
    (&["olx", "олх"], &["olx.kz"]),
    (&["ozon", "озон"], &["ozon.kz", "ozon.ru"]),
    // The world.
    (&["apple", "эпл"], &["apple.com"]),
    (&["microsoft", "майкрософт"], &["microsoft.com"]),
    (&["outlook", "аутлук"], &["outlook.com", "outlook.live.com"]),
    (&["zoom", "зум"], &["zoom.us", "zoom.com"]),
    (&["discord", "дискорд"], &["discord.com"]),
    (&["pinterest", "пинтерест"], &["pinterest.com"]),
    (&["ebay", "ибей"], &["ebay.com"]),
    (&["stackoverflow", "stack overflow", "стаковерфлоу", "стак оверфлоу"], &["stackoverflow.com"]),
    (&["figma", "фигма"], &["figma.com"]),
    (&["notion", "ноушен"], &["notion.so", "notion.com"]),
    (&["canva", "канва"], &["canva.com"]),
    (&["dropbox", "дропбокс"], &["dropbox.com"]),
    (&["booking", "букинг"], &["booking.com"]),
    (&["airbnb", "эйрбнб"], &["airbnb.com", "airbnb.ru"]),
    (&["bbc", "би би си"], &["bbc.com"]),
    (&["steam", "стим"], &["store.steampowered.com", "steamcommunity.com"]),
    (&["deepl", "дипл"], &["deepl.com"]),
    (&["google translate", "google переводчик", "гугл переводчик"], &["translate.google.com"]),
    (&["google maps", "google карты", "гугл карты"], &["maps.google.com"]),
    (&["google drive", "google диск", "гугл диск"], &["drive.google.com"]),
    // Russia.
    (&["mail ru", "мейл ру", "майл ру"], &["mail.ru", "e.mail.ru"]),
    (&["одноклассники", "odnoklassniki"], &["ok.ru"]),
    (&["dzen", "дзен"], &["dzen.ru"]),
    (&["rutube", "рутуб"], &["rutube.ru"]),
    (&["habr", "хабр"], &["habr.com"]),
    (&["avito", "авито"], &["avito.ru"]),
    (&["yandex market", "яндекс маркет"], &["market.yandex.ru", "market.yandex.kz"]),
    (&["kinopoisk", "кинопоиск"], &["kinopoisk.ru"]),
    (&["gosuslugi", "госуслуги"], &["gosuslugi.ru"]),
    (&["sberbank", "сбербанк", "сбер"], &["sberbank.ru"]),
    (&["tbank", "тбанк", "тинькофф"], &["tbank.ru", "tinkoff.ru"]),
    (&["headhunter", "хедхантер"], &["hh.kz", "hh.ru"]),
    (&["lamoda", "ламода"], &["lamoda.kz", "lamoda.ru"]),
    (&["dns shop", "днс шоп"], &["dns-shop.kz", "dns-shop.ru"]),
    // Kazakhstan.
    (&["halyk", "halyk bank", "халык", "халык банк", "халык банка"], &["halykbank.kz"]),
    (&["homebank", "хоумбанк"], &["homebank.kz"]),
    (&["technodom", "технодом"], &["technodom.kz"]),
    (&["sulpak", "сулпак"], &["sulpak.kz"]),
    (&["forte bank", "форте банк"], &["forte.kz"]),
    (&["kazpost", "казпочта", "қазпошта"], &["post.kz"]),
    (&["enbek", "енбек", "еңбек кз"], &["enbek.kz"]),
    (&["tengrinews", "тенгриньюс"], &["tengrinews.kz"]),
    (&["nur kz", "нур кз"], &["nur.kz"]),
    (&["air astana", "эйр астана"], &["airastana.com"]),
    (&["beeline", "билайн"], &["beeline.kz"]),
    (&["aviata", "авиата"], &["aviata.kz"]),
];

/// The endings of the cases of Russian and Kazakh that a name may carry: "на ютубе", "ютубты".
const ENDINGS: &[&str] = &[
    "ами", "ями", "нан", "нен", "дан", "ден", "тан", "тен", "ой", "ей", "ом", "ем", "ах", "ях", "ов", "ты", "ды", "ні", "ны", "ді", "ті", "ға", "ге", "қа", "ке", "да", "де", "та", "те", "а", "я", "у", "ю", "е", "и", "ы",
];
/// The parts before the name of a host that are the site itself, besides two letters of a language.
const SAME_SITE: &[&str] = &["m", "mobile"];

/// A word in Latin letters, the way sites write Russian and Kazakh words.
fn latin(word: &str) -> String {
    let mut out = String::new();
    for c in word.chars() {
        let as_latin = match c {
            'а' | 'ә' => "a", 'б' => "b", 'в' => "v", 'г' | 'ғ' => "g", 'д' => "d", 'е' | 'ё' | 'э' => "e", 'ж' => "zh", 'з' => "z", 'и' | 'і' => "i", 'й' => "y",
            'к' | 'қ' => "k", 'л' => "l", 'м' => "m", 'н' | 'ң' => "n", 'о' | 'ө' => "o", 'п' => "p", 'р' => "r", 'с' => "s", 'т' => "t", 'у' | 'ұ' | 'ү' => "u",
            'ф' => "f", 'х' | 'һ' => "h", 'ц' => "ts", 'ч' => "ch", 'ш' => "sh", 'щ' => "sch", 'ы' => "y", 'ю' => "yu", 'я' => "ya", 'ъ' | 'ь' | '-' | ' ' => "",
            other => {
                out.push(other);
                continue;
            }
        };
        out.push_str(as_latin);
    }
    out.replace("kh", "h").replace('x', "ks")
}

/// The words of a request as they may name a site: an address written out is not one of them (`said_address`).
fn site_words(request: &str) -> Vec<String> {
    let mut spaced = String::new();
    let mut cjk = false;
    for c in request.to_lowercase().replace('ё', "е").chars() {
        // Chinese and Japanese put no space between a verb and a name.
        let now = ('\u{3040}'..='\u{9fff}').contains(&c);
        if now != cjk {
            spaced.push(' ');
        }
        cjk = now;
        spaced.push(c);
    }
    spaced
        .split(|c: char| c.is_whitespace() || "«»\"'“”(),;:!?<>。，".contains(c))
        .map(|w| w.trim_matches(['.', '-']).to_string())
        .filter(|w| !w.is_empty() && !w.contains(['.', '@', '/']))
        .collect()
}

/// The ways one to three words in a row may be the name of a site, in Latin letters, with where they stand.
fn site_names(words: &[String]) -> Vec<(usize, usize, String)> {
    let mut all = Vec::new();
    for from in 0..words.len() {
        for many in 1..=3.min(words.len() - from) {
            let joined = words[from..from + many].concat();
            all.push((from, many, latin(&joined)));
            if joined.is_ascii() {
                continue;
            }
            for ending in ENDINGS {
                if let Some(stem) = joined.strip_suffix(ending).filter(|s| s.chars().count() >= 3) {
                    // "колесу" is "колеса", "википедию" is "википедия".
                    for whole in ["", "а", "я"] {
                        all.push((from, many, latin(&format!("{stem}{whole}"))));
                    }
                }
            }
        }
    }
    all
}

/// The names of the list that the request says, each with its hosts.
fn known_sites(names: &[(usize, usize, String)]) -> impl Iterator<Item = &'static [&'static str]> + '_ {
    SITES.iter().filter(move |(forms, _)| {
        forms.iter().any(|form| {
            let form = latin(form);
            // A form with an ending of its own ("гугл почта") is compared the same way as the words.
            names.iter().any(|n| n.2 == form)
        })
    }).map(|(_, hosts)| *hosts)
}

fn names_known_site(request: &str) -> bool {
    known_sites(&site_names(&site_words(request))).next().is_some()
}

/// Whether the request names the site of this address (`wanted` as `address` gives it) by a name of the list, on a host
/// of that site. What follows the host must be short or said too. A site that is not in the list is named only by its
/// address said whole (`said_address`, T80.15): no likeness of letters, and no word that happens to stand beside "open".
pub(super) fn named_site(request: &str, wanted: &str) -> bool {
    if wanted.contains("://") {
        return false;
    }
    let (host, tail) = wanted.split_at(wanted.find(['/', '?', '#']).unwrap_or(wanted.len()));
    if host.contains(['@', ':']) {
        return false;
    }
    let tail = tail.trim_matches('/');
    let short = tail.chars().count() <= 12 && !tail.contains(['?', '#', '=', '&', '%', '.']);
    let said = plain(request);
    let spoken = || tail.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).all(|w| said.contains(&format!(" {w} ")));
    if !short && !spoken() {
        return false;
    }
    let names = site_names(&site_words(request));
    let own = |sub: &str| SAME_SITE.contains(&sub) || sub.len() == 2 && sub.bytes().all(|b| b.is_ascii_alphabetic());
    let is_host = |known: &str| host == known || host.strip_suffix(known).and_then(|s| s.strip_suffix('.')).is_some_and(own);
    let found = known_sites(&names).any(|hosts| hosts.iter().any(|h| is_host(h)));
    found
}
// ---- T80.7 p.3: a window that shows a payment ----------------------------------------------------------------------

/// What is written where something is about to be paid.
const DUE: &[&str] = &[
    "к оплате", "сумма оплаты", "сумма платежа", "total due", "amount due", "order total", "amount to pay", "total to pay", "payment amount", "төлеуге", "төлем сомасы", "zu zahlen",
    "à payer", "a pagar", "应付", "お支払い金額", "المبلغ المستحق", "देय राशि",
];
/// The names of the fields of a card.
const CARD: &[&str] = &[
    "номер карты", "card number", "карта нөмірі", "картаның нөмірі", "cvv", "cvc", "срок действия карты", "card expir", "kartennummer", "numéro de carte",
    "número de tarjeta", "número do cartão", "卡号", "カード番号", "رقم البطاقة", "कार्ड नंबर",
];
const CURRENCY_SIGNS: &[char] = &['₸', '₽', '$', '€', '£', '¥', '₹', '₩', '₺'];
const CURRENCY_WORDS: &[&str] = &["тг", "тенге", "теңге", "руб", "kzt", "usd", "eur", "rub", "gbp", "元", "円"];
/// A button that only goes on or agrees: its name says nothing of what it does.
const ONWARD: &[&str] = &[
    "далее", "дальше", "продолж", "=next", "continue", "proceed", "=ok", "=ок", "=да", "=yes", "=done", "готово", "подтверд", "=confirm", "жалғастыр", "келесі", "=weiter",
    "=suivant", "continuer", "=siguiente", "continuar", "próximo", "avançar", "下一步", "继续", "次へ", "続行", "التالي", "متابعة", "अगला",
];

/// A number of a card as it is shown: four groups of four, dots before the last four, or 13 to 19 digits whose check digit
/// is that of a card (a barcode or an order number mostly is not).
fn card_number(text: &str) -> bool {
    let groups: Vec<&str> = text.split([' ', '\u{00a0}', '-']).filter(|g| !g.is_empty()).collect();
    let four = |g: &&str| g.len() == 4 && g.bytes().all(|b| b.is_ascii_digit());
    let hidden = |g: &&str| g.chars().count() >= 2 && g.chars().all(|c| matches!(c, '•' | '*' | '●'));
    if groups.windows(4).any(|w| w.iter().all(four)) || groups.windows(2).any(|w| hidden(&w[0]) && four(&w[1])) {
        return true;
    }
    let luhn = |digits: &[u32]| {
        let sum: u32 = digits.iter().rev().enumerate().map(|(i, &d)| if i % 2 == 1 { d * 2 - if d > 4 { 9 } else { 0 } } else { d }).sum();
        sum % 10 == 0
    };
    text.split(|c: char| !c.is_ascii_digit()).any(|run| {
        let digits: Vec<u32> = run.chars().filter_map(|c| c.to_digit(10)).collect();
        (13..=19).contains(&digits.len()) && !text.contains('+') && luhn(&digits)
    })
}
fn sum(text: &str) -> bool {
    text.chars().any(|c| c.is_ascii_digit())
        && (text.contains(CURRENCY_SIGNS) || text.to_lowercase().split(|c: char| !c.is_alphabetic()).any(|w| CURRENCY_WORDS.contains(&w)))
}

/// Whether a press of this button may pay: the window shows a payment. `button`: its role, name and place; `seen`: what the
/// window holds. A button that closes, goes back or searches pays nothing; a name that says nothing of its action counts.
pub(super) fn may_pay(role: &str, name: &str, at: Option<Rect>, seen: &[Seen]) -> bool {
    if !pressed(role) || cross(name) || closes(name) || any(&plain(name), HARMLESS) {
        return false;
    }
    let onward = unnamed(name) || any(&plain(name), ONWARD) || KINDS.iter().any(|k| any(&plain(name), k.button));
    // A link or a line of a menu with a name of its own goes where it says.
    if !matches!(role, "button" | "splitbutton") && !onward {
        return false;
    }
    // A button whose place is not known counts as beside every sum.
    let near = |r: Rect| {
        let centre = |r: Rect| (r.x + r.width / 2, r.y + r.height / 2);
        at.is_none_or(|at| {
            let ((x, y), (bx, by)) = (centre(r), centre(at));
            (x - bx).abs() <= 480 && (y - by).abs() <= 160
        })
    };
    seen.iter().any(|s| {
        let texts = [s.element.name.as_str(), s.value.as_deref().unwrap_or_default()];
        shows_payment(texts) || onward && near(s.element.rect) && texts.iter().any(|t| sum(t))
    })
}

/// T80.15: a question of the model that asks leave to pay. The PC asks that itself, on its card, when the button is
/// pressed.
pub(super) fn asks_to_pay(question: &str) -> bool {
    let words = plain(question);
    ["оплат", "плати", "списат", "pay", "төле"].iter().any(|w| words.contains(w))
}

fn shows_payment(texts: [&str; 2]) -> bool {
    texts.iter().any(|t| {
        let words = plain(t);
        any(&words, DUE) || any(&words, CARD) || card_number(t)
    })
}

/// Whether the window shows a payment at all: for Enter, which has no button of its own.
pub(super) fn payment_window(seen: &[Seen]) -> bool {
    seen.iter().any(|s| shows_payment([s.element.name.as_str(), s.value.as_deref().unwrap_or_default()]))
}

#[cfg(test)]
mod tests {
    use super::{asks_to_close, closes, enter, needs};

    fn press(request: &str, filled: bool, chat: bool, role: &str, name: &str) -> bool {
        super::press(request, filled, chat, role, name, "")
    }

    #[test]
    fn t808_a_button_without_a_name_needs_the_words_of_the_plan_and_of_the_request() {
        // The live run of 2027-01-01 in Edge: an unnamed button was pressed on the own will of the task.
        let pressed = |request: &str, name: &str, what: &str| super::press(request, false, false, "button", name, what);
        for name in ["", "  ", "\u{e711}", "+"] {
            assert!(!pressed("открой новости", name, ""), "{name:?}");
            assert!(!pressed("открой новости и прочитай", name, "gear at the top"), "{name:?}");
            // The request asks, and the plan does not say what it is.
            assert!(!pressed("нажми кнопку справа от поля", name, ""), "{name:?}");
        }
        for (request, what) in [
            ("нажми кнопку справа от поля", "the button right of the field"),
            ("нажми на шестерёнку", "gear icon"),
            ("добавь хлеб в список", "plus button to add"),
            ("включи следующий трек", "next track arrow"),
            ("open the three dots menu", "menu dots"),
        ] {
            assert!(pressed(request, "", what), "{request} / {what}");
        }
    }

    #[test]
    fn t808_a_close_button_is_known_and_so_is_the_wish_to_close() {
        for name in ["Закрыть", "Close", "×", "✕", "Dismiss", "关闭"] {
            assert!(closes(name), "{name}");
        }
        for name in ["Сохранить", "Не сейчас", "", "+"] {
            assert!(!closes(name), "{name}");
        }
        for request in ["закрой это окошко", "убери это сообщение", "close this popup", "нажми крестик и закрой", "关闭这个窗口"] {
            assert!(asks_to_close(request), "{request}");
        }
        for request in ["открой новости", "найди в поле слово ферма", "choose a city"] {
            assert!(!asks_to_close(request), "{request}");
        }
        assert!(needs("впиши своё имя", "Имя") && needs("заполни форму", "Город") && !needs("открой новости", "Имя"));
    }

    #[test]
    fn t808_a_button_that_finishes_a_form_needs_the_word_of_the_request() {
        // The live run of 2027-01-01: the task chose a city and a box, and pressed "Show the total" on its own.
        let asked = "выбери город Алматы и поставь галочку согласен";
        for name in ["Показать итог", "Готово", "Сохранить", "Отправить", "Submit", "OK", "Далее"] {
            assert!(!press(asked, true, false, "button", name), "{name}");
        }
        for name in ["Отмена", "Закрыть", "×", "Назад"] {
            assert!(press(asked, true, false, "button", name), "{name}");
        }
        // Nothing was filled: an ordinary button is pressed, a finishing one is not.
        assert!(press("включи следующий трек", false, false, "button", "Далее"));
        assert!(press("закрой это сообщение", false, false, "button", "OK"));
        assert!(!press("открой настройки", false, false, "button", "Сохранить"));
        assert!(!press("открой настройки", false, false, "link", "Отправить заявку"));
    }

    #[test]
    fn t808_what_the_request_asks_for_is_pressed() {
        for (request, name) in [
            ("нажми показать итог", "Показать итог"),
            ("посчитай, что вышло", "Показать итог"),
            ("заполни форму и отправь", "Отправить"),
            ("fill the form and submit it", "Submit"),
            ("впиши имя и сохрани", "Сохранить"),
            ("напиши хлеб в поле и нажми добавить", "Добавить"),
            ("добавь хлеб в список", "Добавить"),
            ("type hello and press Send", "Send"),
            ("закрой без сохранения", "Не сохранять"),
            ("заполни и нажми готово", "Готово"),
            ("填写表格并提交", "提交"),
            ("املأ النموذج ثم أرسل", "أرسل"),
            ("fülle das aus und speichere", "Speichern"),
        ] {
            assert!(press(request, true, false, "button", name), "{request} / {name}");
        }
        // Words that only begin like a finishing word.
        assert!(press("открой закладки", false, false, "menuitem", "Bookmarks"));
        assert!(press("напиши Асету привет", false, true, "button", "Отправить"));
    }

    #[test]
    fn t808_the_open_document_is_meant_only_when_it_is_said() {
        for yes in ["допиши в конце с новой строки: встреча", "напиши в этом окне две строчки", "замени всё на привет", "напиши здесь привет", "add to the note: milk", "write it here", "在这里写"] {
            assert!(super::here(yes), "{yes}");
        }
        for no in ["открой блокнот и напиши привет", "открой блокнот и напиши там: это проба", "open notepad and write hello", "напиши письмо о том, что там тутовник"] {
            assert!(!super::here(no), "{no}");
        }
    }

    #[test]
    fn t808_enter_in_a_form_needs_a_word_too() {
        for yes in ["впиши имя и нажми Enter", "найди в поле слово хлеб", "заполни и отправь", "создай здесь папку Архив"] {
            assert!(enter(yes), "{yes}");
        }
        for no in ["впиши в поле Ваше имя слово Проба", "выбери город Алматы и поставь галочку согласен", "type my name into the field"] {
            assert!(!enter(no), "{no}");
        }
    }
}
