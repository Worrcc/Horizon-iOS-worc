//! A client mod that never imports `client-render-registry`: it must keep
//! instantiating and its API floor stays below level 93.
use horizon_mod_sdk::{Mod, Registration};

struct Legacy;

impl Mod for Legacy {
    fn init() -> Result<(Self, Registration), String> {
        Ok((Self, Registration::new()))
    }
}

horizon_mod_sdk::export_mod!(Legacy);
