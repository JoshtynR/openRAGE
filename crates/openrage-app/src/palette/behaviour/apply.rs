use super::super::*;
use super::support::*;

fn shade_and_palette() -> Vec<Texture> {
    vec![texture("shade", 1, 1, vec![0, 255, 0, 255]), texture("vpal", 3, 2, vehicle_palette())]
}

fn variations(slots: &[(u8, u8)]) -> Variations {
    let slots = slots.iter().map(|&(paint, worn)| VehicleSlot { paint, worn }).collect();
    HashMap::from([("wagon".to_owned(), slots)])
}

fn run(
    variations: &Variations,
    meshes: Vec<Mesh>,
    textures: Vec<Texture>,
) -> (Drawable, Vec<(String, TextureDictionary)>) {
    let d = drawable(meshes, vec![vehicle_shader()], textures);
    let mut drawables = vec![("wagon".to_owned(), d)];
    let mut external = Vec::new();
    apply(variations, "Wagon", &mut drawables, &mut external);
    (drawables.remove(0).1, external)
}

#[test]
fn a_vehicles_shade_is_baked_with_the_colours_of_its_slot() {
    let (d, external) = run(&variations(&[(0, 1)]), vec![mesh_with_slots(&[0])], shade_and_palette());
    assert_eq!(d.meshes.len(), 1);
    assert!(d.meshes[0].colors.is_empty(), "the vertex colours held the slot");
    assert_eq!(d.shaders.len(), 1, "the shader with the palette is replaced by a copy");
    assert_eq!(d.shaders[0].sampler(param::LYR0_DIFFUSE_TEX), Some("shade+vpal#0_1"));
    assert_eq!(d.shaders[0].sampler(param::VEH_TINT_PALETTE_TEX), Some("vpal"));
    assert_eq!(external.len(), 1);
    assert_eq!(external[0].0, "palettes (baked)");
    let baked = &external[0].1.textures;
    assert_eq!(baked.len(), 1);
    assert_eq!(baked[0].name, "shade+vpal#0_1");
    assert_eq!(baked[0].data, [200, 0, 0, 255]);
    assert_eq!((baked[0].width, baked[0].height, baked[0].format), (1, 1, Format::R8G8B8A8_UNORM));
}

#[test]
fn a_mesh_with_several_slots_is_split_into_one_mesh_per_slot() {
    let (d, external) = run(&variations(&[(0, 1), (1, 0)]), vec![mesh_with_slots(&[1, 0, 1])], shade_and_palette());
    assert_eq!(d.meshes.len(), 2);
    assert_eq!(d.meshes.iter().map(|m| m.indices.len()).collect::<Vec<_>>(), [3, 6], "slot 0 first, as it sorts");
    assert_ne!(d.meshes[0].shader, d.meshes[1].shader);
    let names: Vec<_> = external[0].1.textures.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names, ["shade+vpal#0_1", "shade+vpal#1_0"]);
    assert_eq!(external[0].1.textures[1].data, [0, 0, 90, 255], "paint row 1 at the end of the ramp");
}

#[test]
fn slots_with_the_same_colours_share_one_texture_and_one_shader() {
    let (d, external) = run(&variations(&[(0, 1), (0, 1)]), vec![mesh_with_slots(&[0, 1])], shade_and_palette());
    assert_eq!(d.meshes.len(), 2);
    assert_eq!(d.meshes[0].shader, d.meshes[1].shader);
    assert_eq!(external[0].1.textures.len(), 1);
    assert_eq!(d.shaders.len(), 1);
}

#[test]
fn a_slot_the_vehicle_does_not_have_leaves_the_mesh_alone() {
    let (d, external) = run(&variations(&[(0, 1)]), vec![mesh_with_slots(&[3])], shade_and_palette());
    assert_eq!(d.meshes[0].shader, 0);
    assert_eq!(d.meshes[0].colors.len(), 3, "the colours stay");
    assert_eq!(d.shaders[0].sampler(param::LYR0_DIFFUSE_TEX), Some("shade"));
    assert!(external.is_empty(), "nothing was baked");
}

#[test]
fn missing_textures_leave_the_mesh_alone() {
    let (d, external) =
        run(&variations(&[(0, 1)]), vec![mesh_with_slots(&[0])], vec![texture("shade", 1, 1, vec![0; 4])]);
    assert_eq!(d.meshes[0].shader, 0);
    assert!(external.is_empty());
}

#[test]
fn textures_may_come_from_next_to_the_model() {
    let d = drawable(vec![mesh_with_slots(&[0])], vec![vehicle_shader()], Vec::new());
    let mut drawables = vec![("wagon".to_owned(), Drawable { textures: None, ..d })];
    let mut external = vec![("wagon.ytd".to_owned(), dictionary(shade_and_palette()))];
    apply(&variations(&[(0, 1)]), "wagon", &mut drawables, &mut external);
    assert_eq!(external.len(), 2);
    assert_eq!(external[1].1.textures[0].data, [200, 0, 0, 255]);
}

#[test]
fn a_model_without_variations_keeps_its_vehicle_shade() {
    let (d, external) = run(&HashMap::new(), vec![mesh_with_slots(&[0])], shade_and_palette());
    assert_eq!(d.meshes[0].colors.len(), 3);
    assert_eq!(d.shaders[0].sampler(param::LYR0_DIFFUSE_TEX), Some("shade"));
    assert!(external.is_empty());
}

#[test]
fn a_mesh_whose_colours_do_not_match_its_vertices_is_not_split() {
    let mut mesh = mesh_with_slots(&[0, 1]);
    mesh.colors.pop();
    let (d, external) = run(&variations(&[(0, 1), (1, 0)]), vec![mesh], shade_and_palette());
    assert_eq!(d.meshes.len(), 1);
    assert_eq!(d.meshes[0].shader, 0);
    assert!(external.is_empty());
}

#[test]
fn a_mesh_on_a_shader_without_a_palette_is_not_touched() {
    let plain = shader(&[(param::DIFFUSE_TEX, "plain")]);
    let mesh = Mesh { shader: 1, ..mesh_with_slots(&[0, 1]) };
    let d = drawable(vec![mesh_with_slots(&[0]), mesh], vec![vehicle_shader(), plain], shade_and_palette());
    let mut drawables = vec![("wagon".to_owned(), d)];
    let mut external = Vec::new();
    apply(&variations(&[(0, 1)]), "wagon", &mut drawables, &mut external);
    let d = &drawables[0].1;
    assert_eq!(d.meshes.len(), 2);
    assert_eq!(d.meshes[1].colors.len(), 6, "colours of an unpainted shader are real colours");
}

#[test]
fn a_drawable_without_palette_shaders_is_left_as_it_is() {
    let d = drawable(vec![mesh_with_slots(&[0])], vec![shader(&[(param::DIFFUSE_TEX, "plain")])], Vec::new());
    let mut drawables = vec![("x".to_owned(), d)];
    let mut external = Vec::new();
    apply(&HashMap::new(), "x", &mut drawables, &mut external);
    assert!(external.is_empty());
    assert_eq!(drawables[0].1.meshes[0].colors.len(), 3);
}

#[test]
fn a_tint_palette_colours_by_column_and_the_grey_lies_over_it() {
    let tinted = shader(&[(param::LYR0_DIFFUSE_TEX, "shade"), (param::TINT_PALETTE_TEX, "thing_pal")]);
    let textures = vec![
        texture("thing_pal", 2, 1, vec![255, 0, 0, 255, 0, 255, 0, 255]),
        texture("shade", 1, 1, vec![128, 128, 128, 255]),
    ];
    let d = drawable(vec![mesh_with_slots(&[1])], vec![tinted], textures);
    let mut drawables = vec![("thing".to_owned(), d)];
    let mut external = Vec::new();
    apply(&HashMap::new(), "thing", &mut drawables, &mut external);
    let baked = &external[0].1.textures;
    assert_eq!(baked[0].name, "shade+thing_pal#1");
    assert_eq!(baked[0].data, [1, 255, 1, 255]);
}
