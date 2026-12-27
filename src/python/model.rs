//! Python classes generated from the `internal` models.
//!
//! `internal`'s `#[apply(api_model)]` / `#[apply(attachable)]` emit their
//! struct through [`model_hook!`], which makes it a `#[pyclass]` and adds:
//!
//! * attribute access for every field (`message.author.id`), using the Rust
//!   field names, converted by [`ToPy`](super::convert::ToPy): models become
//!   instances of their class, IDs `int`, other data `dict`/`list`/... ; the
//!   converted value is remembered, see [`memo`](super::memo);
//! * `to_dict()` (the Discord wire format, IDs as `int`) and
//!   `Class.from_dict(data)`;
//! * `__repr__`, `__dir__`;
//! * registration in the module.
//!
//! All of it comes from the field list, so a Rust model change shows up in
//! Python without editing the bindings: nothing here can fall out of sync.
//! Hidden fields (the REST client and the hashes of images, see [`is_hidden`])
//! are never exposed.
//!
//! Hand-written methods go in their own `#[pymethods] impl` blocks (enabled
//! by PyO3's `multiple-pymethods`); see `super::methods`. Most fields use
//! `__getattr__`. The ID uses a descriptor so Python's runtime structural
//! checks can see it without calling `__getattr__`.

use pyo3::prelude::*;

#[doc(hidden)]
pub struct ModelClass {
    pub name: &'static str,
    pub fields: &'static [(&'static str, &'static str, &'static str)],
    pub add: fn(&Bound<'_, PyModule>) -> PyResult<()>,
}

inventory::collect!(ModelClass);

pub fn classes() -> impl Iterator<Item = &'static ModelClass> {
    inventory::iter::<ModelClass>.into_iter()
}

pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    for class in classes() {
        (class.add)(module)?;
    }
    Ok(())
}

/// Whether a field is only used by the library. Images are exposed as an `Asset`, not as their hash.
pub fn is_hidden(field: &str) -> bool {
    field.ends_with("_hash")
}

macro_rules! model_hook {
    (
        $(#[$meta:meta])*
        $vis:vis struct ChannelData {
            $($( #[$($fmeta:tt)*] )* $fvis:vis $field:ident : $fty:ty),* $(,)?
        }
        hidden { $($hidden:tt)* }
    ) => {
        $(#[$meta])*
        /// The data shared by every type of channel.
        $vis struct ChannelData {
            $($( #[$($fmeta)*] )* $fvis $field: $fty,)*
            $($hidden)*
        }
        $crate::python::model::model_hook!(@fields ChannelData [$($field),*] [binding_data]);

        impl ChannelData {
            /// The name, Rust type and documentation of each field.
            pub(crate) const PYTHON_FIELDS: &'static [(&'static str, &'static str, &'static str)] =
                &[$((stringify!($field), stringify!($fty), $crate::python::stubs::doc_text!($(#[$($fmeta)*])*))),*];
        }
    };
    (
        $(#[$meta:meta])*
        $vis:vis struct $name:ident $($rest:tt)*
    ) => {
        $crate::python::model::model_hook!(@flags $name [$(#[$meta])* $vis struct $name $($rest)*]);
    };
    // Interactions are the only models that Python subclasses are created from.
    (@flags Interaction [$($item:tt)*]) => {
        $crate::python::model::model_hook!(@model [subclass] $($item)*);
    };
    (@flags $name:ident [$($item:tt)*]) => {
        $crate::python::model::model_hook!(@model [] $($item)*);
    };
    (
        @model [$($flag:ident)?]
        $(#[$meta:meta])*
        $vis:vis struct $name:ident {
            $(
                $( #[$($fmeta:tt)*] )*
                $fvis:vis $field:ident : $fty:ty
            ),* $(,)?
        }
        $(hidden {
            $(
                $(#[$hmeta:meta])*
                $hvis:vis $hfield:ident : $hty:ty
            ),* $(,)?
        })?
    ) => {
        #[::pyo3::pyclass(frozen, from_py_object, module = "rcrd" $(, $flag)?)]
        $(#[$meta])*
        $vis struct $name {
            $(
                $( #[$($fmeta)*] )*
                $fvis $field: $fty,
            )*
            $($(
                $(#[$hmeta])*
                $hvis $hfield: $hty,
            )*)?
        }

        $crate::python::model::model_hook!(@fields $name [$($field),*] [$($($hfield)*)?]);

        impl $crate::python::convert::ToPy for $name {
            /// Converts the value to a Python object.
            fn to_py<'py>(&self, py: ::pyo3::Python<'py>) -> ::pyo3::PyResult<::pyo3::Bound<'py, ::pyo3::PyAny>> {
                ::pyo3::IntoPyObjectExt::into_bound_py_any(::core::clone::Clone::clone(self), py)
            }
        }

        $($crate::python::model::model_hook!(@id $name $field);)*

        #[::pyo3::pymethods]
        impl $name {
            /// Returns a field of the object.
            ///
            /// Raises
            /// -------
            /// AttributeError
            ///     The field does not exist.
            fn __getattr__<'py>(
                &self,
                py: ::pyo3::Python<'py>,
                name: &str,
            ) -> ::pyo3::PyResult<::pyo3::Bound<'py, ::pyo3::PyAny>> {
                $crate::python::convert::PyFields::py_field(self, py, name).unwrap_or_else(|| {
                    Err(::pyo3::exceptions::PyAttributeError::new_err(format!(
                        "'{}' object has no attribute '{}'",
                        stringify!($name),
                        name
                    )))
                })
            }

            /// Returns the names of the object's methods and fields.
            fn __dir__(slf: &::pyo3::Bound<'_, Self>) -> ::pyo3::PyResult<Vec<String>> {
                $crate::python::convert::dir_with_fields(slf.as_any(), <Self as $crate::python::convert::PyFields>::FIELDS)
            }

            /// Returns the representation of the object.
            fn __repr__(&self, py: ::pyo3::Python<'_>) -> ::pyo3::PyResult<String> {
                $crate::python::convert::repr(py, stringify!($name), self)
            }

            #[allow(clippy::wrong_self_convention)]
            /// Converts the object to a dictionary in Discord's format.
            ///
            /// Returns
            /// --------
            /// dict[:class:`str`, Any]
            ///     The data of the object.
            fn to_dict<'py>(&self, py: ::pyo3::Python<'py>) -> ::pyo3::PyResult<::pyo3::Bound<'py, ::pyo3::PyAny>> {
                $crate::python::convert::to_py_serde(py, self)
            }

            /// Creates an object from a dictionary in Discord's format.
            ///
            /// Parameters
            /// -----------
            /// data: Mapping[:class:`str`, Any]
            ///     The data of the object.
            /// http: :class:`Http` | :data:`None`
            ///     The HTTP client the object uses to make requests.
            ///
            /// Returns
            /// --------
            #[doc = concat!(":class:`", stringify!($name), "`")]
            ///     The created object.
            #[staticmethod]
            #[pyo3(signature = (data, http = None))]
            fn from_dict(
                data: &::pyo3::Bound<'_, ::pyo3::PyAny>,
                http: ::core::option::Option<$crate::python::http::PyHttp>,
            ) -> ::pyo3::PyResult<Self> {
                let mut value: Self = $crate::python::convert::from_py(data)?;
                let http = http.as_ref().map_or($crate::internal::http::Http::detached(), |http| &http.0);
                $crate::internal::models::Attach::attach(&mut value, http);
                Ok(value)
            }
        }

        ::inventory::submit! {
            $crate::python::model::ModelClass {
                name: stringify!($name),
                fields: &[$((stringify!($field), stringify!($fty), $crate::python::stubs::doc_text!($(#[$($fmeta)*])*))),*],
                add: |module| ::pyo3::types::PyModuleMethods::add_class::<$name>(module),
            }
        }
    };
    (@fields $name:ident [$($field:ident),*] [$($hidden:ident)*]) => {
        impl $crate::python::convert::PyFields for $name {
            /// The names of the fields.
            const FIELDS: &'static [&'static str] = &[$(stringify!($field)),*];

            #[allow(unreachable_code)]
            fn memo(&self) -> ::core::option::Option<&$crate::python::memo::FieldMemo> {
                $($crate::python::model::model_hook!(@memo self $hidden);)*
                None
            }

            #[allow(clippy::needless_borrow, unused_imports, unused_variables)]
            fn convert_field<'py>(
                &self,
                py: ::pyo3::Python<'py>,
                name: &str,
            ) -> ::core::option::Option<::pyo3::PyResult<::pyo3::Bound<'py, ::pyo3::PyAny>>> {
                use $crate::python::convert::{Probe, ProbeToPy, ToPyFallback};
                if $crate::python::model::is_hidden(name) {
                    return None;
                }
                match name {
                    $(stringify!($field) => Some((&Probe(&self.$field)).probe_to_py(py)),)*
                    _ => None,
                }
            }
        }
    };
    (@memo $self:ident binding_data) => { return Some(&$self.binding_data) };
    (@memo $self:ident $hidden:ident) => {};
    (@id $name:ident id) => {
        #[::pyo3::pymethods]
        impl $name {
            /// :class:`int`: The object's ID.
            #[getter(id)]
            #[allow(clippy::needless_borrow, unused_imports)]
            fn py_id<'py>(&self, py: ::pyo3::Python<'py>) -> ::pyo3::PyResult<::pyo3::Bound<'py, ::pyo3::PyAny>> {
                use $crate::python::convert::{Probe, ProbeToPy, ToPyFallback};
                (&Probe(&self.id)).probe_to_py(py)
            }
        }
    };
    (@id $name:ident $field:ident) => {};
}

pub(crate) use model_hook;
