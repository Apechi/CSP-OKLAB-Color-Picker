//! Optional Clip Studio Paint integration through Companion Mode.

mod protocol;
mod scan;
mod worker;

pub use worker::{spawn, CspCommand, CspEvent, CspStatus};
