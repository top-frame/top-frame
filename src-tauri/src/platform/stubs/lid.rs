//! Windows and Linux stand-in for `lid`: these machines have no clamshell state to read, so the
//! lid action never triggers. External displays are counted (see platform::displays).
#![allow(dead_code)]

pub fn closed() -> Option<bool> {
    None
}

pub fn has_lid() -> bool {
    false
}

pub fn watch(_f: impl Fn(bool) + Send + Sync + 'static) {}

pub fn external_displays() -> usize {
    crate::platform::displays::external()
}
