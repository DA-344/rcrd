//! PyO3 bindings: the native module `rcrd._rcrd`, wrapped by the Python
//! package in `python/rcrd` (the `Client`, the `Cache` protocol, generated
//! enums and stubs).
//!
//! * [`model`]: every `internal` model is a Python class, generated from its
//!   Rust definition (attributes, `to_dict`, `from_dict`, `repr`) and
//!   registered in the module automatically.
//! * [`enums`]: the same for `flags!`/`int_enum!`/`string_enum!` types.
//! * [`convert`]: Rust <-> Python value conversion and argument helpers.
//! * [`error`]: `internal::Error` -> Python exceptions.
//! * [`http`], [`gateway`], [`voice`]: the native `Http`, `File`,
//!   `GatewayClient`, `MemoryCache` and `VoiceConnection` classes, and the
//!   bridge that lets a Python object be the client's cache.
//! * [`component`]: component constructors, `cache_data` builders and
//!   component arguments.
//! * [`memo`]: remembers the converted fields of a model.
//! * `voice_receive`: `AudioFrame`, and what the sinks in `python/rcrd/sinks.py` are built on.
//! * `methods`: the Python methods of the models (`message.reply(...)`).
//! * [`event`]: gateway events to Python.
//! * [`stubs`]: `.pyi` / enum / event file generation.

mod callback;
mod channel;
pub mod component;
pub mod convert;
pub mod enums;
pub mod error;
pub mod event;
pub mod gateway;
pub mod http;
pub mod memo;
mod methods;
pub mod model;
pub mod ratelimit;
pub mod stubs;
#[cfg(feature = "voice")]
pub mod voice;
#[cfg(feature = "voice")]
mod voice_receive;

use pyo3::prelude::*;

pub fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<convert::Unset>()?;
    module.add("UNSET", Py::new(module.py(), convert::Unset)?)?;
    model::register(module)?;
    channel::register(module)?;
    methods::audit_log::register(module)?;
    error::register(module)?;
    http::register(module)?;
    ratelimit::register(module)?;
    gateway::register(module)?;
    #[cfg(feature = "voice")]
    voice::register(module)?;
    Ok(())
}

#[cfg(test)]
mod tests;
