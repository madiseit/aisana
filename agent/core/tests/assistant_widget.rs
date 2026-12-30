//! M48 (T48.6): the `assistant` widget, `display.assistant` and `display.faceGlow` (DATA_MODEL.md 3.1, 3.2 rule 13).

use aisana_core::config::{default_actions, default_layout};
use aisana_core::model::LayoutFile;
use aisana_core::state::{assistant_on, for_phone};
use aisana_core::validate::validate_layout;
use serde_json::{json, Value};

fn layout(pages: Value) -> LayoutFile {
    let base = serde_json::to_value(default_layout()).unwrap();
    serde_json::from_value(json!({ "version": 1, "grid": { "cols": 8, "rows": 5 }, "display": base["display"], "pages": pages })).unwrap()
}

fn assistant(id: &str, x: i32, y: i32, w: i32, h: i32) -> Value {
    json!({ "id": id, "kind": "assistant", "x": x, "y": y, "w": w, "h": h })
}

fn messages(pages: Value) -> Vec<String> {
    validate_layout(&layout(pages), &default_actions()).into_iter().map(|i| i.message).collect()
}

#[test]
fn only_the_four_sizes_are_allowed() {
    for w in 1..=5 {
        for h in 1..=5 {
            let ok = matches!((w, h), (2, 3) | (2, 4) | (3, 2) | (4, 2));
            let m = messages(json!([{ "id": "main", "name": "Main", "items": [assistant("a", 0, 0, w, h)] }]));
            assert_eq!(m.is_empty(), ok, "{w}x{h}: {m:?}");
        }
    }
}

#[test]
fn one_per_page_and_never_in_a_popup_group() {
    let two = messages(json!([{ "id": "main", "name": "Main", "items": [assistant("a", 0, 0, 3, 2), assistant("b", 4, 0, 3, 2)] }]));
    assert_eq!(two, ["One assistant per page"]);
    let pages = messages(json!([
        { "id": "main", "name": "Main", "items": [assistant("a", 0, 0, 3, 2)] },
        { "id": "two", "name": "Two", "items": [assistant("b", 0, 0, 3, 2)] },
    ]));
    assert!(pages.is_empty(), "one on each page is fine: {pages:?}");
    let popup = messages(json!([
        { "id": "main", "name": "Main", "items": [] },
        { "id": "grp", "name": "Group", "popup": true, "items": [assistant("a", 0, 0, 3, 2)] },
    ]));
    assert_eq!(popup, ["the assistant cannot be in a popup group"]);
}

#[test]
fn the_display_fields_read_and_write_and_an_unknown_glow_is_kept() {
    let mut l = layout(json!([{ "id": "main", "name": "Main", "items": [] }]));
    assert_eq!((l.display.assistant, l.display.face_glow.clone()), (None, None));
    assert!(l.display.assistant_on(), "absent = on");
    l.display.assistant = Some(false);
    l.display.face_glow = Some("sparkle".into());
    assert!(validate_layout(&l, &default_actions()).is_empty(), "an unknown glow reads as bright, not an error");
    let v = serde_json::to_value(&l).unwrap();
    assert_eq!((v["display"]["assistant"].clone(), v["display"]["faceGlow"].clone()), (json!(false), json!("sparkle")));
}

#[test]
fn the_phone_state_drops_voice_and_face_only_while_off() {
    let state = |assistant: Value| json!({ "layout": { "display": { "assistant": assistant } }, "voice": { "phase": "idle" }, "face": { "state": "idle" }, "sys": 1 });
    for (flag, on) in [(Value::Null, true), (json!(true), true), (json!(false), false)] {
        let s = state(flag.clone());
        assert_eq!(assistant_on(&s["layout"]), on, "{flag}");
        let phone = for_phone(s.clone());
        assert_eq!(phone["sys"], 1);
        if on {
            assert_eq!(phone, s);
        } else {
            assert_eq!((phone["voice"].clone(), phone["face"].clone()), (Value::Null, Value::Null));
        }
    }
}

/// T77.14: the names the window writes for the wallpapers of Glass (`agent/src/wallpapers.ts`) are taken and read back.
#[test]
fn t7714_the_stored_wallpapers_are_taken() {
    for name in ["aurora", "sunset", "ocean", "graphite", "album"] {
        let mut l = layout(json!([{ "id": "main", "name": "Main", "items": [] }]));
        l.display.wallpaper = Some(name.into());
        assert!(validate_layout(&l, &default_actions()).is_empty(), "{name}");
        let read: LayoutFile = serde_json::from_value(serde_json::to_value(&l).unwrap()).unwrap();
        assert_eq!(read.display.wallpaper.as_deref(), Some(name));
    }
}