//! Persisted user settings shared by CLI and GUI
//! (`<config dir>/openrage/settings.conf`, `key=value` lines).

use std::fs;
use std::path::PathBuf;

use anyhow::{Context, Result};

#[derive(Default, Clone)]
pub struct Config {
    /// The game opened last.
    pub game_dir: Option<PathBuf>,
    /// Every game set up so far (GTA V, RDR2, …), to switch between them.
    pub games: Vec<PathBuf>,
    /// The game to open at start without asking (`None`: ask when there are several).
    pub default_game: Option<PathBuf>,
    /// Key blob used during setup, remembered so keys can be re-derived after game updates.
    pub magic_path: Option<PathBuf>,
    /// GUI color scheme: `system`, `light` or `dark`.
    pub theme: Option<String>,
    /// GUI accent color: `system`, `orange` or `#rrggbb`.
    pub accent: Option<String>,
    /// Show the change history in its own window (default) instead of the file list.
    pub history_window: Option<bool>,
    /// GUI text size in percent (100 = normal).
    pub text_size: Option<u32>,
    /// GUI file list view: `list`, `icons` or `large-icons`.
    pub file_view: Option<String>,
    /// Enabled plugins with the permissions the user granted them:
    /// `(id, "perm+perm")` (see `crate::plugins`).
    pub plugins: Vec<(String, String)>,
    /// Games whose changes are written into the game folder itself instead of
    /// the overlay folder (GTA IV only; see `crate::install::WriteTarget`).
    pub write_in_game: Vec<PathBuf>,
    /// Games whose hint "ASI mods will not load under Proton" was dismissed.
    pub asi_hint_off: Vec<PathBuf>,
}

fn dir() -> Option<PathBuf> {
    crate::paths::config_dir()
}

impl Config {
    pub fn load() -> Self {
        let Some(dir) = dir() else { return Self::default() };
        // `cli.conf` is the pre-GUI name of this file.
        let text = fs::read_to_string(dir.join("settings.conf"))
            .or_else(|_| fs::read_to_string(dir.join("cli.conf")))
            .unwrap_or_default();
        Self::parse(&text)
    }

    /// Settings from the text of `settings.conf`.
    fn parse(text: &str) -> Self {
        let mut cfg = Self::default();
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            let v = v.trim();
            match k.trim() {
                "game_dir" => cfg.game_dir = Some(PathBuf::from(v)),
                "game" => cfg.games.push(PathBuf::from(v)),
                "default_game" => cfg.default_game = Some(PathBuf::from(v)),
                "magic_path" => cfg.magic_path = Some(PathBuf::from(v)),
                "theme" => cfg.theme = Some(v.to_owned()),
                "accent" => cfg.accent = Some(v.to_owned()),
                "history_window" => cfg.history_window = Some(v == "true"),
                "text_size" => cfg.text_size = v.parse().ok(),
                "file_view" => cfg.file_view = Some(v.to_owned()),
                "write_in_game" => cfg.write_in_game.push(PathBuf::from(v)),
                "asi_hint_off" => cfg.asi_hint_off.push(PathBuf::from(v)),
                "plugin" => {
                    let (id, grants) = v.split_once(':').unwrap_or((v, ""));
                    cfg.plugins.push((id.trim().to_owned(), grants.trim().to_owned()));
                }
                _ => {}
            }
        }
        // Older settings knew a game only as `game_dir`: keep it in the list,
        // or opening another game would forget it.
        if let Some(dir) = cfg.game_dir.clone() {
            cfg.remember_game(&dir);
        }
        cfg
    }

    pub fn save(&self) -> Result<()> {
        let dir = dir().context("no per-user config directory available")?;
        fs::create_dir_all(&dir)?;
        let mut text = String::new();
        if let Some(p) = &self.game_dir {
            text.push_str(&format!("game_dir={}\n", p.display()));
        }
        for g in &self.games {
            text.push_str(&format!("game={}\n", g.display()));
        }
        if let Some(p) = &self.default_game {
            text.push_str(&format!("default_game={}\n", p.display()));
        }
        if let Some(p) = &self.magic_path {
            text.push_str(&format!("magic_path={}\n", p.display()));
        }
        if let Some(t) = &self.theme {
            text.push_str(&format!("theme={t}\n"));
        }
        if let Some(a) = &self.accent {
            text.push_str(&format!("accent={a}\n"));
        }
        if let Some(h) = self.history_window {
            text.push_str(&format!("history_window={h}\n"));
        }
        if let Some(t) = self.text_size {
            text.push_str(&format!("text_size={t}\n"));
        }
        if let Some(v) = &self.file_view {
            text.push_str(&format!("file_view={v}\n"));
        }
        for g in &self.write_in_game {
            text.push_str(&format!("write_in_game={}\n", g.display()));
        }
        for g in &self.asi_hint_off {
            text.push_str(&format!("asi_hint_off={}\n", g.display()));
        }
        for (id, grants) in &self.plugins {
            text.push_str(&format!("plugin={id}:{grants}\n"));
        }
        let path = dir.join("settings.conf");
        fs::write(&path, text).with_context(|| format!("writing {}", path.display()))
    }
}

impl Config {
    /// Adds a game to the list of games set up (once).
    pub fn remember_game(&mut self, dir: &std::path::Path) {
        if !self.games.iter().any(|g| g == dir) {
            self.games.push(dir.to_path_buf());
        }
    }

    /// The games set up so far, including the one opened last (older settings
    /// only had that), without duplicates.
    pub fn known_games(&self) -> Vec<PathBuf> {
        let mut out: Vec<PathBuf> = Vec::new();
        for g in self.game_dir.iter().chain(&self.games) {
            if !out.contains(g) {
                out.push(g.clone());
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn older_settings_keep_their_game() {
        // Before the game list, the open game was only `game_dir`.
        let cfg = Config::parse("game_dir=/games/GTA V\ngame=/games/RDR2\n");
        assert_eq!(cfg.games, vec![PathBuf::from("/games/RDR2"), PathBuf::from("/games/GTA V")]);
        let mut switched = cfg.clone();
        switched.game_dir = Some(PathBuf::from("/games/RDR2"));
        assert!(switched.known_games().contains(&PathBuf::from("/games/GTA V")), "switching keeps GTA V");
    }

    #[test]
    fn every_setting_is_read() {
        let cfg = Config::parse(
            "game_dir=/g/one\ngame=/g/two\ndefault_game=/g/two\nmagic_path=/k/magic.dat\ntheme=dark\naccent=#ff8800\n\
             history_window=true\ntext_size=125\nfile_view=icons\nwrite_in_game=/g/one\nasi_hint_off=/g/two\n\
             plugin=strings:read-game+write-mods\nplugin=bare\nunknown=1\nno equals sign\n",
        );
        assert_eq!(cfg.game_dir.as_deref(), Some(std::path::Path::new("/g/one")));
        assert_eq!(cfg.games, [PathBuf::from("/g/two"), PathBuf::from("/g/one")]);
        assert_eq!(cfg.default_game.as_deref(), Some(std::path::Path::new("/g/two")));
        assert_eq!(cfg.magic_path.as_deref(), Some(std::path::Path::new("/k/magic.dat")));
        assert_eq!((cfg.theme.as_deref(), cfg.accent.as_deref()), (Some("dark"), Some("#ff8800")));
        assert_eq!(
            (cfg.history_window, cfg.text_size, cfg.file_view.as_deref()),
            (Some(true), Some(125), Some("icons"))
        );
        assert_eq!(cfg.write_in_game, [PathBuf::from("/g/one")]);
        assert_eq!(cfg.asi_hint_off, [PathBuf::from("/g/two")]);
        assert_eq!(
            cfg.plugins,
            [("strings".to_owned(), "read-game+write-mods".to_owned()), ("bare".to_owned(), String::new())]
        );
    }

    #[test]
    fn values_are_trimmed_and_bad_numbers_are_ignored() {
        let cfg = Config::parse("  theme  =  light  \ntext_size=big\nhistory_window=yes\nplugin= a : b \n");
        assert_eq!(cfg.theme.as_deref(), Some("light"));
        assert_eq!(cfg.text_size, None);
        assert_eq!(cfg.history_window, Some(false), "only `true` is true");
        assert_eq!(cfg.plugins, [("a".to_owned(), "b".to_owned())]);
    }

    #[test]
    fn empty_settings_are_the_defaults() {
        let cfg = Config::parse("");
        assert!(cfg.game_dir.is_none() && cfg.games.is_empty() && cfg.plugins.is_empty());
        assert!(cfg.known_games().is_empty());
    }

    #[test]
    fn a_game_is_remembered_once() {
        let mut cfg = Config::default();
        cfg.remember_game(std::path::Path::new("/g/a"));
        cfg.remember_game(std::path::Path::new("/g/b"));
        cfg.remember_game(std::path::Path::new("/g/a"));
        assert_eq!(cfg.games, [PathBuf::from("/g/a"), PathBuf::from("/g/b")]);
    }

    #[test]
    fn the_open_game_comes_first_in_the_known_games_without_duplicates() {
        let cfg = Config {
            game_dir: Some(PathBuf::from("/g/b")),
            games: vec![PathBuf::from("/g/a"), PathBuf::from("/g/b"), PathBuf::from("/g/c")],
            ..Config::default()
        };
        assert_eq!(cfg.known_games(), [PathBuf::from("/g/b"), PathBuf::from("/g/a"), PathBuf::from("/g/c")]);
    }
}
