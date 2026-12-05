//! Tests of `drawing` through its public interface.

use drawing::Colour;

#[test]
fn a_see_through_colour_over_an_opaque_one_mixes_by_its_alpha() {
    let paper = Colour::opaque(255, 254, 252);
    let shadow = Colour {
        red: 0,
        green: 0,
        blue: 0,
        alpha: 20,
    };
    let bar_fill = Colour {
        red: 255,
        green: 254,
        blue: 252,
        alpha: 235,
    };

    assert_eq!(shadow.over(paper), Colour::opaque(235, 234, 232));
    assert_eq!(
        bar_fill.over(shadow.over(paper)),
        Colour::opaque(253, 252, 250)
    );
}

#[test]
fn an_opaque_colour_over_another_is_itself_and_a_clear_one_leaves_what_is_under_it() {
    let under = Colour::opaque(18, 18, 18);

    assert_eq!(
        Colour::opaque(28, 27, 24).over(under),
        Colour::opaque(28, 27, 24)
    );
    assert_eq!(
        Colour {
            red: 255,
            green: 255,
            blue: 255,
            alpha: 0
        }
        .over(under),
        under
    );
}

#[test]
fn a_font_gives_the_bytes_of_a_table_it_has_and_none_for_one_it_lacks() {
    let inter: &'static [u8] = include_bytes!("../../../assets/fonts/Inter-Latin.ttf");
    let font = drawing::FontData::new(std::sync::Arc::new(inter), 0);
    let head = font.table(*b"head").unwrap();
    assert_eq!(head.len(), 54);
    assert_eq!(head[18..20], 2048_u16.to_be_bytes());
    assert_eq!(font.table(*b"sbix"), None);
}

fn inter() -> drawing::FontData {
    let inter: &'static [u8] = include_bytes!("../../../assets/fonts/Inter-Latin.ttf");
    drawing::FontData::new(std::sync::Arc::new(inter), 0)
}

fn to_a_tenth(axes: &[drawing::VariationAxisValue]) -> Vec<(&[u8; 4], f32)> {
    axes.iter()
        .map(|axis| (&axis.tag, (axis.value * 10.0).round() / 10.0))
        .collect()
}

#[test]
fn normalized_coordinates_set_each_axis_back_through_the_fonts_avar_and_fvar_tables() {
    assert_eq!(
        to_a_tenth(&inter().variation_axis_values(&[0, 8847])),
        [(b"opsz", 14.0), (b"wght", 700.0)]
    );
    assert_eq!(
        to_a_tenth(&inter().variation_axis_values(&[16384, 4423])),
        [(b"opsz", 32.0), (b"wght", 550.0)]
    );
    assert_eq!(
        to_a_tenth(&inter().variation_axis_values(&[0, -16384])),
        [(b"opsz", 14.0), (b"wght", 100.0)]
    );
}

#[test]
fn an_axis_without_a_coordinate_stays_at_its_default_and_a_font_without_axes_has_none() {
    assert_eq!(
        to_a_tenth(&inter().variation_axis_values(&[])),
        [(b"opsz", 14.0), (b"wght", 400.0)]
    );
    let emoji: &'static [u8] =
        include_bytes!("../../../assets/fonts/test/NotoColorEmoji-Subset.ttf");
    let emoji = drawing::FontData::new(std::sync::Arc::new(emoji), 0);
    assert_eq!(emoji.variation_axis_values(&[0]), []);
}
