use super::*;

const BASE: u64 = 0x5000_0000;
const PARTICLE: u64 = 0x1000;
const EMITTER: u64 = 0x2000;
const EFFECT: u64 = 0x2400;

struct Mem(Vec<u8>);

impl Mem {
    fn new() -> Self {
        Mem(vec![0; 0x4000])
    }
    fn u32(&mut self, at: u64, v: u32) {
        self.0[at as usize..at as usize + 4].copy_from_slice(&v.to_le_bytes());
    }
    fn f32(&mut self, at: u64, v: f32) {
        self.u32(at, v.to_bits());
    }
    fn ptr(&mut self, at: u64, to: u64) {
        self.u32(at, (BASE + to) as u32);
    }
    fn text(&mut self, at: u64, s: &[u8]) {
        self.0[at as usize..at as usize + s.len()].copy_from_slice(s);
    }
    fn dict(&mut self, at: u64, list_at: u64, entries: &[u64]) {
        self.ptr(at + 0x18, list_at);
        self.u32(at + 0x1C, entries.len() as u32);
        for (i, e) in entries.iter().enumerate() {
            self.ptr(list_at + i as u64 * 4, *e);
        }
    }
    fn curve(&mut self, at: u64, keys_at: u64, keys: &[(f32, f32)]) {
        self.ptr(at + 0x18, keys_at);
        self.u32(at + 0x1C, keys.len() as u32);
        for (i, (t, v)) in keys.iter().enumerate() {
            self.f32(keys_at + i as u64 * 0x30, *t);
            self.f32(keys_at + i as u64 * 0x30 + 0x10, *v);
        }
    }
    fn res(self) -> Resource {
        Resource { version: TYPE, system: self.0, graphics: Vec::new() }
    }
}

fn with_particle(kind: &[u8], setup: impl FnOnce(&mut Mem)) -> EffectList {
    let mut m = Mem::new();
    m.dict(0x100, 0x120, &[PARTICLE]);
    m.ptr(0x0C, 0x100);
    m.text(0x3000, b"bad\0");
    m.ptr(PARTICLE + 0x124, 0x3000);
    m.text(PARTICLE + 0x128, kind);
    setup(&mut m);
    parse(&m.res()).unwrap()
}

fn with_emitter(setup: impl FnOnce(&mut Mem)) -> EffectList {
    let mut m = Mem::new();
    m.dict(0x140, 0x160, &[EMITTER]);
    m.ptr(0x14, 0x140);
    setup(&mut m);
    parse(&m.res()).unwrap()
}

fn key(time: f32, v: f32) -> Key {
    Key { time, value: [v, 0.0, 0.0, 0.0] }
}

#[test]
fn a_prefix_of_a_multibyte_name_is_not_cut() {
    assert_eq!(strip_fx("\u{e9}\u{e9}a"), "\u{e9}\u{e9}a");
    assert_eq!(strip_fx("Fx_"), "");
    assert_eq!(strip_fx("fx"), "fx");
    assert_eq!(strip_fx(""), "");
}

#[test]
fn effects_are_found_ignoring_case_and_the_prefix() {
    let list =
        EffectList { effects: vec![EffectRule { name: "Muz_Machine".into(), events: vec![] }], ..Default::default() };
    assert!(list.effect("fx_MUZ_MACHINE").is_some());
    assert!(list.effect("muz_machine").is_some());
    assert!(list.effect("muz").is_none());
}

#[test]
fn a_curve_holds_its_ends_and_jumps_over_keys_that_share_a_time() {
    let single = Keyframes(vec![key(0.5, 4.0)]);
    assert_eq!(single.at(0.0)[0], 4.0);
    assert_eq!(single.at(1.0)[0], 4.0);
    let steps = Keyframes(vec![key(0.0, 1.0), key(0.5, 2.0), key(0.500_000_1, 6.0), key(1.0, 6.0)]);
    assert_eq!(steps.at(0.25)[0], 1.5);
    assert_eq!(steps.at(0.500_000_1)[0], 6.0);
    assert_eq!(steps.at(2.0)[0], 6.0);
    let late = Keyframes(vec![key(0.0, 1.0), key(0.4, 3.0)]);
    assert_eq!(late.at(0.9)[0], 3.0);
}

#[test]
fn a_particle_rule_without_the_property_gives_an_empty_curve() {
    let rule = ParticleRule { properties: vec![(4, Keyframes(vec![key(0.0, 1.0)]))], ..Default::default() };
    assert_eq!(rule.property(4).0.len(), 1);
    assert!(rule.property(5).0.is_empty());
}

#[test]
fn an_effect_without_events_lasts_no_time() {
    assert_eq!(EffectRule::default().duration(&EffectList::default()), 0.0);
}

#[test]
fn the_duration_is_the_longest_emitter_plus_its_particles_life() {
    let emitter = |duration: f32, life: [f32; 2]| EmitterRule {
        duration,
        life: Keyframes(vec![Key { time: 0.0, value: [life[0], life[1], 0.0, 0.0] }]),
        ..Default::default()
    };
    let list = EffectList { emitters: vec![emitter(1.0, [0.5, 2.0]), emitter(4.0, [0.0, 0.0])], ..Default::default() };
    let event = |emitter| EffectEvent { emitter, particle: 0, playback_rate: [1.0; 2], zoom: [1.0; 2] };
    let fx = EffectRule { name: String::new(), events: vec![event(0), event(1)] };
    assert_eq!(fx.duration(&list), 4.0);
    let first = EffectRule { name: String::new(), events: vec![event(0)] };
    assert_eq!(first.duration(&list), 3.0);
}

#[test]
fn an_unsupported_resource_type_names_both_types() {
    let res = Resource { version: 27, system: vec![0; 0x40], graphics: vec![] };
    match parse(&res) {
        Err(ResourceError::Format(m)) => {
            assert_eq!(m, "effect lists of resource type 27 are not supported (only 36, the one cutscenes use)")
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn an_empty_list_has_nothing_in_it() {
    let list = parse(&Mem::new().res()).unwrap();
    assert!(list.effects.is_empty() && list.emitters.is_empty() && list.particles.is_empty());
    assert!(list.textures.is_none() && list.errors.is_empty());
    assert_eq!((list.models, list.other_events), (0, 0));
}

#[test]
fn a_resource_too_small_for_its_root_is_an_error() {
    let res = Resource { version: TYPE, system: vec![0; 8], graphics: vec![] };
    assert!(matches!(parse(&res), Err(ResourceError::OutOfBounds { .. })));
}

#[test]
fn the_model_count_comes_from_the_model_dictionary() {
    let mut m = Mem::new();
    m.ptr(0x08, 0x3800);
    m.0[0x3800 + 0x1C] = 12;
    assert_eq!(parse(&m.res()).unwrap().models, 12);
}

#[test]
fn a_dictionary_with_too_many_entries_is_an_error() {
    let mut m = Mem::new();
    m.ptr(0x0C, 0x100);
    m.u32(0x100 + 0x1C, 9000);
    match parse(&m.res()) {
        Err(ResourceError::Format(msg)) => assert_eq!(msg, "implausible dictionary of 9000 entries"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_minimal_sprite_has_24_properties_and_clamped_frames() {
    let list = with_particle(b"PtxSprite\0", |_| {});
    assert!(list.errors.is_empty(), "{:?}", list.errors);
    let p = &list.particles[0];
    assert_eq!((p.name.as_str(), p.kind, p.additive), ("bad", ParticleKind::Sprite, false));
    assert_eq!(p.frames, Frames { start_max: 0, last: 0, columns: 1, rows: 1 });
    assert_eq!(p.properties.len(), 24);
    assert_eq!((p.shader.as_str(), p.technique.as_str(), p.texture.as_deref()), ("", "", None));
}

#[test]
fn only_blend_mode_seven_is_additive_and_frame_grids_are_capped() {
    let list = with_particle(b"ptxsprite\0", |m| {
        m.u32(PARTICLE + 0x104, 7);
        m.u32(PARTICLE + 0x17C, 200);
        m.u32(PARTICLE + 0x180, 4);
        m.u32(PARTICLE + 0x174, 9);
        m.u32(PARTICLE + 0x178, 31);
    });
    let p = &list.particles[0];
    assert!(p.additive);
    assert_eq!(p.frames, Frames { start_max: 9, last: 31, columns: 64, rows: 4 });
    assert!(!with_particle(b"ptxsprite\0", |m| m.u32(PARTICLE + 0x104, 6)).particles[0].additive);
}

#[test]
fn property_ids_and_curves_are_read_for_each_slot() {
    let list = with_particle(b"ptxsprite\0", |m| {
        for k in 0..24u64 {
            m.u32(PARTICLE + 0x198 + k * 0x34 + 0x28, 0x20 + k as u32);
        }
        m.curve(PARTICLE + 0x198 + 0x34, 0x3400, &[(0.0, 1.0), (1.0, 3.0)]);
    });
    let p = &list.particles[0];
    assert_eq!(p.properties[0].0, 0x20);
    assert_eq!(p.properties[23].0, 0x37);
    assert_eq!(p.property(0x21).at(0.5)[0], 2.0);
}

#[test]
fn the_first_texture_variable_of_the_shader_is_the_colour_texture() {
    let list = with_particle(b"ptxsprite\0", |m| {
        let shader = PARTICLE + 0x678;
        m.text(0x3040, b"pack:/other.dds\0");
        m.text(0x3060, b"first.dds\0");
        m.text(0x3080, b"second.dds\0");
        m.text(0x30A0, b"fx_sprite\0");
        m.text(0x30C0, b"tech\0");
        m.ptr(shader + 0x04, 0x30A0);
        m.ptr(shader + 0x08, 0x30C0);
        m.ptr(shader + 0x14, 0x3100);
        m.u32(shader + 0x18, 4);
        for (i, v) in [0x3200u64, 0x3240, 0x3280, 0].iter().enumerate() {
            if *v != 0 {
                m.ptr(0x3100 + i as u64 * 4, *v);
            }
        }
        m.u32(0x3200 + 0x10, 5 << 24);
        m.ptr(0x3200 + 0x24, 0x3040);
        m.u32(0x3240 + 0x10, 6 << 24);
        m.ptr(0x3240 + 0x24, 0x3060);
        m.u32(0x3280 + 0x10, 6 << 24);
        m.ptr(0x3280 + 0x24, 0x3080);
    });
    assert!(list.errors.is_empty(), "{:?}", list.errors);
    let p = &list.particles[0];
    assert_eq!((p.shader.as_str(), p.technique.as_str()), ("fx_sprite", "tech"));
    assert_eq!(p.texture.as_deref(), Some("first"));
}

#[test]
fn a_model_particle_stops_after_its_kind() {
    let list = with_particle(b"ptxmodel\0", |_| {});
    let p = &list.particles[0];
    assert_eq!((p.kind, p.properties.len(), p.frames), (ParticleKind::Model, 0, Frames::default()));
}

#[test]
fn an_unknown_particle_kind_is_reported_and_the_rule_left_out() {
    let list = with_particle(b"ptxfoo\0", |_| {});
    assert!(list.particles.is_empty());
    assert_eq!(list.errors, ["particle rule: bad: unknown particle kind \"ptxfoo\""]);
}

#[test]
fn a_curve_with_too_many_keys_is_reported() {
    let list = with_particle(b"ptxsprite\0", |m| m.u32(PARTICLE + 0x198 + 0x1C, 300));
    assert!(list.particles.is_empty());
    assert_eq!(list.errors, ["particle rule: implausible curve of 300 keys"]);
}

#[test]
fn an_emitter_reads_its_name_duration_domains_and_other_curves() {
    let list = with_emitter(|m| {
        m.text(0x3000, b"puff\0");
        m.ptr(EMITTER + 0x1E0, 0x3000);
        m.f32(EMITTER + 0x08, 2.5);
        m.ptr(EMITTER + 0x14, 0x2300);
        m.u32(0x2300 + 0x08, 3);
        m.curve(0x2300 + 0x10 + 0x28, 0x3400, &[(0.0, 90.0)]);
        m.curve(EMITTER + 0x24 + 9 * 0x28, 0x3500, &[(0.0, 7.0)]);
    });
    assert!(list.errors.is_empty(), "{:?}", list.errors);
    let e = &list.emitters[0];
    assert_eq!((e.name.as_str(), e.duration, e.one_shot), ("puff", 2.5, false));
    assert!(e.target.is_none());
    let creation = e.creation.as_ref().unwrap();
    assert_eq!(creation.shape, 3);
    assert_eq!(creation.rotation.at(0.0)[0], 90.0);
    assert!(creation.position.0.is_empty());
    assert_eq!(e.others.len(), 4);
    assert_eq!(e.others[3].at(0.0)[0], 7.0);
}

#[test]
fn only_the_lowest_bit_of_the_one_shot_flag_counts() {
    assert!(with_emitter(|m| m.0[EMITTER as usize + 0x1EC] = 3).emitters[0].one_shot);
    assert!(!with_emitter(|m| m.0[EMITTER as usize + 0x1EC] = 2).emitters[0].one_shot);
}

#[test]
fn an_emitter_with_an_implausible_curve_is_reported() {
    let list = with_emitter(|m| m.u32(EMITTER + 0x24 + 0x1C, 257));
    assert!(list.emitters.is_empty());
    assert_eq!(list.errors, ["emitter rule: implausible curve of 257 keys"]);
}

fn with_effect(events: &[u64], count: u32, setup: impl FnOnce(&mut Mem)) -> EffectList {
    let mut m = Mem::new();
    m.dict(0x180, 0x1A0, &[EFFECT]);
    m.ptr(0x18, 0x180);
    m.text(0x3000, b"bad\0");
    m.ptr(EFFECT + 0xF8, 0x3000);
    m.ptr(EFFECT + 0x130, 0x2600);
    m.u32(EFFECT + 0x134, count);
    for (i, e) in events.iter().enumerate() {
        m.ptr(0x2600 + i as u64 * 4, *e);
    }
    setup(&mut m);
    parse(&m.res()).unwrap()
}

#[test]
fn events_that_name_no_emitter_of_the_list_are_counted_as_other_events() {
    let list = with_effect(&[0x2700, 0x2800], 2, |_| {});
    assert!(list.errors.is_empty(), "{:?}", list.errors);
    assert_eq!(list.effects.len(), 1);
    assert!(list.effects[0].events.is_empty());
    assert_eq!(list.other_events, 2);
    assert_eq!(list.effects[0].duration(&list), 0.0);
}

#[test]
fn an_effect_with_too_many_events_is_reported() {
    let list = with_effect(&[], 300, |_| {});
    assert!(list.effects.is_empty());
    assert_eq!(list.errors, ["effect rule: bad: implausible 300 events"]);
}

#[test]
fn an_event_pointing_outside_the_resource_counts_as_another_kind_of_event() {
    let list = with_effect(&[0x8000], 1, |_| {});
    assert!(list.errors.is_empty(), "{:?}", list.errors);
    assert_eq!((list.effects.len(), list.other_events), (1, 1));
}

#[test]
fn events_with_emitter_and_particle_become_effect_events() {
    let list = with_effect(&[0x2700], 1, |m| {
        m.dict(0x100, 0x120, &[PARTICLE]);
        m.ptr(0x0C, 0x100);
        m.text(PARTICLE + 0x128, b"ptxmodel\0");
        m.dict(0x140, 0x160, &[EMITTER]);
        m.ptr(0x14, 0x140);
        m.ptr(0x2700 + 0x48, EMITTER);
        m.ptr(0x2700 + 0x4C, PARTICLE);
        m.f32(0x2700 + 0x20, 0.5);
        m.f32(0x2700 + 0x24, 2.0);
        m.f32(0x2700 + 0x28, 3.0);
        m.f32(0x2700 + 0x2C, 4.0);
    });
    assert!(list.errors.is_empty(), "{:?}", list.errors);
    let ev = &list.effects[0].events[0];
    assert_eq!(*ev, EffectEvent { emitter: 0, particle: 0, playback_rate: [0.5, 2.0], zoom: [3.0, 4.0] });
    assert_eq!(list.other_events, 0);
}
