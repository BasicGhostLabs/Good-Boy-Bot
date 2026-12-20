use gb_data::Store;
use serde_json::json;

const A: &str = "700000000000000001";
const B: &str = "700000000000000002";

#[test]
fn one_server_moves_to_its_own_bot_and_nothing_else_goes_with_it() {
    let tmp = tempfile::tempdir().unwrap();
    let shared = Store::create(tmp.path().join("shared/eclipse.db")).unwrap();
    for g in [A, B] {
        shared.upsert_guild(g, &format!("server {g}")).unwrap();
        shared.set_module_enabled(g, "levels", true).unwrap();
        shared.config_set(g, "levels", "announce", &json!(format!("chan-{g}"))).unwrap();
        shared.data_set(g, "tickets", "ticket:1", &json!({ "n": 1, "g": g })).unwrap();
    }
    let b1 = shared.backup_save(A, 5, "me", "{\"roles\":[]}", 1, 2);
    let pack = shared.export_server(A, 10).unwrap();
    assert_eq!(pack["guild"], A);
    assert!(!pack.to_string().contains(B), "the other server's data stays behind");

    // the new bot already saw the server (and made a default or two): the move replaces that
    let own = Store::create(tmp.path().join("own/eclipse.db")).unwrap();
    own.upsert_guild(A, "server").unwrap();
    own.config_set(A, "levels", "announce", &json!("old")).unwrap();
    own.config_set(A, "music", "volume", &json!(5)).unwrap();
    let moved = own.import_server(A, &pack).unwrap();
    assert!(moved.rows >= 4, "{moved:?}");
    assert_eq!(own.config_get(A, "levels", "announce").unwrap(), Some(json!(format!("chan-{A}"))));
    assert_eq!(own.config_get(A, "music", "volume").unwrap(), None, "what the new bot had is replaced");
    assert!(own.module_enabled(A, "levels").unwrap());
    assert_eq!(own.data_get(A, "tickets", "ticket:1").unwrap(), Some(json!({ "n": 1, "g": A })));
    if let Ok(id) = b1 {
        assert!(own.backup(A, id).unwrap().is_some(), "row numbers are kept where they are free");
    }

    // a code made in another server is refused, and so is a package that is not one
    assert!(own.import_server(B, &pack).unwrap_err().contains("different server"));
    assert!(own.import_server(A, &json!({ "x": 1 })).is_err());
    // a package that sneaks in another server's rows never writes them
    let mut evil = pack.clone();
    evil["tables"]["module_config"]["rows"].as_array_mut().unwrap().push(json!([B, "levels", "x", "\"y\""]));
    own.import_server(A, &evil).unwrap();
    assert_eq!(own.config_get(B, "levels", "x").unwrap(), None);

    // the shared bot forgets the server once it moved, and keeps the other one
    assert!(shared.forget_server(A).unwrap() >= 4);
    assert_eq!(shared.config_get(A, "levels", "announce").unwrap(), None);
    assert_eq!(shared.config_get(B, "levels", "announce").unwrap(), Some(json!(format!("chan-{B}"))));
    assert_eq!(shared.export_server(A, 11).unwrap()["tables"], json!({}));
}
