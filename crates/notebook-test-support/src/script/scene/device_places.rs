use geometry::{Scale, Size};

use super::hosts::read_host;
use super::launch_conditions::read_app_area;
use super::{HostKind, Scene, SceneLines, set_once};
use crate::script::Failure;
use crate::script::words::Values;

/// What one device of a scene of several devices has of its own in place of the scene's.
#[derive(Clone, Debug, PartialEq)]
pub struct DevicePlace {
    first_line: usize,
    device: String,
    host: Option<HostKind>,
    app_area: Option<(Size, Scale)>,
}

impl SceneLines {
    pub(super) fn read_host_of_a_device(
        &mut self,
        line: usize,
        values: &mut Values<'_>,
    ) -> Result<(), String> {
        let place = self.place_of_a_device(line, values)?;
        set_once(&mut place.host, read_host(values)?, "the device's host")
    }

    pub(super) fn read_app_area_of_a_device(
        &mut self,
        line: usize,
        values: &mut Values<'_>,
    ) -> Result<(), String> {
        let place = self.place_of_a_device(line, values)?;
        let app_area = read_app_area(values)?;
        set_once(&mut place.app_area, app_area, "the device's app area")
    }

    fn place_of_a_device(
        &mut self,
        line: usize,
        values: &mut Values<'_>,
    ) -> Result<&mut DevicePlace, String> {
        values.exactly("of")?;
        let device = values.word("a device's name")?.text.clone();
        let held = (self.device_places.iter()).position(|place| place.device == device);
        let index = held.unwrap_or_else(|| {
            self.device_places.push(DevicePlace {
                first_line: line,
                device,
                host: None,
                app_area: None,
            });
            self.device_places.len() - 1
        });
        Ok(&mut self.device_places[index])
    }
}

/// Refuses a line that gives a host or an app area to a device the scene does not name.
pub fn check_device_places(places: &[DevicePlace], devices: &[String]) -> Result<(), Failure> {
    places
        .iter()
        .find(|place| !devices.contains(&place.device))
        .map_or(Ok(()), |place| {
            Err(Failure {
                line: place.first_line,
                message: format!("the scene names no device {}", place.device),
            })
        })
}

impl Scene {
    /// The scene as `device` starts in it: at its own app area where a line gives it one.
    pub fn of_device(&self, device: &str) -> Self {
        let mut scene = self.clone();
        if let Some((app_area, scale)) = self.device_place(device).and_then(|own| own.app_area) {
            scene.app_area = app_area;
            scene.scale = scale;
        }
        scene
    }

    /// The host `device` runs under when the script runs under `host`: its own where a line gives it one.
    pub fn host_of_device(&self, device: &str, host: HostKind) -> HostKind {
        self.device_place(device)
            .and_then(|own| own.host)
            .unwrap_or(host)
    }

    fn device_place(&self, device: &str) -> Option<&DevicePlace> {
        (self.device_places.iter()).find(|place| place.device == device)
    }
}
