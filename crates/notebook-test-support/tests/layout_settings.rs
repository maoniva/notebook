use notebook_test_support::{Recipe, make_generated_library, time_layout_settings};

use crate::support::new_test_folder;

#[test]
fn each_layout_setting_is_changed_20_times_and_one_over_the_appearance_preview() {
    let test_folder = new_test_folder();
    let path = test_folder.path().join("small.sqlite");
    make_generated_library(&Recipe::SMALL, &path).expect("the small library is made");
    let mut out = Vec::new();

    time_layout_settings(path, &mut out).expect("the changes are timed");

    let written = String::from_utf8(out).expect("the times are words");
    let changes_of = |setting: &str| {
        let start = format!("change layout setting {setting}: ms=");
        written
            .lines()
            .filter(|line| line.starts_with(&start))
            .count()
    };
    assert_eq!(changes_of("font"), 20);
    assert_eq!(changes_of("weight"), 20);
    assert_eq!(changes_of("line height"), 20);
    assert_eq!(changes_of("text width"), 20);
    assert_eq!(changes_of("paragraph spacing"), 20);
    assert_eq!(changes_of("first line indent"), 20);
    assert_eq!(changes_of("list item spacing"), 20);
    let drags_over_the_appearance_preview = written
        .lines()
        .filter(|line| line.starts_with("drag over appearance preview: ms="))
        .count();
    assert_eq!(drags_over_the_appearance_preview, 20);
    assert_eq!(written.lines().count(), 160);
}
