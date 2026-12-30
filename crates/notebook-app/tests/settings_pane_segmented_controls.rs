use geometry::Size;
use host_contract::{
    Appearance, AppearanceAsked, HostRequest, ModifierKey, Modifiers, ServiceRequest,
};
use host_test::ios_state;

use crate::support::{open_small_library_on, type_key};

#[test]
fn choosing_dark_asks_for_it_and_then_measures_each_segmented_control_again() {
    let (mut host, _library_folder) = open_small_library_on(ios_state(Size::new(390.0, 800.0)));
    host.refresh();
    type_key(&mut host, ",", Modifiers::NONE.with(ModifierKey::Command));
    host.refresh();
    host.refresh();
    let mode = host.last_slots_in_sheet()[0].key;
    host.take_requests();

    host.choose_platform_segment(mode, 2);

    let requests = host.take_requests();
    let asked_for_dark = (requests.iter())
        .position(|request| {
            *request == HostRequest::SetAppearance(AppearanceAsked::Always(Appearance::Dark))
        })
        .expect("dark is asked for");
    let measured_after = (requests[asked_for_dark..].iter())
        .filter_map(|request| match request {
            HostRequest::Service {
                service: ServiceRequest::MeasureSegmentedControl { segments },
                ..
            } => Some(segments.as_slice()),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(host.state().preferences.appearance, Appearance::Light);
    assert_eq!(
        measured_after,
        [
            ["System", "Light", "Dark"].as_slice(),
            &["System", "EB Garamond"],
            &["Light", "Semilight", "Regular"],
            &["None", "Written", "Edited"],
        ]
    );
}
