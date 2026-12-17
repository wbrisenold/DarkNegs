//! Linux builds do not bundle an update service. Packaged releases use the
//! distro package manager or the published release archive.

pub fn configured() -> bool {
    false
}
pub fn start(_automatic: bool) -> bool {
    false
}
pub fn check(_with_ui: bool) {}
pub fn set_automatic(_on: bool) {}
pub fn last_check() -> Option<String> {
    None
}
pub fn set_busy(_busy: bool) {}
pub fn stop() {}
pub fn quit_requests() -> Option<async_channel::Receiver<()>> {
    None
}
