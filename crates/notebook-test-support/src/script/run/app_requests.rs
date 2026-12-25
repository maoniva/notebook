use host_contract::HostRequest;

use super::ScriptRun;

impl ScriptRun {
    pub(super) fn take_requests(&mut self) {
        let requests = self.host.take_requests();
        for request in &requests {
            match request {
                HostRequest::PointerShape(shape) => self.pointer_shape = Some(*shape),
                HostRequest::SetAppearance(appearance) => {
                    self.appearance_asked = Some(*appearance);
                }
                _ => {}
            }
        }
        self.haptics.take_requests(&requests);
        self.clipboard.take_requests(&requests);
        self.spell_checker.take_requests(&requests);
        self.text_input_requests.take_requests(&requests);
        for request in &requests {
            if let HostRequest::SetMenuBar(menu_bar) = request {
                self.menu_bar.clone_from(menu_bar);
                self.menu_bar_asked_for = true;
            }
        }
        self.window_growths
            .extend(requests.iter().filter_map(|request| match request {
                HostRequest::GrowWindow { left, right, .. } => Some((*left, *right)),
                _ => None,
            }));
        self.window_chrome_opacities
            .extend(requests.iter().filter_map(|request| match request {
                HostRequest::SetWindowChromeOpacity(opacity) => Some(*opacity),
                _ => None,
            }));
        self.requests.extend(requests);
    }
}
