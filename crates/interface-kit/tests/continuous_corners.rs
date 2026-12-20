use drawing::{Path, PathStep};
use geometry::{Point, Rect, Size};
use interface_kit::continuous_corner_path;

fn written(path: &Path) -> Vec<String> {
    let point = |point: Point| {
        let hundredths = |length: f32| (f64::from(length) * 100.0).round() / 100.0;
        format!("{} {}", hundredths(point.x), hundredths(point.y))
    };
    path.steps()
        .iter()
        .map(|step| match *step {
            PathStep::MoveTo(to) => format!("move {}", point(to)),
            PathStep::LineTo(to) => format!("line {}", point(to)),
            PathStep::CubicTo(first, second, to) => {
                format!("curve {}, {}, {}", point(first), point(second), point(to))
            }
        })
        .collect()
}

#[test]
fn a_shape_with_continuous_corners_follows_the_curve_uikit_draws() {
    let path = continuous_corner_path(
        Rect::new(Point::new(1000.0, 2000.0), Size::new(400.0, 600.0)),
        100.0,
    );
    assert_eq!(
        written(&path),
        vec![
            "move 1152.87 2000",
            "line 1247.13 2000",
            "curve 1291.15 2000, 1313.16 2000, 1333.01 2006.55",
            "line 1336.85 2007.49",
            "curve 1362.72 2016.91, 1383.09 2037.28, 1392.51 2063.15",
            "curve 1400 2086.84, 1400 2108.85, 1400 2152.87",
            "line 1400 2447.13",
            "curve 1400 2491.15, 1400 2513.16, 1393.45 2533.01",
            "line 1392.51 2536.85",
            "curve 1383.09 2562.72, 1362.72 2583.09, 1336.85 2592.51",
            "curve 1313.16 2600, 1291.15 2600, 1247.13 2600",
            "line 1152.87 2600",
            "curve 1108.85 2600, 1086.84 2600, 1066.99 2593.45",
            "line 1063.15 2592.51",
            "curve 1037.28 2583.09, 1016.91 2562.72, 1007.49 2536.85",
            "curve 1000 2513.16, 1000 2491.15, 1000 2447.13",
            "line 1000 2152.87",
            "curve 1000 2108.85, 1000 2086.84, 1006.55 2066.99",
            "line 1007.49 2063.15",
            "curve 1016.91 2037.28, 1037.28 2016.91, 1063.15 2007.49",
            "curve 1086.84 2000, 1108.85 2000, 1152.87 2000",
        ]
    );
}

#[test]
fn a_shape_too_small_for_its_corners_has_them_meet_at_the_middle_of_its_shorter_sides() {
    let path = continuous_corner_path(
        Rect::new(Point::new(0.0, 0.0), Size::new(60.0, 20.0)),
        100.0,
    );
    let steps = written(&path);
    assert_eq!(
        steps[..7],
        [
            "move 10 0",
            "line 50 0",
            "curve 52.88 0, 54.32 0, 55.62 0.43",
            "line 55.87 0.49",
            "curve 57.56 1.11, 58.89 2.44, 59.51 4.13",
            "curve 60 5.68, 60 7.12, 60 10",
            "line 60 10",
        ]
    );
}

#[test]
fn a_corner_radius_below_zero_gives_square_corners() {
    let path = continuous_corner_path(Rect::new(Point::new(0.0, 0.0), Size::new(60.0, 20.0)), -5.0);
    let steps = written(&path);
    assert_eq!(
        steps[..8],
        [
            "move 0 0",
            "line 60 0",
            "curve 60 0, 60 0, 60 0",
            "line 60 0",
            "curve 60 0, 60 0, 60 0",
            "curve 60 0, 60 0, 60 0",
            "line 60 20",
            "curve 60 20, 60 20, 60 20",
        ]
    );
}

#[test]
fn a_height_below_zero_gives_square_corners() {
    let path = continuous_corner_path(Rect::new(Point::new(0.0, 0.0), Size::new(60.0, -20.0)), 5.0);
    let steps = written(&path);
    assert_eq!(
        steps[..8],
        [
            "move 0 0",
            "line 60 0",
            "curve 60 0, 60 0, 60 0",
            "line 60 0",
            "curve 60 0, 60 0, 60 0",
            "curve 60 0, 60 0, 60 0",
            "line 60 -20",
            "curve 60 -20, 60 -20, 60 -20",
        ]
    );
}
