use crate::script::words::Values;

/// The devices a `devices` line names, and whether they start apart.
pub fn read_devices(values: &mut Values<'_>) -> Result<(Vec<String>, bool), String> {
    let mut devices: Vec<String> = Vec::new();
    let mut apart = false;
    while !values.rest_is_empty() {
        let name = values.word("a device's name")?.text.clone();
        if name == "apart" && values.rest_is_empty() {
            apart = true;
            break;
        }
        if devices.contains(&name) {
            return Err(format!("the device {name} is named twice"));
        }
        devices.push(name);
    }
    if (2..=4).contains(&devices.len()) {
        Ok((devices, apart))
    } else {
        Err("a scene names two to four devices".to_owned())
    }
}
