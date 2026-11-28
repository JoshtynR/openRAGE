//! Particle effect dictionaries (`.ypt`, `rage::ptxFxList`).
//!
//! Root (after the 16-byte resource header): name `0x10`, texture dictionary
//! `0x20`, drawable dictionary `0x30`, particle rules `0x38`, effect rules
//! `0x48`, emitter rules `0x50`. The three rule dictionaries are dictionaries
//! like `.ydd`: name hashes at `0x20` (u16 count at `0x28`), pointers at `0x30`
//! (u16 count at `0x38`). Effect and emitter rules keep their name at `0x20`,
//! particle rules at `0x120`.

use rage_resource::{Resource, ResourceError};

use crate::drawable::{self, Drawable};
use crate::ytd::{self, TextureDictionary};

/// A particle effect dictionary.
#[derive(Debug, Clone, Default)]
pub struct ParticleDictionary {
    pub name: String,
    /// Effects, the names scripts and the game use (`bul_gravel_heli`).
    pub effects: Vec<String>,
    /// Emitter rules (where and how particles are spawned).
    pub emitters: Vec<String>,
    /// Particle rules (how single particles look and behave).
    pub particles: Vec<String>,
    pub textures: Option<TextureDictionary>,
    /// Models used by particles (debris, sparks, …) with their name hashes.
    pub drawables: Vec<(u32, Drawable)>,
    /// Parts that could not be read.
    pub errors: Vec<String>,
}

fn names(res: &Resource, dict: u64, name_at: u64, errors: &mut Vec<String>, what: &str) -> Vec<String> {
    if dict == 0 {
        return Vec::new();
    }
    let read = || -> Result<Vec<String>, ResourceError> {
        let list = res.u64(dict + 0x30)?;
        let count = res.u16(dict + 0x38)? as u64;
        let mut out = Vec::with_capacity(count as usize);
        for i in 0..count {
            let rule = res.u64(list + i * 8)?;
            let ptr = res.u64(rule + name_at)?;
            out.push(if ptr != 0 { res.string(ptr)? } else { String::new() });
        }
        Ok(out)
    };
    read().unwrap_or_else(|e| {
        errors.push(format!("{what}: {e}"));
        Vec::new()
    })
}

/// Texture dictionaries inside `.ypt` follow the game's layout (Legacy or
/// Enhanced) while the file version is the same, so the layout that reads
/// cleanly wins.
fn textures(res: &Resource, at: u64) -> Result<Option<TextureDictionary>, ResourceError> {
    if at == 0 || res.u16(at + 0x38)? == 0 {
        return Ok(None);
    }
    let enhanced = ytd::parse_at(res, at, true);
    if let Ok(d) = &enhanced
        && d.errors.is_empty()
    {
        return enhanced.map(Some);
    }
    match ytd::parse_at(res, at, false) {
        Ok(d) if d.errors.is_empty() => Ok(Some(d)),
        _ => enhanced.map(Some),
    }
}

fn drawables(res: &Resource, dict: u64, enhanced: bool) -> Result<Vec<(u32, Drawable)>, ResourceError> {
    if dict == 0 {
        return Ok(Vec::new());
    }
    let hashes = res.u64(dict + 0x20)?;
    let list = res.u64(dict + 0x30)?;
    let count = res.u16(dict + 0x38)? as u64;
    let mut out = Vec::with_capacity(count as usize);
    for i in 0..count.min(4096) {
        let hash = if hashes != 0 { res.u32(hashes + i * 4)? } else { 0 };
        out.push((hash, drawable::read_drawable(res, res.u64(list + i * 8)?, enhanced)?));
    }
    Ok(out)
}

pub fn parse(res: &Resource) -> Result<ParticleDictionary, ResourceError> {
    let root = Resource::ROOT;
    let name_ptr = res.u64(root + 0x10)?;
    let mut out = ParticleDictionary {
        name: if name_ptr != 0 { res.string(name_ptr)? } else { String::new() },
        ..Default::default()
    };
    let mut errors = Vec::new();
    out.effects = names(res, res.u64(root + 0x48)?, 0x20, &mut errors, "effects");
    out.emitters = names(res, res.u64(root + 0x50)?, 0x20, &mut errors, "emitters");
    out.particles = names(res, res.u64(root + 0x38)?, 0x120, &mut errors, "particle rules");
    match textures(res, res.u64(root + 0x20)?) {
        Ok(t) => out.textures = t,
        Err(e) => errors.push(format!("textures: {e}")),
    }
    // The models use the same layout as the textures (Enhanced or Legacy).
    let enhanced = out.textures.as_ref().is_none_or(|t| t.layout == ytd::Layout::Enhanced);
    let dict = res.u64(root + 0x30)?;
    match drawables(res, dict, enhanced).or_else(|_| drawables(res, dict, !enhanced)) {
        Ok(d) => out.drawables = d,
        Err(e) => errors.push(format!("models: {e}")),
    }
    out.errors = errors;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: u64 = 0x5000_0000;

    struct Mem(Vec<u8>);

    impl Mem {
        fn new() -> Self {
            Mem(vec![0; 0x1000])
        }
        fn put(&mut self, at: usize, bytes: &[u8]) {
            self.0[at..at + bytes.len()].copy_from_slice(bytes);
        }
        fn ptr(&mut self, at: usize, to: usize) {
            self.put(at, &(BASE + to as u64).to_le_bytes());
        }
        /// A rule dictionary at `at` whose rules (at `rules`, 0x200 apart) keep their name at `name_at`.
        fn rules(&mut self, at: usize, rules: usize, name_at: usize, names: &[Option<&str>]) {
            self.ptr(at + 0x30, at + 0x80);
            self.put(at + 0x38, &(names.len() as u16).to_le_bytes());
            for (i, name) in names.iter().enumerate() {
                let rule = rules + i * 0x200;
                self.ptr(at + 0x80 + i * 8, rule);
                if let Some(n) = name {
                    let s = 0xF00 - i * 0x40 - at / 8;
                    self.put(s, n.as_bytes());
                    self.ptr(rule + name_at, s);
                }
            }
        }
        fn res(self) -> Resource {
            Resource { version: 1, system: self.0, graphics: Vec::new() }
        }
    }

    #[test]
    fn an_empty_dictionary_has_no_parts() {
        let d = parse(&Mem::new().res()).unwrap();
        assert_eq!(d.name, "");
        assert!(d.effects.is_empty() && d.emitters.is_empty() && d.particles.is_empty());
        assert!(d.textures.is_none() && d.drawables.is_empty() && d.errors.is_empty());
    }

    #[test]
    fn the_name_and_the_names_of_all_three_rule_kinds_are_read() {
        let mut m = Mem::new();
        m.put(0xFC0, b"core\0");
        m.ptr(0x10, 0xFC0);
        m.rules(0x100, 0x400, 0x20, &[Some("fx_a"), None, Some("fx_c")]);
        m.rules(0x200, 0x400, 0x20, &[Some("emit")]);
        m.rules(0x300, 0x400, 0x120, &[Some("rule")]);
        m.ptr(0x48, 0x100);
        m.ptr(0x50, 0x200);
        m.ptr(0x38, 0x300);
        let d = parse(&m.res()).unwrap();
        assert_eq!(d.name, "core");
        assert!(d.errors.is_empty(), "{:?}", d.errors);
        assert_eq!(d.effects.len(), 3);
        assert_eq!(d.effects[1], "");
        assert_eq!(d.emitters.len(), 1);
        assert_eq!(d.particles.len(), 1);
    }

    #[test]
    fn a_name_pointing_outside_the_resource_is_an_error() {
        let mut m = Mem::new();
        m.ptr(0x10, 0x9000);
        assert!(matches!(parse(&m.res()), Err(ResourceError::OutOfBounds { .. } | ResourceError::BadPointer(_))));
    }

    #[test]
    fn a_broken_rule_dictionary_is_reported_and_the_others_still_read() {
        let mut m = Mem::new();
        m.rules(0x200, 0x400, 0x20, &[Some("emit")]);
        m.ptr(0x48, 0x9000);
        m.ptr(0x50, 0x200);
        let d = parse(&m.res()).unwrap();
        assert_eq!(d.errors.len(), 1);
        assert!(d.errors[0].starts_with("effects: "), "{:?}", d.errors);
        assert!(d.effects.is_empty());
        assert_eq!(d.emitters.len(), 1);
    }

    #[test]
    fn a_model_dictionary_that_cannot_be_read_is_reported() {
        let mut m = Mem::new();
        m.ptr(0x30, 0x500);
        m.put(0x500 + 0x38, &1u16.to_le_bytes());
        let d = parse(&m.res()).unwrap();
        assert!(d.drawables.is_empty());
        assert_eq!(d.errors.len(), 1);
        assert!(d.errors[0].starts_with("models: "), "{:?}", d.errors);
    }

    #[test]
    fn a_model_dictionary_without_models_is_empty() {
        let mut m = Mem::new();
        m.ptr(0x30, 0x500);
        let d = parse(&m.res()).unwrap();
        assert!(d.drawables.is_empty() && d.errors.is_empty());
    }

    #[test]
    fn a_texture_dictionary_without_textures_is_left_out() {
        let mut m = Mem::new();
        m.ptr(0x20, 0x600);
        let d = parse(&m.res()).unwrap();
        assert!(d.textures.is_none() && d.errors.is_empty());
    }

    #[test]
    fn a_texture_dictionary_that_cannot_be_read_is_reported() {
        let mut m = Mem::new();
        m.ptr(0x20, 0x9000);
        let d = parse(&m.res()).unwrap();
        assert!(d.textures.is_none());
        assert!(d.errors.iter().any(|e| e.starts_with("textures: ")), "{:?}", d.errors);
    }

    #[test]
    fn a_resource_too_small_for_its_root_is_an_error() {
        let res = Resource { version: 1, system: vec![0; 0x20], graphics: vec![] };
        assert!(matches!(parse(&res), Err(ResourceError::OutOfBounds { .. })));
    }
}
