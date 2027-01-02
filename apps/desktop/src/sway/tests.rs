use super::origin_in;

#[test]
fn finds_where_a_window_starts() {
    let window = serde_json::json!({
        "app_id": "me",
        "rect": { "x": 320, "y": 1080 },
        "window_rect": { "x": 2, "y": 3 },
    });
    let tree = serde_json::json!({ "nodes": [
            { "app_id": null, "nodes": [] },
            { "floating_nodes": [window] },
        ] });
    assert_eq!(origin_in(&tree, "me"), Some((322, 1083)));
    assert_eq!(origin_in(&tree, "you"), None);
}
