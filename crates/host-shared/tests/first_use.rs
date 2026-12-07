use host_shared::{FirstUse, FirstUseArrangement};

#[test]
fn each_arrangement_for_a_first_use_is_named_for_what_it_does() {
    let arranged = |name| FirstUseArrangement::named(name).map(FirstUse::arranged);
    let doing = |warm_up, keep_pipelines| {
        Some(FirstUse {
            warm_up,
            keep_pipelines,
        })
    };
    assert_eq!(arranged("nothing"), doing(false, false));
    assert_eq!(arranged("warm-up"), doing(true, false));
    assert_eq!(arranged("kept-pipelines"), doing(false, true));
    assert_eq!(arranged("both"), doing(true, true));
    assert_eq!(arranged("warm-up-frame"), None);
    assert_eq!(arranged("everything"), None);
}

#[test]
fn the_programs_keep_the_arrangement_that_warms_up_and_keeps_no_pipelines() {
    assert_eq!(
        (
            FirstUseArrangement::KEPT.name(),
            FirstUse::arranged(FirstUseArrangement::KEPT)
        ),
        (
            "warm-up",
            FirstUse {
                warm_up: true,
                keep_pipelines: false
            }
        )
    );
}

#[test]
fn each_arrangement_is_found_by_its_name() {
    assert_eq!(
        ["nothing", "warm-up", "kept-pipelines", "both"].map(FirstUseArrangement::named),
        [
            Some(FirstUseArrangement::Nothing),
            Some(FirstUseArrangement::WarmUp),
            Some(FirstUseArrangement::KeptPipelines),
            Some(FirstUseArrangement::Both)
        ]
    );
}
