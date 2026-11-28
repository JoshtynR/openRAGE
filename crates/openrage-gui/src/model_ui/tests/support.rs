use std::sync::atomic::AtomicBool;

use crate::test_env::Scratch;
use crate::{Index, Path};

/// A search index over a game folder of empty loose files with these paths.
pub(super) fn index_of(files: &[&str]) -> (Index, Scratch) {
    let dir = Scratch::new("model-ui-index");
    for file in files {
        dir.write(&format!("game/{file}"), b"x");
    }
    std::fs::create_dir_all(dir.path().join("index")).expect("index folder");
    let mut index = Index::open(&dir.path().join("index/search.db")).expect("index opens");
    let game = dir.path().join("game");
    index.update(&game, None, &AtomicBool::new(false), &mut |_| {}).expect("index builds");
    let _: &Path = &game;
    (index, dir)
}
