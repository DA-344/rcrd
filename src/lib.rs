//! A library for the Discord API.
//!
//! The library itself is in [`internal`], which can be used from Rust. The Python bindings
//! are only available with the ``python`` feature.

pub mod internal;

#[cfg(feature = "python")]
pub mod python;

// `internal`'s model macros (`api_model`, `attachable`) emit every model
// struct through `crate::model_hook!`. This is the single extension point
// between the pure Rust crate and the bindings: without the `python` feature
// the struct is emitted as written; with it, src/python turns it into a
// Python class.
#[cfg(feature = "python")]
pub(crate) use python::model::model_hook;

#[cfg(not(feature = "python"))]
macro_rules! model_hook {
    (
        $(#[$meta:meta])*
        $vis:vis struct $name:ident { $($body:tt)* }
        $(hidden { $($hidden:tt)* })?
    ) => {
        $(#[$meta])*
        $vis struct $name { $($body)* $($($hidden)*)? }
    };
}

#[cfg(not(feature = "python"))]
pub(crate) use model_hook;

// The data the bindings keep in every `api_model`: the fields that were already converted.
#[cfg(feature = "python")]
pub(crate) use python::memo::FieldMemo as BindingData;

#[cfg(not(feature = "python"))]
#[derive(Debug, Clone, Default)]
pub(crate) struct BindingData;

// Same for `flags!`, `int_enum!` and `string_enum!` (Python enum classes).
#[cfg(feature = "python")]
pub(crate) use python::enums::enum_hook;

#[cfg(not(feature = "python"))]
macro_rules! enum_hook {
    ($($tokens:tt)*) => {};
}

#[cfg(not(feature = "python"))]
pub(crate) use enum_hook;

#[cfg(feature = "python")]
#[pyo3::pymodule]
#[pyo3(name = "_rcrd")]
mod rcrd {
    use pyo3::prelude::*;

    #[pymodule_init]
    fn init(module: &Bound<'_, PyModule>) -> PyResult<()> {
        crate::python::register(module)
    }
}
