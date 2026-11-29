use openrage_plugins::{Level, Outcome};

use super::*;

/// A game folder in memory: file paths with `/`, folders from their prefixes.
struct Tree(Vec<(&'static str, &'static [u8])>);

impl GameFiles for Tree {
    fn game(&self) -> Option<GameId> {
        Some(GameId::Gta5)
    }

    fn read(&self, vpath: &str) -> Result<Vec<u8>> {
        match self.0.iter().find(|(p, _)| *p == vpath) {
            Some((_, data)) => Ok(data.to_vec()),
            None => bail!("{vpath}: no such file"),
        }
    }

    fn list(&self, vpath: &str) -> Result<Vec<DirEntry>> {
        let prefix = if vpath.is_empty() { String::new() } else { format!("{vpath}/") };
        let mut out: Vec<DirEntry> = Vec::new();
        for (path, data) in &self.0 {
            let Some(rest) = path.strip_prefix(prefix.as_str()) else { continue };
            let (name, is_dir) = match rest.split_once('/') {
                Some((dir, _)) => (dir, true),
                None => (rest, false),
            };
            if !out.iter().any(|e| e.name == name) {
                out.push(DirEntry { name: name.to_owned(), is_dir, size: if is_dir { 0 } else { data.len() as u64 } });
            }
        }
        if out.is_empty() && !vpath.is_empty() {
            bail!("{vpath}: no such folder");
        }
        Ok(out)
    }
}

fn tree() -> Tree {
    Tree(vec![
        ("readme.txt", b"r"),
        ("data/a.txt", b"a"),
        ("data/b.BIN", b"b"),
        ("data/sub/c.txt", b"c"),
        ("data/sub/deep/d.txt", b"d"),
    ])
}

fn action(batch: bool, extensions: &[&str]) -> Action {
    Action {
        id: "go".into(),
        title: "Go".into(),
        kind: Default::default(),
        extensions: extensions.iter().map(|e| (*e).to_owned()).collect(),
        batch,
        pick: Vec::new(),
        pick_title: String::new(),
    }
}

fn names(jobs: &[(String, String)]) -> Vec<(&str, &str)> {
    jobs.iter().map(|(p, o)| (p.as_str(), o.as_str())).collect()
}

fn output(name: &str) -> OutputFile {
    OutputFile { name: name.into(), data: Vec::new() }
}

fn outcome(value: Result<Vec<OutputFile>>, writes: &[(&str, &[u8])]) -> Outcome<Vec<OutputFile>> {
    let writes = writes.iter().map(|(v, d)| ModWrite { vpath: (*v).into(), data: d.to_vec() }).collect();
    Outcome { value, log: vec![LogLine { level: Level::Info, message: "ran".into() }], writes }
}

#[test]
fn a_file_target_is_one_job_without_a_folder() {
    let (jobs, batch) =
        plan_jobs(&tree(), &action(false, &["txt"]), &["data\\a.txt".to_owned(), "readme.txt".to_owned()]).unwrap();
    assert!(!batch);
    assert_eq!(names(&jobs), [("data/a.txt", ""), ("readme.txt", "")]);
}

#[test]
fn a_folder_target_runs_on_every_matching_file_below_it() {
    let (jobs, batch) = plan_jobs(&tree(), &action(true, &["txt"]), &["data".to_owned()]).unwrap();
    assert!(batch);
    assert_eq!(
        names(&jobs),
        [("data/a.txt", "data"), ("data/sub/c.txt", "data/sub"), ("data/sub/deep/d.txt", "data/sub/deep")]
    );
}

#[test]
fn a_folder_written_with_a_backslash_is_the_same_folder() {
    let (jobs, _) = plan_jobs(&tree(), &action(true, &["*"]), &["data\\sub".to_owned()]).unwrap();
    assert_eq!(names(&jobs), [("data/sub/c.txt", "sub"), ("data/sub/deep/d.txt", "sub/deep")]);
}

#[test]
fn the_game_folder_itself_is_a_batch_target() {
    let (jobs, batch) = plan_jobs(&tree(), &action(true, &["txt"]), &[String::new()]).unwrap();
    assert!(batch);
    assert_eq!(jobs.len(), 4);
    assert_eq!(jobs[0], ("readme.txt".to_owned(), String::new()));
}

#[test]
fn an_action_that_works_on_files_refuses_a_folder() {
    let error = plan_jobs(&tree(), &action(false, &["txt"]), &["data".to_owned()]).unwrap_err();
    assert_eq!(error.to_string(), "Go works on files, not on folders like data");
}

#[test]
fn a_batch_takes_the_files_of_a_folder_in_listing_order_then_its_folders() {
    let files = Tree(vec![
        ("data/a.txt", b"a"),
        ("data/sub/c.txt", b"c"),
        ("data/z.txt", b"z"),
        ("data/sub2/e.txt", b"e"),
        ("data/sub2/d.txt", b"d"),
    ]);
    let taken = batch_files(&files, "data", &action(true, &["*"])).unwrap();
    assert_eq!(taken, ["data/a.txt", "data/z.txt", "data/sub/c.txt", "data/sub2/e.txt", "data/sub2/d.txt"]);
}

#[test]
fn extensions_decide_which_files_a_batch_takes() {
    let files = tree();
    let take = |exts: &[&str]| batch_files(&files, "data", &action(true, exts)).unwrap();
    assert_eq!(take(&["bin"]), ["data/b.BIN"], "case does not matter");
    assert_eq!(take(&["*"]).len(), 4);
    assert!(take(&["xyz"]).is_empty());
    assert!(batch_files(&files, "nowhere", &action(true, &["*"])).is_err());
}

#[test]
fn a_folder_is_something_that_can_be_listed() {
    let files = tree();
    assert!(is_folder(&files, "data"));
    assert!(is_folder(&files, ""));
    assert!(!is_folder(&files, "readme.txt"));
}

#[test]
fn a_successful_outcome_prefixes_the_outputs_and_keeps_the_log() {
    let mut result = RunResult::default();
    collect_outcome(&mut result, outcome(Ok(vec![output("a.obj"), output("b.obj")]), &[]), "data/sub").unwrap();
    let names: Vec<&str> = result.outputs.iter().map(|o| o.name.as_str()).collect();
    assert_eq!(names, ["data/sub/a.obj", "data/sub/b.obj"]);
    assert_eq!(result.log.len(), 1);
    collect_outcome(&mut result, outcome(Ok(vec![output("c.obj")]), &[]), "").unwrap();
    assert_eq!(result.outputs[2].name, "c.obj");
}

#[test]
fn a_failed_outcome_is_an_error_but_keeps_what_was_logged_and_written() {
    let mut result = RunResult::default();
    let error =
        collect_outcome(&mut result, outcome(Err(anyhow::anyhow!("boom")), &[("a.txt", b"1")]), "").unwrap_err();
    assert_eq!(error.to_string(), "boom");
    assert_eq!((result.log.len(), result.writes.len(), result.outputs.len()), (1, 1, 0));
}

#[test]
fn a_later_write_to_the_same_file_replaces_the_earlier_one() {
    let mut result = RunResult::default();
    collect_outcome(&mut result, outcome(Ok(Vec::new()), &[("A.txt", b"old"), ("b.txt", b"b")]), "").unwrap();
    collect_outcome(&mut result, outcome(Ok(Vec::new()), &[("a.TXT", b"new")]), "").unwrap();
    let writes: Vec<(&str, &[u8])> = result.writes.iter().map(|w| (w.vpath.as_str(), w.data.as_slice())).collect();
    assert_eq!(writes, [("b.txt", &b"b"[..]), ("a.TXT", &b"new"[..])]);
}

#[test]
fn times_are_written_in_utc_to_the_minute() {
    assert_eq!(utc_minute(0), "1970-01-01 00:00 UTC");
    assert_eq!(utc_minute(86_399), "1970-01-01 23:59 UTC");
    assert_eq!(utc_minute(951_782_400), "2000-02-29 00:00 UTC", "a leap day");
    assert_eq!(utc_minute(1_700_000_000), "2023-11-14 22:13 UTC");
    assert_eq!(utc_minute(4_102_444_800), "2100-01-01 00:00 UTC");
}

#[test]
fn a_group_name_has_the_description_and_the_time() {
    let name = group_name("Export all");
    assert!(name.starts_with("Export all ("), "{name}");
    assert!(name.ends_with(" UTC)"), "{name}");
    assert_eq!(name.len(), "Export all (YYYY-MM-DD HH:MM UTC)".len());
}

#[test]
fn only_files_that_could_run_are_executable() {
    for name in ["x.asi", "A.DLL", "dir/setup.exe", "run.sh", "a\\b.bat", "x.AppImage"] {
        assert!(is_executable(name), "{name}");
    }
    for name in ["x.txt", "exe", "asi", "x.asi.txt", "", "dll.d"] {
        assert!(!is_executable(name), "{name}");
    }
}

#[test]
fn the_last_part_of_an_entry_name_is_its_file_name() {
    assert_eq!(file_name_of("a/b/c.txt"), "c.txt");
    assert_eq!(file_name_of("c.txt"), "c.txt");
    assert_eq!(file_name_of("a/"), "");
}

#[test]
fn granting_a_plugin_again_replaces_its_permissions() {
    let mut cfg = Config::default();
    enable(&mut cfg, "p", &[Permission::ReadGame, Permission::WriteMods]);
    assert_eq!(cfg.plugins, [("p".to_owned(), "read-game+write-mods".to_owned())]);
    assert_eq!(grants(&cfg)["p"], [Permission::ReadGame, Permission::WriteMods]);
    enable(&mut cfg, "p", &[]);
    assert_eq!(cfg.plugins, [("p".to_owned(), String::new())]);
    assert!(grants(&cfg)["p"].is_empty());
    cfg.plugins.push(("q".into(), "read-game+bogus".into()));
    assert_eq!(grants(&cfg)["q"], [Permission::ReadGame], "unknown permissions are dropped");
}
