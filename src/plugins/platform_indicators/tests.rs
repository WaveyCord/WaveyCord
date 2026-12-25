use super::presence::{Platforms, presences, sessions};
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
    let platforms = sessions(&list);
    assert_eq!(platforms["desktop"], "online");
    assert_eq!(platforms["mobile"], "idle");
    assert_eq!(platforms.len(), 2);
}
