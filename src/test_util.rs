//! Shared helpers for the command tests. Test-only.

use std::path::Path;

/// Create a fresh `.tix` workspace with a file-based config so `oplog::commit`
/// can resolve `user.email` deterministically.
pub fn init_workspace() {
    let config = Path::new(".tix").join(".config");
    std::fs::create_dir_all(&config).expect("create .tix/.config");
    std::fs::write(config.join("user.email"), "tester@example.com").expect("set user.email");
    std::fs::write(config.join("user.name"), "Tester").expect("set user.name");
}

/// Parse a record's `log.jsonl` into one JSON value per op, in file order.
pub fn log_ops(id: &str) -> Vec<serde_json::Value> {
    let path = std::path::Path::new(".tix").join(id).join("log.jsonl");
    std::fs::read_to_string(path)
        .expect("log.jsonl should be readable")
        .lines()
        .map(|l| serde_json::from_str(l).expect("op line should be valid json"))
        .collect()
}

/// Assert the ops form a linear parent chain: the first is a root (`parent: []`)
/// and every later op's `parent` is the previous op's `id`. Checks linkage only,
/// not that each id is a valid content hash (that is integrity, ticket #9).
pub fn assert_chain(ops: &[serde_json::Value]) {
    assert_eq!(ops[0]["parent"], serde_json::json!([]), "first op should be a root");
    for i in 1..ops.len() {
        let prev_id = ops[i - 1]["id"].as_str().expect("op id should be a string");
        assert_eq!(
            ops[i]["parent"],
            serde_json::json!([prev_id]),
            "op {i} parent should be the previous op's id",
        );
    }
}
