use super::super::*;
use super::support::*;

#[test]
fn a_vehicle_recording_is_a_route_with_markers() {
    let pts = [(0, [0.0, 0.0, 0.0]), (500, [10.0, 0.0, 0.0]), (2500, [10.0, 10.0, 0.0])];
    let (d, stats) = parse_yvr(&recording(&pts)).unwrap();
    assert_eq!((stats.points, stats.skipped, stats.duration), (3, 0, 2.5));
    assert_eq!(d.name, "vehicle recording");
    assert_eq!(labels(&d), ["Route", "Recorded points", "Start and end"]);
    assert_eq!(indices_of(&d, part::ROUTE), 2 * 36);
    assert_eq!(indices_of(&d, part::POINTS), 24);
    assert_eq!(indices_of(&d, part::ENDS), 2 * 24);
}

#[test]
fn garbage_points_are_skipped_and_do_not_set_the_duration() {
    let pts = [(0, [0.0; 3]), (1000, [5.0, 0.0, 0.0]), (9000, [1.0e9, 0.0, 0.0]), (9500, [f32::NAN, 0.0, 0.0])];
    let (_, stats) = parse_yvr(&recording(&pts)).unwrap();
    assert_eq!((stats.points, stats.skipped, stats.duration), (2, 2, 1.0));
}

#[test]
fn a_recording_cut_off_is_an_error() {
    let mut res = recording(&[(0, [0.0; 3])]);
    res.system.truncate(0x40 + 0x10);
    assert!(parse_yvr(&res).is_err());
}

#[test]
fn a_waypoint_recording_counts_and_skips_points() {
    let pts = [[0.0; 3], [3.0, 0.0, 0.0], [f32::INFINITY, 0.0, 0.0], [3.0, 4.0, 0.0]];
    let (d, stats) = parse_ywr(&waypoints(&pts)).unwrap();
    assert_eq!((stats.points, stats.skipped), (3, 1));
    assert_eq!(d.name, "waypoint recording");
    assert_eq!(indices_of(&d, part::ROUTE), 2 * 36);
}

#[test]
fn an_empty_waypoint_recording_has_no_geometry() {
    let (d, stats) = parse_ywr(&waypoints(&[])).unwrap();
    assert!(d.meshes.is_empty());
    assert_eq!(stats.points, 0);
}

#[test]
fn a_single_waypoint_only_gets_an_end_marker() {
    let (d, _) = parse_ywr(&waypoints(&[[1.0, 2.0, 3.0]])).unwrap();
    assert_eq!(labels(&d), ["Start and end"]);
}

#[test]
fn too_many_waypoints_are_refused() {
    let mut res = waypoints(&[]);
    res.system[0x20..0x24].copy_from_slice(&70000u32.to_le_bytes());
    match parse_ywr(&res) {
        Err(ResourceError::Format(m)) => assert_eq!(m, "implausible waypoint count 70000"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn plausible_positions_are_finite_and_on_the_map() {
    assert!(plausible([19999.0, -19999.0, 0.0]));
    assert!(!plausible([20000.0, 0.0, 0.0]));
    assert!(!plausible([0.0, f32::NAN, 0.0]));
    assert!(!plausible([0.0, 0.0, f32::NEG_INFINITY]));
}

#[test]
fn line_size_follows_the_extent_within_limits() {
    assert_eq!(line_size(std::iter::empty()), 0.4);
    assert_eq!(line_size([[1.0, 1.0, 0.0]].into_iter()), 0.4);
    assert_eq!(line_size([[0.0; 3], [150.0, 30.0, 0.0]].into_iter()), 0.5);
    assert_eq!(line_size([[0.0; 3], [0.0, 90000.0, 0.0]].into_iter()), 8.0);
}

#[test]
fn files_are_dispatched_by_extension_ignoring_case() {
    let (d, _) = parse(&waypoints(&[[0.0; 3], [1.0, 0.0, 0.0]]), "YWR").unwrap();
    assert_eq!(d.name, "waypoint recording");
    let (d, _) = parse(&ynd(&[], 0, &[]), "ynd").unwrap();
    assert_eq!(d.name, "path nodes");
    match parse(&ynd(&[], 0, &[]), "Txt") {
        Err(ResourceError::Format(m)) => assert_eq!(m, "not a path file: .txt"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn path_files_are_recognised_by_name() {
    for name in ["a.ynd", "B.YVR", "c.d.ywr", "x.Ynv"] {
        assert!(is_path_file(name), "{name}");
    }
    assert!(!is_path_file("a.ydr"));
    assert!(!is_path_file("ynd"));
}
