use host_contract::RequestId;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ServiceIds {
    last: u64,
}

impl ServiceIds {
    pub const fn next_id(&mut self) -> RequestId {
        self.last += 1;
        RequestId(self.last)
    }
}
