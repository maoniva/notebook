/// A plain field merged three ways: the side that changed it from `base`, and `remote`, the server's copy, when
/// both changed it to different values or when there is no base.
#[must_use]
pub fn merge_plain<T: PartialEq + Clone>(base: Option<&T>, local: &T, remote: &T) -> T {
    if local == remote || base == Some(remote) {
        local.clone()
    } else {
        remote.clone()
    }
}
