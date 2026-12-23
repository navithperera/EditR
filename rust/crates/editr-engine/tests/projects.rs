mod common;
use common::*;
use serde_json::json;
#[test]
fn project_index_is_incremental() {
    let v = Vault::open("", "approval");
    let folder = tempfile::tempdir().unwrap();
    let root = editr_core::platform::canonicalize(folder.path()).unwrap();
    let file = root.join("notes.md");
    std::fs::write(&file, "Meet in Halifax").unwrap();
    std::fs::write(root.join(".hidden.md"), "Halifax").unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(&root, root.join("loop")).unwrap();
    let scan = || call("projects index", json!({"path":root,"query":"Halifax"}));
    assert_eq!(scan()["changed"], 1);
    let second = scan();
    assert_eq!(second["changed"], 0);
    assert_eq!(second["hits"].as_array().unwrap().len(), 1);
    // A subfolder that can't be opened doesn't stop the others.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let locked = root.join("locked");
        std::fs::create_dir(&locked).unwrap();
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
        assert_eq!(scan()["hits"].as_array().unwrap().len(), 1);
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o700)).unwrap();
    }
    std::fs::write(&file, "Another city instead").unwrap();
    assert_eq!(scan()["hits"], json!([]));
    std::fs::remove_file(file).unwrap();
    assert_eq!(scan()["removed"], 1);
    assert!(fails("projects index", json!({"path":v.root})).contains("vault"));
    assert!(
        fails(
            "projects index",
            json!({"path":root,"_client":"device:test"})
        )
        .contains("desktop")
    );
}
