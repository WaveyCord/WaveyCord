use super::presence::{Known, Platforms, presences, sessions};
use serde_json::json;

#[test]
fn presences_are_found_wherever_an_event_has_them() {
    let mut found = Vec::new();
    presences(
        &json!({ "ops": [{ "items": [{ "member": {
            "user": { "id": "7" },
            "presence": { "user": { "id": "7" }, "client_status": { "web": "idle" } },
        } }] }], "friends": [{ "user_id": "8", "client_status": {} }] }),
        &mut found,
    );
    found.sort();
    let web = Platforms::from([("web".into(), "idle".into())]);
    assert_eq!(found, [(7, web), (8, Platforms::new())]);
}

#[test]
fn the_more_present_of_two_sessions_counts() {
    let session = |client: &str, status: &str| json!({ "status": status, "client_info": { "client": client } });
    let list = json!([
        session("desktop", "online"),
        session("desktop", "dnd"),
        session("mobile", "idle"),
        session("unknown", "online"),
    ]);
    let platforms = sessions(&list, None);
    assert_eq!(platforms["desktop"], "online");
    assert_eq!(platforms["mobile"], "idle");
    assert_eq!(platforms.len(), 2);
}

#[test]
fn this_client_is_on_a_desktop_even_when_invisible() {
    let list = json!([
        { "session_id": "a", "status": "invisible", "client_info": { "client": "unknown" } },
        { "session_id": "b", "status": "idle", "client_info": { "client": "web" } },
    ]);
    let platforms = sessions(&list, Some("a"));
    assert_eq!(platforms["desktop"], "invisible");
    assert_eq!(platforms["web"], "idle");
    assert_eq!(sessions(&json!([]), Some("a"))["desktop"], "invisible");
}

#[test]
fn a_phone_counts_with_any_status_unless_online_on_a_desktop() {
    let mut known = Known::default();
    let mut on = |person, list: &[(&str, &str)]| {
        let list = list
            .iter()
            .map(|(on, status)| (on.to_string(), status.to_string()));
        known.platforms.insert(person, list.collect());
    };
    on(1, &[("mobile", "idle")]);
    on(2, &[("mobile", "dnd"), ("desktop", "dnd")]);
    on(3, &[("mobile", "online"), ("desktop", "online")]);
    on(4, &[("desktop", "idle")]);
    on(5, &[("mobile", "idle")]);
    known.own = Some(5);
    let phones = (1..=6).filter(|&person| known.on_phone(person));
    assert_eq!(phones.collect::<Vec<_>>(), [1, 2]);
}
