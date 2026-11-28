//! `plugin.toml`: every rule the manifest check enforces, with the message it gives.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use openrage_plugins::manifest::{
    self, Action, ActionKind, CATEGORIES, FieldKind, FileType, Manifest, Tool, encode_tool_values, extension, matches,
    safe_relative, tool_vpath,
};
use openrage_plugins::{API_VERSION, GameId, Permission};

fn header() -> String {
    format!("id = \"demo\"\nname = \"Demo\"\nversion = \"1.0.0\"\napi = \"{API_VERSION}\"\n")
}

fn parse(extra: &str) -> anyhow::Result<Manifest> {
    Manifest::parse(&format!("{}{extra}", header()))
}

fn error(extra: &str) -> String {
    format!("{:#}", parse(extra).expect_err("the manifest should be rejected"))
}

fn error_of(text: &str) -> String {
    format!("{:#}", Manifest::parse(text).expect_err("the manifest should be rejected"))
}

fn action(extra: &str) -> String {
    format!("\n[[actions]]\nid = \"go\"\ntitle = \"Go\"\nextensions = [\"xyz\"]\n{extra}")
}

#[test]
fn a_minimal_manifest_has_the_defaults() {
    let m = parse("").unwrap();
    assert_eq!((m.id.as_str(), m.name.as_str(), m.version.as_str()), ("demo", "Demo", "1.0.0"));
    assert_eq!(m.wasm, "plugin.wasm");
    assert!(m.games.is_empty() && m.permissions.is_empty() && m.actions.is_empty() && m.tools.is_empty());
    assert!(m.description.is_empty() && m.license.is_empty() && m.homepage.is_empty() && m.authors.is_empty());
}

#[test]
fn all_optional_top_level_fields_are_read() {
    let m = parse(
        "description = \"D\"\nauthors = [\"A\", \"B\"]\nlicense = \"MIT\"\nhomepage = \"https://example.invalid\"\n\
         wasm = \"bin/p.wasm\"\ngames = [\"gta4\", \"rdr2\"]\npermissions = [\"read-game\", \"write-mods\"]\n",
    )
    .unwrap();
    assert_eq!(m.description, "D");
    assert_eq!(m.authors, ["A", "B"]);
    assert_eq!(m.license, "MIT");
    assert_eq!(m.homepage, "https://example.invalid");
    assert_eq!(m.wasm, "bin/p.wasm");
    assert_eq!(m.games, [GameId::Gta4, GameId::Rdr2]);
    assert_eq!(m.permissions, [Permission::ReadGame, Permission::WriteMods]);
}

#[test]
fn the_id_must_be_lowercase_letters_digits_and_dashes() {
    for bad in ["", "Demo", "has space", "under_score", "-dash", "dot.ted", "\u{e4}"] {
        let text = header().replace("id = \"demo\"", &format!("id = \"{bad}\""));
        let e = error_of(&text);
        assert!(e.contains("lowercase letters, digits and '-' (at most 64)"), "{bad:?}: {e}");
    }
    let long = "a".repeat(65);
    assert!(error_of(&header().replace("demo\"\nname", &format!("{long}\"\nname"))).contains("at most 64"));
    let ok = "a".repeat(64);
    assert!(Manifest::parse(&header().replace("demo\"\nname", &format!("{ok}\"\nname"))).is_ok());
    assert!(Manifest::parse(&header().replace("\"demo\"\nname", "\"a-1-b\"\nname")).is_ok());
}

#[test]
fn the_name_must_not_be_blank() {
    let e = error_of(&header().replace("name = \"Demo\"", "name = \"  \""));
    assert!(e.contains("name is empty"), "{e}");
}

#[test]
fn the_api_version_must_match_exactly() {
    let e = error_of(&header().replace(API_VERSION, "0.2"));
    assert!(e.contains(&format!("built for plugin API 0.2, this OpenRAGE has {API_VERSION}")), "{e}");
}

#[test]
fn the_component_must_be_a_wasm_file_inside_the_folder() {
    for bad in ["../x.wasm", "/abs.wasm", "a//b.wasm", "x.bin", "", "./x.wasm", "c:/x.wasm", "dir/"] {
        let e = error(&format!("wasm = \"{bad}\"\n"));
        assert!(e.contains("must be a .wasm file inside the plugin folder"), "{bad:?}: {e}");
    }
    assert!(parse("wasm = \"sub/dir/p.wasm\"\n").is_ok());
}

#[test]
fn unknown_keys_games_and_permissions_are_rejected() {
    assert!(error("surprise = 1\n").contains("surprise"));
    assert!(parse("games = [\"gta6\"]\n").is_err());
    assert!(parse("permissions = [\"network\"]\n").is_err());
    assert!(parse("[[actions]]\nid = \"a\"\ntitle = \"A\"\nextensions = [\"x\"]\nsurprise = 1\n").is_err());
}

#[test]
fn missing_required_keys_are_reported() {
    let e = error_of("id = \"demo\"\nname = \"Demo\"\napi = \"0.3\"\n");
    assert!(e.contains("version"), "{e}");
    assert!(Manifest::parse("this is = not toml [").is_err());
}

#[test]
fn file_types_need_known_categories_and_plain_extensions() {
    let ft = |body: &str| format!("[[file-types]]\n{body}\n");
    let e = error(&ft("extensions = [\"xyz\"]\nname = \"Thing\"\ncategory = \"pictures\""));
    assert!(e.contains("unknown category \"pictures\""), "{e}");
    assert!(e.contains(&CATEGORIES.join(", ")), "{e}");
    assert!(error(&ft("extensions = []\nname = \"Thing\"")).contains("extensions is empty"));
    assert!(error(&ft("extensions = [\"*\"]\nname = \"Thing\"")).contains("give it without the dot"));
    assert!(error(&ft("extensions = [\".xyz\"]\nname = \"Thing\"")).contains("give it without the dot"));
    assert!(error(&ft("extensions = [\"\"]\nname = \"Thing\"")).contains("give it without the dot"));
    assert!(error(&ft("extensions = [\"a b\"]\nname = \"Thing\"")).contains("give it without the dot"));
    let m = parse(&ft("extensions = [\"x_1\", \"Y2\"]\nname = \"Thing\"")).unwrap();
    assert_eq!(m.file_types[0].category, "file");
    for category in CATEGORIES {
        assert!(parse(&ft(&format!("extensions = [\"x\"]\nname = \"T\"\ncategory = \"{category}\""))).is_ok());
    }
}

#[test]
fn previews_may_use_the_wildcard_but_not_a_dot() {
    assert!(parse("[[preview]]\nextensions = [\"*\"]\n").is_ok());
    assert!(parse("[[preview]]\nextensions = [\"a\", \"b\"]\n").is_ok());
    assert!(error("[[preview]]\nextensions = []\n").contains("extensions is empty"));
    assert!(error("[[preview]]\nextensions = [\".ydr\"]\n").contains("give it without the dot"));
}

#[test]
fn actions_are_checked_one_by_one() {
    assert!(error(&action("").replace("id = \"go\"", "id = \"Go\"")).contains("action id \"Go\""));
    let twice = format!("{}{}", action(""), action(""));
    assert!(error(&twice).contains("action id \"go\" is used twice"));
    assert!(error(&action("").replace("[\"xyz\"]", "[]")).contains("extensions is empty"));
    assert!(error(&action("pick = [\"*\"]")).contains("give it without the dot"));
    assert!(error(&action("pick = [\"a.b\"]")).contains("give it without the dot"));
    let m = parse(&action("batch = true\npick = [\"png\"]\npick-title = \"Choose\"")).unwrap();
    let a: &Action = m.action("go").unwrap();
    assert!(a.batch);
    assert_eq!((a.pick.as_slice(), a.pick_title.as_str()), (&["png".to_owned()][..], "Choose"));
    assert_eq!(a.kind, ActionKind::Export);
    assert!(m.action("other").is_none());
}

#[test]
fn modifying_actions_need_the_write_permission() {
    let e = error(&action("kind = \"modify\""));
    assert!(e.contains("action \"go\" is of kind modify, which needs the write-mods permission"), "{e}");
    assert!(error(&format!("permissions = [\"read-game\"]\n{}", action("kind = \"modify\""))).contains("write-mods"));
    let m = parse(&format!("permissions = [\"write-mods\"]\n{}", action("kind = \"modify\""))).unwrap();
    assert_eq!(m.action("go").unwrap().kind, ActionKind::Modify);
    let m = parse(&action("kind = \"tool\"")).unwrap();
    assert_eq!(m.action("go").unwrap().kind, ActionKind::Tool);
}

fn tool(extra: &str) -> String {
    format!("\n[[tools]]\nid = \"conv\"\ntitle = \"Converter\"\n{extra}")
}

fn field(extra: &str) -> String {
    format!("[[tools.fields]]\nid = \"f\"\nlabel = \"F\"\n{extra}\n")
}

#[test]
fn tools_need_an_id_a_title_and_a_unique_name() {
    assert!(error(&tool("").replace("id = \"conv\"", "id = \"Conv\"")).contains("tool id \"Conv\""));
    assert!(error(&tool("").replace("Converter", " ")).contains("tool \"conv\" has no title"));
    assert!(error(&format!("{}{}", tool(""), tool(""))).contains("tool id \"conv\" is used twice"));
    let m = parse(&tool("description = \"Does it\"")).unwrap();
    let t: &Tool = m.tool("conv").unwrap();
    assert_eq!((t.title.as_str(), t.description.as_str()), ("Converter", "Does it"));
    assert!(m.tool("nope").is_none());
}

#[test]
fn a_tool_may_have_at_most_thirty_two_fields() {
    let many =
        |n: usize| -> String { (0..n).map(|i| format!("[[tools.fields]]\nid = \"f{i}\"\nlabel = \"F\"\n")).collect() };
    assert!(parse(&tool(&many(32))).is_ok());
    assert!(error(&tool(&many(33))).contains("more than 32 fields"));
}

#[test]
fn tool_fields_are_checked() {
    assert!(error(&tool(&field("").replace("id = \"f\"", "id = \"F f\""))).contains("field id \"F f\""));
    assert!(error(&tool(&format!("{}{}", field(""), field("")))).contains("field id \"f\" is used twice"));
    assert!(error(&tool(&field("kind = \"choice\""))).contains("choice field \"f\" has no choices"));
    assert!(
        error(&tool(&field("kind = \"choice\"\nchoices = [\"a\"]\ndefault = \"b\"")))
            .contains("is not one of its choices")
    );
    assert!(error(&tool(&field("kind = \"check\"\ndefault = \"yes\""))).contains("default must be true or false"));
    assert!(error(&tool(&field("choices = [\"a\"]"))).contains("only choice fields have choices"));
    assert!(error(&tool(&field("kind = \"check\"\nchoices = [\"a\"]"))).contains("only choice fields have choices"));
}

#[test]
fn field_starting_values_follow_the_kind() {
    let m = parse(&tool(
        "[[tools.fields]]\nid = \"t\"\nlabel = \"T\"\ndefault = \"hello\"\n\
         [[tools.fields]]\nid = \"t2\"\nlabel = \"T\"\n\
         [[tools.fields]]\nid = \"c\"\nlabel = \"C\"\nkind = \"choice\"\nchoices = [\"a\", \"b\"]\ndefault = \"b\"\n\
         [[tools.fields]]\nid = \"c2\"\nlabel = \"C\"\nkind = \"choice\"\nchoices = [\"a\", \"b\"]\n\
         [[tools.fields]]\nid = \"k\"\nlabel = \"K\"\nkind = \"check\"\ndefault = \"true\"\n\
         [[tools.fields]]\nid = \"k2\"\nlabel = \"K\"\nkind = \"check\"\n",
    ))
    .unwrap();
    let t = m.tool("conv").unwrap();
    let initial: Vec<String> = t.fields.iter().map(|f| f.initial()).collect();
    assert_eq!(initial, ["hello", "", "b", "a", "true", "false"]);
    let kinds: Vec<FieldKind> = t.fields.iter().map(|f| f.kind).collect();
    assert_eq!(
        kinds,
        [FieldKind::Text, FieldKind::Text, FieldKind::Choice, FieldKind::Choice, FieldKind::Check, FieldKind::Check]
    );
}

#[test]
fn tool_values_are_encoded_as_escaped_lines() {
    assert_eq!(tool_vpath("conv"), "tool:conv");
    assert!(encode_tool_values(&[]).is_empty());
    let one = encode_tool_values(&[("a".to_owned(), "x\r\ny".to_owned())]);
    assert_eq!(String::from_utf8(one).unwrap(), "a=x\\ny\n");
}

#[test]
fn games_decide_where_a_plugin_is_offered() {
    let all = parse("").unwrap();
    assert!(all.supports(None) && all.supports(Some(GameId::Gta4)));
    let some = parse("games = [\"rdr2\"]\n").unwrap();
    assert!(some.supports(Some(GameId::Rdr2)) && !some.supports(Some(GameId::Gta5)) && !some.supports(None));
    let names: Vec<&str> = [GameId::Gta5, GameId::Rdr2, GameId::Gta4].iter().map(|g| g.as_str()).collect();
    assert_eq!(names, ["gta5", "rdr2", "gta4"]);
}

#[test]
fn permissions_have_names_that_round_trip() {
    for p in Permission::ALL {
        assert_eq!(Permission::parse(p.as_str()), Some(p));
        assert_eq!(p.to_string(), p.as_str());
        assert!(!p.description().is_empty());
    }
    assert_eq!(Permission::parse("READ-GAME"), None);
    assert_eq!(Permission::parse(""), None);
    assert!(Permission::ReadGame < Permission::WriteMods);
}

#[test]
fn relative_paths_must_stay_inside_their_folder() {
    assert_eq!(safe_relative("a/b.wasm"), Some(PathBuf::from("a").join("b.wasm")));
    assert_eq!(safe_relative("a\\b"), Some(PathBuf::from("a").join("b")));
    for bad in ["", "/", "..", "a/..", "./a", "a//b", "a/b/", "c:x", "a\u{7}b", "a/\tb"] {
        assert_eq!(safe_relative(bad), None, "{bad:?}");
    }
}

#[test]
fn extensions_are_lowercase_and_come_from_the_last_dot_of_the_last_part() {
    assert_eq!(extension("a/B.YDR"), "ydr");
    assert_eq!(extension("x.tar.GZ"), "gz");
    assert_eq!(extension("a.b\\c"), "");
    assert_eq!(extension("noext"), "");
    assert_eq!(extension("trailing."), "");
    assert_eq!(extension(".hidden"), "hidden");
    assert_eq!(extension(""), "");
}

#[test]
fn extension_lists_match_names_and_the_wildcard_only_as_a_fallback() {
    let exts = vec!["ydr".to_owned(), "YTD".to_owned()];
    assert!(matches(&exts, "x.ytd", false));
    assert!(matches(&exts, "dir/x.YDR", false));
    assert!(!matches(&exts, "x.ydd", false));
    assert!(!matches(&exts, "ydr", false), "a name without a dot has no extension");
    let wild = vec!["*".to_owned()];
    assert!(!matches(&wild, "x.ydr", false));
    assert!(matches(&wild, "x.ydr", true));
    assert!(matches(&wild, "noext", true));
    assert!(!matches(&[], "x.ydr", true));
}

#[test]
fn file_types_expose_their_fields() {
    let m = parse("[[file-types]]\nextensions = [\"xyz\"]\nname = \"Thing\"\ncategory = \"data\"\n").unwrap();
    let t: &FileType = &m.file_types[0];
    assert_eq!(
        (t.name.as_str(), t.category.as_str(), t.extensions.as_slice()),
        ("Thing", "data", &["xyz".to_owned()][..])
    );
}

static COUNTER: AtomicUsize = AtomicUsize::new(0);

fn scratch() -> PathBuf {
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("plugins-manifest-{}-{n}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn a_manifest_is_loaded_from_a_plugin_folder() {
    let dir = scratch();
    fs::write(dir.join(manifest::FILE_NAME), header()).unwrap();
    assert_eq!(Manifest::load(&dir).unwrap().id, "demo");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_missing_manifest_names_the_file() {
    let dir = scratch();
    let e = format!("{:#}", Manifest::load(&dir).unwrap_err());
    assert!(e.contains("reading") && e.contains("plugin.toml"), "{e}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_bad_manifest_on_disk_names_the_file_too() {
    let dir = scratch();
    fs::write(dir.join(manifest::FILE_NAME), header().replace("demo", "BAD")).unwrap();
    let e = format!("{:#}", Manifest::load(&dir).unwrap_err());
    assert!(e.contains("plugin.toml") && e.contains("lowercase letters"), "{e}");
    let _ = fs::remove_dir_all(&dir);
}
