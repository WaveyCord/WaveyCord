use super::note::content;
use crate::api::messages::Message;
use serde_json::json;

fn said(json: serde_json::Value) -> Option<String> {
    content(&Message { id: 7, json }).map(str::to_owned)
}

#[test]
fn what_a_message_says_is_found() {
    assert_eq!(said(json!({ "content": "Hi" })).unwrap(), "Hi");
    let forwarded = json!({
        "content": "", "message_snapshots": [{ "message": { "content": "Forwarded" } }],
    });
    assert_eq!(said(forwarded).unwrap(), "Forwarded");
    let stopped = json!({
        "content": "",
        "embeds": [{ "type": "rich", "description": "no" },
            { "type": "auto_moderation_message", "description": "Stopped" }],
    });
    assert_eq!(said(stopped).unwrap(), "Stopped");
    assert_eq!(said(json!({ "content": " ", "embeds": [] })), None);
}
