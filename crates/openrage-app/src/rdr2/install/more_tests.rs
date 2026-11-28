use super::*;

fn refusal(archive: &str, path: &str) -> String {
    check_named(archive, path).unwrap_err().to_string()
}

#[test]
fn a_file_known_only_by_its_hash_cannot_be_replaced_by_path() {
    let message = refusal("update_4.rpf", "hash/1A2B3C4D");
    assert!(message.starts_with("update_4.rpf/hash/1A2B3C4D: the real path of this file is not known"), "{message}");
    assert!(message.contains("`openrage rdr2-names <game folder>`"), "{message}");
    assert!(refusal("a.rpf", "HASH/x").starts_with("a.rpf/HASH/x:"), "case does not matter");
    assert!(refusal("a.rpf", "hash").starts_with("a.rpf/hash:"), "the folder itself as well");
}

#[test]
fn a_path_with_a_mount_prefix_cannot_be_replaced_by_path() {
    assert!(refusal("a.rpf", "pack:/x64/data/file.ymt").starts_with("a.rpf/pack:/x64/data/file.ymt:"));
    assert!(refusal("a.rpf", "x64/d:ata").contains("finds replacements by path"));
}

#[test]
fn ordinary_paths_are_accepted() {
    for path in ["x64/data/file.ymt", "hashes/file", "a/hash/b", ""] {
        assert!(check_named("a.rpf", path).is_ok(), "{path:?}");
    }
}

#[test]
fn a_change_with_nothing_reached_still_counts_as_a_change() {
    let stats = changed();
    assert!(stats.changed);
}

#[test]
fn the_names_of_created_entries_are_kept_beside_the_journal() {
    let file = names_file(Path::new("game/lml/replace"));
    assert_eq!(file, Path::new("game/lml/replace").join(".openrage").join("names.txt"));
}
