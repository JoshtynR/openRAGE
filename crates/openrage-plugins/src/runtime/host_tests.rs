//! The checks a call's results go through and the sandbox's permission rules, without running a plugin.

use super::wit_host::Host as _;
use super::*;

fn limits() -> StoreLimits {
    StoreLimitsBuilder::new().memory_size(1000).instances(2).tables(3).memories(4).table_elements(10).build()
}

fn budget(left: usize) -> Budget {
    Budget { per_memory: limits(), left }
}

struct Files;

impl GameFiles for Files {
    fn game(&self) -> Option<GameId> {
        Some(GameId::Rdr2)
    }
    fn read(&self, vpath: &str) -> Result<Vec<u8>> {
        if vpath == "missing.bin" { bail!("{vpath}: gone") } else { Ok(vpath.as_bytes().to_vec()) }
    }
    fn list(&self, vpath: &str) -> Result<Vec<DirEntry>> {
        Ok(vec![DirEntry { name: format!("listing of {vpath:?}"), is_dir: true, size: 0 }])
    }
}

#[derive(Default)]
struct Spec {
    permissions: Vec<Permission>,
    may_write: bool,
    handed: Vec<String>,
}

fn ctx(spec: Spec) -> Ctx {
    Ctx {
        wasi: WasiCtxBuilder::new().build(),
        table: ResourceTable::new(),
        limits: budget(1 << 20),
        files: Arc::new(Files),
        permissions: spec.permissions,
        log: Vec::new(),
        may_write: spec.may_write,
        handed: spec.handed,
        writes: Vec::new(),
        written: 0,
    }
}

fn reader() -> Ctx {
    ctx(Spec { permissions: vec![Permission::ReadGame], ..Spec::default() })
}

fn writer() -> Ctx {
    ctx(Spec { permissions: vec![Permission::WriteMods], may_write: true, ..Spec::default() })
}

fn mesh(positions: usize, indices: &[u32]) -> Mesh {
    Mesh {
        part: String::new(),
        positions: vec![0.0; positions],
        normals: Vec::new(),
        uvs: Vec::new(),
        indices: indices.to_vec(),
        material: 0,
    }
}

fn material(image: Option<ImageView>) -> Material {
    Material { name: "m".into(), texture: String::new(), color: (1.0, 1.0, 1.0, 1.0), image }
}

fn model(meshes: Vec<Mesh>) -> Model {
    Model { meshes, materials: vec![material(None)] }
}

fn error_text<T>(r: Result<T>) -> String {
    format!("{:#}", r.err().expect("an error"))
}

#[test]
fn the_default_limits_are_a_gigabyte_and_a_minute() {
    let l = Limits::default();
    assert_eq!((l.memory, l.time), (1 << 30, Duration::from_secs(60)));
}

#[test]
fn level_names_are_for_people() {
    let names: Vec<&str> = [Level::Debug, Level::Info, Level::Warn, Level::Error].into_iter().map(level_name).collect();
    assert_eq!(names, ["debug", "info", "warning", "error"]);
}

#[test]
fn without_a_game_plugins_see_nothing() {
    assert_eq!(NoGame.game(), None);
    assert_eq!(error_text(NoGame.read("a")), "no game is open");
    assert_eq!(error_text(NoGame.list("")), "no game is open");
}

#[test]
fn the_optional_game_services_refuse_by_default() {
    assert_eq!(error_text(NoGame.model("a.ydr")), "a.ydr: models cannot be read here");
    assert_eq!(error_text(NoGame.texture("a.ytd", "tex")), "a.ytd: textures of tex cannot be read here");
    assert_eq!(error_text(NoGame.xml("a.ymt")), "a.ymt: metadata cannot be read here");
    assert_eq!(error_text(NoGame.build_model("t.ydr", &model(vec![]))), "t.ydr: models cannot be built here");
}

#[test]
fn the_memory_budget_is_shared_by_all_memories() {
    let mut b = budget(300);
    assert!(b.memory_growing(0, 200, None).unwrap());
    assert!(!b.memory_growing(200, 400, None).unwrap(), "only 100 bytes are left");
    assert!(b.memory_growing(200, 300, None).unwrap());
    assert!(!b.memory_growing(300, 301, None).unwrap());
    assert_eq!(b.left, 0);
}

#[test]
fn a_memory_over_its_own_limit_does_not_grow_or_use_the_budget() {
    let mut b = budget(1 << 20);
    assert!(!b.memory_growing(0, 2000, None).unwrap());
    assert_eq!(b.left, 1 << 20);
}

#[test]
fn shrinking_requests_cost_nothing() {
    let mut b = budget(10);
    assert!(b.memory_growing(500, 400, None).unwrap());
    assert_eq!(b.left, 10);
}

#[test]
fn tables_and_counts_follow_the_per_memory_limits() {
    let mut b = budget(10);
    assert!(b.table_growing(0, 10, None).unwrap());
    assert!(!b.table_growing(0, 11, None).unwrap());
    assert_eq!((b.instances(), b.tables(), b.memories()), (2, 3, 4));
}

#[test]
fn log_lines_are_limited_in_number_and_length() {
    let mut log = Vec::new();
    push_log(&mut log, Level::Info, "hello");
    assert_eq!((log[0].level, log[0].message.as_str()), (Level::Info, "hello"));
    push_log(&mut log, Level::Warn, &"x".repeat(MAX_LOG_LINE + 10));
    assert_eq!(log[1].message.chars().count(), MAX_LOG_LINE + 1);
    assert!(log[1].message.ends_with('…'));
    for _ in 0..MAX_LOG_LINES + 5 {
        push_log(&mut log, Level::Debug, "more");
    }
    assert_eq!(log.len(), MAX_LOG_LINES);
}

#[test]
fn a_long_line_is_cut_at_a_character_boundary() {
    let mut log = Vec::new();
    push_log(&mut log, Level::Info, &"\u{e4}".repeat(MAX_LOG_LINE));
    let message = &log[0].message;
    assert!(message.ends_with('…'));
    assert_eq!(message.chars().filter(|&c| c == '\u{e4}').count(), MAX_LOG_LINE / 2);
}

#[test]
fn a_timeout_is_explained_in_seconds() {
    let limits = Limits { memory: 1, time: Duration::from_secs(7) };
    let e = explain_trap(anyhow::Error::from(wasmtime::Trap::Interrupt), &limits);
    assert_eq!(e.to_string(), "the plugin took longer than 7 s and was stopped");
}

#[test]
fn a_crash_gets_a_hint_and_other_errors_pass_through() {
    let limits = Limits::default();
    let e = explain_trap(anyhow::Error::from(wasmtime::Trap::UnreachableCodeReached), &limits);
    assert_eq!(e.to_string(), "the plugin crashed (see its log)");
    let other = explain_trap(anyhow!("plain failure"), &limits);
    assert_eq!(other.to_string(), "plain failure");
}

#[test]
fn outputs_must_have_safe_distinct_names() {
    let file = |name: &str| OutputFile { name: name.into(), data: Vec::new() };
    assert!(check_outputs(&[]).is_ok());
    assert!(error_text(check_outputs(&[file("/abs")])).contains("returned a file named \"/abs\""));
    assert!(error_text(check_outputs(&[file("")])).contains("which is not allowed"));
    assert!(error_text(check_outputs(&[file("a"), file("b"), file("A")])).contains("returned \"A\" twice"));
}

#[test]
fn images_must_have_a_sane_size_and_matching_pixels() {
    let image = |w, h, n| Preview {
        info: Vec::new(),
        view: Some(View::Image(ImageView { width: w, height: h, rgba: vec![0; n] })),
    };
    assert!(check_preview(&image(1, 1, 4)).is_ok());
    assert!(error_text(check_preview(&image(0, 1, 0))).contains("image of 0×1 pixels"));
    assert!(error_text(check_preview(&image(1, 0, 0))).contains("image of 1×0 pixels"));
    assert!(error_text(check_preview(&image(16385, 1, 0))).contains("16385×1"));
    assert!(error_text(check_preview(&image(1, 16385, 0))).contains("1×16385"));
    assert!(error_text(check_preview(&image(1, 1, 5))).contains("does not match its pixels"));
}

#[test]
fn trees_list_parents_before_children() {
    let node = |parent| TreeNode { parent, label: "n".into(), value: String::new() };
    let tree = |nodes| Preview { info: Vec::new(), view: Some(View::Tree(nodes)) };
    assert!(check_preview(&tree(vec![node(None), node(Some(0)), node(Some(1)), node(None)])).is_ok());
    assert!(
        error_text(check_preview(&tree(vec![node(None), node(Some(1))]))).contains("node 1 comes before its parent")
    );
    assert!(error_text(check_preview(&tree(vec![node(Some(0))]))).contains("node 0"));
}

#[test]
fn table_rows_must_match_the_columns() {
    let table = |rows: Vec<Vec<String>>| Preview {
        info: Vec::new(),
        view: Some(View::Table(Table { columns: vec!["a".into(), "b".into()], rows })),
    };
    let cell = |s: &str| s.to_owned();
    assert!(check_preview(&table(vec![vec![cell("1"), cell("2")], vec![cell("3"), cell("4")]])).is_ok());
    assert!(check_preview(&table(vec![])).is_ok());
    assert!(error_text(check_preview(&table(vec![vec![cell("1")]]))).contains("rows of the wrong length"));
}

#[test]
fn text_and_empty_previews_are_always_fine() {
    assert!(check_preview(&Preview { info: Vec::new(), view: None }).is_ok());
    assert!(check_preview(&Preview { info: Vec::new(), view: Some(View::Text("x".into())) }).is_ok());
}

#[test]
fn a_model_must_fit_together() {
    assert!(check_model(&model(vec![mesh(9, &[0, 1, 2])])).is_ok());
    assert!(check_model(&model(vec![])).is_ok());
    for (what, bad) in [
        ("positions not in threes", mesh(8, &[])),
        ("an index past the last vertex", mesh(9, &[0, 1, 3])),
        ("triangles not in threes", mesh(9, &[0, 1])),
    ] {
        let e = error_text(check_model(&model(vec![mesh(9, &[0, 1, 2]), bad])));
        assert!(e.contains("mesh 1 does not fit together"), "{what}: {e}");
    }
}

#[test]
fn normals_and_uvs_need_one_entry_per_vertex() {
    let mut m = mesh(9, &[0, 1, 2]);
    m.normals = vec![0.0; 9];
    m.uvs = vec![0.0; 6];
    assert!(check_model(&model(vec![m.clone()])).is_ok());
    m.normals = vec![0.0; 6];
    assert!(check_model(&model(vec![m.clone()])).is_err());
    m.normals = Vec::new();
    m.uvs = vec![0.0; 5];
    assert!(check_model(&model(vec![m])).is_err());
}

#[test]
fn a_mesh_needs_an_existing_material() {
    let mut m = mesh(9, &[0, 1, 2]);
    m.material = 1;
    assert!(check_model(&model(vec![m])).is_err());
}

#[test]
fn the_texture_of_a_material_is_checked_like_an_image() {
    let with = |w, h, n| Model {
        meshes: Vec::new(),
        materials: vec![material(Some(ImageView { width: w, height: h, rgba: vec![0; n] }))],
    };
    assert!(check_model(&with(1, 1, 4)).is_ok());
    for bad in [with(0, 1, 0), with(1, 0, 0), with(16385, 1, 0), with(1, 16385, 0), with(1, 1, 3)] {
        assert!(error_text(check_model(&bad)).contains("texture whose size does not match its pixels"));
    }
}

#[test]
fn a_model_is_checked_when_it_is_the_preview() {
    let bad = Preview { info: Vec::new(), view: Some(View::Model(model(vec![mesh(8, &[])]))) };
    assert!(check_preview(&bad).is_err());
    let good = Preview { info: Vec::new(), view: Some(View::Model(model(vec![mesh(9, &[0, 1, 2])]))) };
    assert!(check_preview(&good).is_ok());
}

#[test]
fn vpaths_are_normalised_and_must_not_start_with_a_separator() {
    assert_eq!(checked_vpath("a/b").unwrap(), "a/b");
    assert_eq!(checked_vpath("a\\b\\c.rpf\\d").unwrap(), "a/b/c.rpf/d");
    assert_eq!(checked_vpath("dir/").unwrap(), "dir/");
    for bad in ["/a", "\\a", "a/./b", "a//b", "a:b"] {
        assert!(checked_vpath(bad).is_err(), "{bad}");
    }
    assert!(checked_vpath("../x").unwrap_err().contains("is not a path inside the game folder"));
}

#[test]
fn a_plugin_reads_what_it_was_handed_without_a_permission() {
    let c = ctx(Spec { handed: vec!["x64a.rpf/a.ydr".into()], ..Spec::default() });
    assert_eq!(c.readable("X64A.rpf\\A.YDR").unwrap(), "X64A.rpf/A.YDR");
    let e = c.readable("x64a.rpf/other.ydr").unwrap_err();
    assert!(e.contains("permission read-game is needed"), "{e}");
}

#[test]
fn reading_needs_the_read_game_permission_otherwise() {
    assert_eq!(reader().readable("any/file.bin").unwrap(), "any/file.bin");
    assert!(reader().readable("../escape").is_err());
    assert!(ctx(Spec::default()).readable("../escape").unwrap_err().contains("not a path inside the game folder"));
}

#[test]
fn requiring_a_permission_names_it() {
    let c = ctx(Spec::default());
    assert_eq!(
        c.require(Permission::WriteMods).unwrap_err(),
        "permission write-mods is needed (add it to plugin.toml; the user grants it)"
    );
    assert!(reader().require(Permission::ReadGame).is_ok());
}

#[test]
fn the_host_tells_which_game_is_open() {
    assert_eq!(reader().current_game(), Game::Rdr2);
    let mut none = ctx(Spec::default());
    none.files = Arc::new(NoGame);
    assert_eq!(none.current_game(), Game::Other);
}

#[test]
fn read_file_goes_through_the_game_and_reports_its_errors() {
    let mut c = reader();
    assert_eq!(c.read_file("a/b.bin".into()).unwrap(), b"a/b.bin");
    assert_eq!(c.read_file("missing.bin".into()).unwrap_err(), "missing.bin: gone");
    assert!(c.read_file("../x".into()).is_err());
    assert!(ctx(Spec::default()).read_file("a".into()).unwrap_err().contains("read-game"));
}

#[test]
fn the_optional_services_report_that_the_game_cannot_provide_them() {
    let mut c = reader();
    assert_eq!(c.load_model("a.ydr".into()).unwrap_err(), "a.ydr: models cannot be read here");
    assert_eq!(c.load_texture("a.ytd".into(), "t".into()).unwrap_err(), "a.ytd: textures of t cannot be read here");
    assert_eq!(c.load_xml("a.ymt".into()).unwrap_err(), "a.ymt: metadata cannot be read here");
    assert_eq!(c.build_model("t.ydr".into(), model(vec![])).unwrap_err(), "t.ydr: models cannot be built here");
}

#[test]
fn build_model_checks_the_model_before_handing_it_on() {
    let mut c = reader();
    let e = c.build_model("t.ydr".into(), model(vec![mesh(8, &[])])).unwrap_err();
    assert!(e.contains("does not fit together"), "{e}");
}

#[test]
fn list_dir_needs_the_permission_and_accepts_the_game_folder() {
    let mut c = reader();
    assert_eq!(c.list_dir(String::new()).unwrap()[0].name, "listing of \"\"");
    assert_eq!(c.list_dir("/".into()).unwrap()[0].name, "listing of \"\"");
    assert_eq!(c.list_dir("a\\b".into()).unwrap()[0].name, "listing of \"a/b\"");
    assert!(c.list_dir("../up".into()).is_err());
    assert!(ctx(Spec::default()).list_dir(String::new()).unwrap_err().contains("read-game"));
}

#[test]
fn plugin_log_lines_are_collected_with_their_level() {
    let mut c = reader();
    c.log(Level::Error, "boom".into());
    assert_eq!((c.log[0].level, c.log[0].message.as_str()), (Level::Error, "boom"));
}

#[test]
fn writing_needs_the_permission_and_a_modify_action() {
    let mut c = ctx(Spec { may_write: true, ..Spec::default() });
    assert!(c.write_mod_file("a".into(), vec![1]).unwrap_err().contains("write-mods"));
    let mut c = ctx(Spec { permissions: vec![Permission::WriteMods], ..Spec::default() });
    assert!(c.write_mod_file("a".into(), vec![1]).unwrap_err().contains("only be changed in actions of kind"));
    assert!(c.writes.is_empty());
}

#[test]
fn writes_are_collected_and_the_last_content_of_a_path_wins() {
    let mut c = writer();
    c.write_mod_file("x64a.rpf\\a.txt".into(), vec![1, 2, 3]).unwrap();
    c.write_mod_file("b.txt".into(), vec![9]).unwrap();
    c.write_mod_file("X64A.rpf/A.TXT".into(), vec![7, 7]).unwrap();
    let got: Vec<(&str, &[u8])> = c.writes.iter().map(|w| (w.vpath.as_str(), w.data.as_slice())).collect();
    assert_eq!(got, [("b.txt", &[9][..]), ("X64A.rpf/A.TXT", &[7, 7][..])]);
    assert_eq!(c.written, 3);
}

#[test]
fn writing_to_a_path_outside_the_game_is_refused() {
    let mut c = writer();
    assert!(c.write_mod_file("../evil".into(), vec![1]).unwrap_err().contains("not a path inside the game folder"));
    assert!(c.write_mod_file("/abs".into(), vec![1]).is_err());
    assert!(c.writes.is_empty());
}
