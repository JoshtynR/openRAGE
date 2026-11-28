use openrage_app::models::{self, is_model};

use crate::support::{Game, archive_with_resource};

fn error_of(game: &Game, vpath: &str) -> String {
    match models::load(&game.root, None, vpath) {
        Ok(_) => panic!("{vpath} loaded"),
        Err(e) => e.to_string(),
    }
}

fn game() -> Game {
    let game = Game::new();
    game.archive(
        "common.rpf",
        &[
            ("models/plain.ydr", b"not a resource"),
            ("models/notes.txt", b"text"),
            ("models/path.ynd", b"not a resource"),
        ],
    );
    game.put("models.rpf", &archive_with_resource("textures.ytd"));
    game.put("wrong.rpf", &archive_with_resource("fake.ydr"));
    game.put("loose/model.ydr", b"loose");
    game
}

#[test]
fn a_model_that_is_not_there_does_not_load() {
    let game = game();
    assert_eq!(error_of(&game, "common.rpf/models/missing.ydr"), "path not found: common.rpf/models/missing.ydr");
    assert_eq!(error_of(&game, "nowhere.rpf/models/a.ydr"), "path not found: nowhere.rpf/models/a.ydr");
}

#[test]
fn a_loose_file_is_not_a_model_inside_an_archive() {
    let game = game();
    assert_eq!(error_of(&game, "loose/model.ydr"), "loose/model.ydr is not a file inside an archive");
}

#[test]
fn a_file_that_is_not_a_resource_does_not_load() {
    let game = game();
    assert_eq!(error_of(&game, "common.rpf/models/plain.ydr"), "path not found: models/plain.ydr is not a resource");
    assert_eq!(error_of(&game, "common.rpf/models/path.ynd"), "path not found: models/path.ynd is not a resource");
}

#[test]
fn a_resource_of_another_kind_is_named_as_not_a_model() {
    let game = game();
    let e = error_of(&game, "models.rpf/textures.ytd");
    assert_eq!(e, "textures.ytd is not a model (.ydr, .yft, .ydd, .ypt, .ybn, .ynd, .yvr, .ywr)");
}

#[test]
fn a_resource_that_is_not_the_drawable_its_name_says_does_not_load() {
    let game = game();
    assert_eq!(error_of(&game, "wrong.rpf/fake.ydr"), "unsupported drawable resource version 13");
}

#[test]
fn only_known_model_extensions_are_models() {
    assert!(is_model("models.rpf/a.YDR"));
    assert!(!is_model("models.rpf/a.ytd"));
}
