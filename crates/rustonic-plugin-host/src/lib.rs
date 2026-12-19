//! Plugin hosting for Rustonic.
//!
//! Today this crate reads the plugin database written by
//! [RustonicScanner](https://github.com/eulercodes/RustonicScanner). Loading and running
//! plugins (CLAP first, then VST3) is on the roadmap.

mod database;
mod processor;

pub use database::{DatabaseError, Format, PluginDatabase, PluginEntry, Status, SUPPORTED_SCHEMA};
pub use processor::AudioProcessor;
