use super::servers::ids;
use serde_json::json;

#[test]
fn servers_are_read_off_the_answer() {
    let servers = json!([{ "id": "7", "name": "A" }, { "id": "8" }]);
    assert_eq!(ids(&servers), Some(vec![7, 8]));
    assert_eq!(ids(&json!({ "message": "401: Unauthorized" })), None);
}
