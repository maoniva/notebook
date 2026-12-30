use host_contract::{HostAbilities, Sheets};
use reactive_values::{Reactive, Readable, derived_for_kit};

use crate::panel::{PanelContent, panel};
use crate::picked_version::{Version, VersionChoice, VersionOnEachPlatform};
use crate::view_tree::{
    OverlayOpening, PageBehindSheet, Property, Sent, SheetOpening, ShownWhen, View,
    component_set_up_by,
};

mod in_platform_sheet;

use in_platform_sheet::in_platform_sheet;

/// The version of a [`View::sheet`] wanted on each platform, where its use does not say otherwise: the platform's sheet
/// on an iPhone or an iPad, and the kit's [`panel`] elsewhere (ADR 0024).
pub const SHEET_VERSIONS: VersionOnEachPlatform = VersionOnEachPlatform {
    ios: Version::Platform,
    macos: Version::Drawn,
    linux: Version::Drawn,
};

/// The version of a sheet that shows on a host with these `abilities`, where its use wants the versions `wanted`.
#[must_use]
pub fn sheet_version_on(wanted: VersionOnEachPlatform, abilities: &HostAbilities) -> Version {
    VersionChoice {
        wanted,
        host_can_show: |abilities| abilities.sheets == Sheets::Shown,
    }
    .picked_on(abilities)
}

/// What a sheet holds, and the action that closes it.
#[derive(Debug)]
pub struct Sheet<P, A> {
    /// The name of the component its content is, for the kit's reports.
    pub name: &'static str,
    /// Makes what it holds and is called, each time it opens, in a scope inside its opener's, from its props and the
    /// sheet's `close`, which the content closes with too.
    pub content: fn(P, A) -> PanelContent<A>,
    /// The height its content wants inside the platform's sheet, in pixels, without what the platform adds.
    pub platform_sheet_height: f32,
    /// What the person can do on the page behind the platform's sheet. The panel leaves the page behind it in reach.
    pub page_behind: PageBehindSheet,
    /// The action the kit sends when the person closes it, which turns the value that shows it false.
    pub close: A,
}

impl<A: Clone + 'static> View<A> {
    /// The view opening a sheet while a property's value is true.
    ///
    /// It is an adaptive component, which opens the version of [`SHEET_VERSIONS`] where the host can show it
    /// ([`Sheets::Shown`]), and the drawn one elsewhere. Both hold the content's body, are described as a dialog labelled
    /// by its title, and have the keyboard's focus as they open. The version is picked again when the host's abilities
    /// change.
    ///
    /// The drawn one is a [`panel`], opened as [`Self::overlay_of_views`] opens one.
    ///
    /// The platform's is opened as [`Self::platform_sheet`] opens one. Its title scrolls with its body under a tick at the
    /// top right, named `sheet done`, which closes it, and it draws no background, which is the platform's.
    #[must_use]
    pub fn sheet<P: Copy + 'static>(
        self,
        shown: impl Property<bool> + Copy,
        props: P,
        sheet: Sheet<P, A>,
    ) -> Self {
        let wanted = Reactive::new_for_kit("sheet versions wanted", SHEET_VERSIONS);
        self.sheet_wanting(wanted, shown, props, sheet)
    }

    /// The view opening the [`Self::sheet`] whose use wants the versions `wanted`, such as [`SHEET_VERSIONS`] with another
    /// on one platform.
    #[must_use]
    pub fn sheet_wanting<P: Copy + 'static>(
        mut self,
        wanted: impl Property<VersionOnEachPlatform> + Copy,
        shown: impl Property<bool> + Copy,
        props: P,
        sheet: Sheet<P, A>,
    ) -> Self {
        let Sheet {
            name,
            content,
            platform_sheet_height,
            page_behind,
            close,
        } = sheet;
        let host_abilities = Reactive::new_for_kit("host abilities for a sheet", None);
        let open_as = move |version: Version| {
            derived_for_kit("sheet version shows", move || {
                shown.read_with(|shown| *shown)
                    && wanted.read_with(|wanted| {
                        host_abilities.with(|abilities| {
                            (abilities.as_ref()).is_some_and(|abilities| {
                                sheet_version_on(*wanted, abilities) == version
                            })
                        })
                    })
            })
        };
        let opening = |version, view: fn(PanelContent<A>) -> Self, in_sheet| {
            let close_from_content = close.clone();
            OverlayOpening {
                shown_when: ShownWhen {
                    shown: open_as(version),
                    set_up: Box::new(move || {
                        component_set_up_by(name, || {
                            view(content(props, close_from_content.clone()))
                        })
                    }),
                },
                close: Some(Sent::Action(close.clone())),
                sheet: in_sheet,
                host_abilities: Some(host_abilities),
            }
        };
        self.overlays.extend([
            opening(Version::Drawn, panel, None),
            opening(
                Version::Platform,
                in_platform_sheet,
                Some(SheetOpening {
                    height: platform_sheet_height,
                    page_behind,
                }),
            ),
        ]);
        self
    }
}
