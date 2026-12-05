use host_shared::FirstUse;

#[test]
fn each_arrangement_for_a_first_use_is_named_for_what_it_does() {
    let arranged = |warm_up, keep_pipelines| {
        Some(FirstUse {
            warm_up,
            keep_pipelines,
        })
    };
    assert_eq!(
        FirstUse::arrangement_named("nothing"),
        arranged(false, false)
    );
    assert_eq!(
        FirstUse::arrangement_named("warm-up"),
        arranged(true, false)
    );
    assert_eq!(
        FirstUse::arrangement_named("kept-pipelines"),
        arranged(false, true)
    );
    assert_eq!(FirstUse::arrangement_named("both"), arranged(true, true));
    assert_eq!(FirstUse::arrangement_named("warm-up-frame"), None);
    assert_eq!(FirstUse::arrangement_named("everything"), None);
}

#[test]
fn the_programs_keep_the_arrangement_that_warms_up_and_keeps_no_pipelines() {
    assert_eq!(FirstUse::KEPT_ARRANGEMENT, "warm-up");
    assert_eq!(
        FirstUse::arrangement_named(FirstUse::KEPT_ARRANGEMENT),
        Some(FirstUse {
            warm_up: true,
            keep_pipelines: false,
        })
    );
}
