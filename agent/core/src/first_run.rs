//! T72.9: the starting actions are written in English (`shared/fixtures/actions.default.json`). At the first start of the
//! application they get their names in the language of the interface; an action the user has touched is never renamed.

use crate::model::ActionsFile;

/// Language codes in the order of the columns of `NAMES` (the same order as `tray_text::LANGUAGES`).
const ORDER: [&str; 11] = ["en", "zh", "hi", "es", "ar", "fr", "pt", "ru", "de", "ja", "kk"];

/// `(action id, [name per language of ORDER])`. The words are those of the presets of `shared/src/i18n` and of Windows
/// for its own programs.
const NAMES: [(&str, [&str; 11]); 9] = [
    ("media-play", ["Play / Pause", "播放 / 暂停", "चलाएँ / रोकें", "Reproducir / Pausa", "تشغيل / إيقاف مؤقت", "Lecture / Pause", "Reproduzir / Pausar", "Пауза / Воспроизведение", "Wiedergabe / Pause", "再生 / 一時停止", "Ойнату / Кідірту"]),
    ("media-next", ["Next track", "下一曲", "अगला ट्रैक", "Pista siguiente", "المقطع التالي", "Piste suivante", "Próxima faixa", "Следующий трек", "Nächster Titel", "次のトラック", "Келесі трек"]),
    ("media-prev", ["Previous track", "上一曲", "पिछला ट्रैक", "Pista anterior", "المقطع السابق", "Piste précédente", "Faixa anterior", "Предыдущий трек", "Vorheriger Titel", "前のトラック", "Алдыңғы трек"]),
    ("vol-up", ["Volume up", "调大音量", "आवाज़ बढ़ाएँ", "Subir volumen", "رفع الصوت", "Volume +", "Aumentar volume", "Громче", "Lauter", "音量を上げる", "Дыбысты көтеру"]),
    ("vol-down", ["Volume down", "调小音量", "आवाज़ घटाएँ", "Bajar volumen", "خفض الصوت", "Volume -", "Diminuir volume", "Тише", "Leiser", "音量を下げる", "Дыбысты азайту"]),
    ("vol-mute", ["Mute", "静音", "म्यूट", "Silenciar", "كتم الصوت", "Couper le son", "Silenciar", "Без звука", "Stummschalten", "ミュート", "Дыбысты өшіру"]),
    ("lock", ["Lock PC", "锁定电脑", "पीसी लॉक करें", "Bloquear PC", "قفل الحاسوب", "Verrouiller le PC", "Bloquear PC", "Заблокировать ПК", "PC sperren", "PC をロック", "ДК-ні бұғаттау"]),
    ("task-manager", ["Task Manager", "任务管理器", "टास्क मैनेजर", "Administrador de tareas", "إدارة المهام", "Gestionnaire des tâches", "Gerenciador de Tarefas", "Диспетчер задач", "Task-Manager", "タスク マネージャー", "Тапсырмалар диспетчері"]),
    ("notepad", ["Notepad", "记事本", "नोटपैड", "Bloc de notas", "المفكرة", "Bloc-notes", "Bloco de Notas", "Блокнот", "Editor", "メモ帳", "Блокнот"]),
];

/// The name of a starting action in `lang`; `None` for an action that is not one of them (and for GitHub, a brand).
pub fn localized_name(lang: &str, id: &str) -> Option<&'static str> {
    let column = ORDER.iter().position(|l| *l == lang)?;
    NAMES.iter().find(|(i, _)| *i == id).map(|(_, names)| names[column])
}

/// The starting actions of `actions` with the names of `lang`; `None` when nothing changes (English, or no starting action in it).
pub fn localize(actions: &ActionsFile, lang: &str) -> Option<ActionsFile> {
    let mut value = serde_json::to_value(actions).ok()?;
    let mut changed = false;
    for (id, action) in value.get_mut("actions")?.as_object_mut()? {
        let Some(name) = localized_name(lang, id) else { continue };
        if action.get("name").and_then(|n| n.as_str()) != Some(name) {
            action["name"] = serde_json::Value::String(name.to_string());
            changed = true;
        }
    }
    changed.then(|| serde_json::from_value(value).ok()).flatten()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::default_actions;

    #[test]
    fn english_changes_nothing_and_every_language_names_every_starting_action() {
        assert!(localize(&default_actions(), "en").is_none());
        assert!(localize(&default_actions(), "xx").is_none(), "an unknown language is English");
        for lang in crate::tray_text::LANGUAGES {
            for (id, _) in NAMES {
                let name = localized_name(lang, id).unwrap();
                assert!(!name.trim().is_empty() && name.chars().count() <= 64, "{lang} {id}");
            }
        }
        // The English names are exactly those of the file the starting actions come from.
        for (id, names) in NAMES {
            assert_eq!(default_actions().actions[id].name(), names[0], "{id}");
        }
    }

    #[test]
    fn russian_names_replace_the_starting_ones_only() {
        let mut actions = default_actions();
        let before = actions.actions["github"].name().to_string();
        let ru = localize(&actions, "ru").unwrap();
        assert_eq!(ru.actions["vol-mute"].name(), "Без звука");
        assert_eq!(ru.actions["media-next"].name(), "Следующий трек");
        assert_eq!(ru.actions["github"].name(), before, "a brand keeps its name");
        // Done once: the renamed file has nothing more to change.
        actions = ru;
        assert!(localize(&actions, "ru").is_none());
    }
}
