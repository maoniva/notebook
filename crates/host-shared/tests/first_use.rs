use std::sync::Arc;

use drawing::FontData;
use host_shared::{FirstUse, FirstUseArrangement};

fn font() -> FontData {
    FontData::new(Arc::new(vec![0_u8; 4]), 0)
}

#[test]
fn each_arrangement_for_a_first_use_is_named_for_what_it_does() {
    let fonts = vec![font()];
    let arranged = |name| {
        FirstUseArrangement::named(name)
            .map(|arrangement| FirstUse::arranged(arrangement, fonts.clone()))
    };
    assert_eq!(
        arranged("nothing"),
        Some(FirstUse {
            warm_up_fonts: None,
            keep_pipelines: false
        })
    );
    assert_eq!(
        arranged("warm-up-frame"),
        Some(FirstUse {
            warm_up_fonts: Some(fonts.clone()),
            keep_pipelines: false
        })
    );
    assert_eq!(
        arranged("kept-pipelines"),
        Some(FirstUse {
            warm_up_fonts: None,
            keep_pipelines: true
        })
    );
    assert_eq!(
        arranged("both"),
        Some(FirstUse {
            warm_up_fonts: Some(fonts.clone()),
            keep_pipelines: true
        })
    );
    assert_eq!(arranged("everything"), None);
}

#[test]
fn the_programs_keep_the_arrangement_that_does_nothing_for_a_first_use() {
    assert_eq!(
        (
            FirstUseArrangement::KEPT.name(),
            FirstUse::arranged(FirstUseArrangement::KEPT, vec![font()])
        ),
        ("nothing", FirstUse::default())
    );
}

#[test]
fn each_arrangement_is_found_by_its_name() {
    assert_eq!(
        ["nothing", "warm-up-frame", "kept-pipelines", "both"].map(FirstUseArrangement::named),
        [
            Some(FirstUseArrangement::Nothing),
            Some(FirstUseArrangement::WarmUpFrame),
            Some(FirstUseArrangement::KeptPipelines),
            Some(FirstUseArrangement::Both)
        ]
    );
}
