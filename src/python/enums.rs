//! Python enums generated from `internal`'s `flags!`, `int_enum!` and
//! `string_enum!` types.
//!
//! The classes themselves are plain Python (`IntFlag`, `IntEnum`, `str`
//! `Enum`) in the generated `python/rcrd/enums.py`, written by the stub
//! generator from the information registered here. On the Rust side
//! [`enum_hook!`] makes each type:
//!
//! * convert to an instance of its Python class (falling back to the raw
//!   value for values this version doesn't know, or when `rcrd.enums` can't
//!   be imported);
//! * extractable from Python (the enum member, or a raw `int`/`str`).

/// The kinds of Python enums.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnumKind {
    /// The enum is an ``enum.IntFlag``.
    Flags,
    /// The enum is an ``enum.IntEnum``.
    Int,
    /// The enum is a string enum.
    Str,
}

/// An enum that is available in Python.
#[doc(hidden)]
pub struct EnumClass {
    /// The name of the enum.
    pub name: &'static str,
    /// The kind of the enum.
    pub kind: EnumKind,
    /// The documentation of the enum.
    pub doc: &'static str,
    /// The name, value and documentation of each member.
    pub members: fn() -> Vec<(String, String, &'static str)>,
}

inventory::collect!(EnumClass);

/// Returns every enum that is available in Python.
pub fn classes() -> impl Iterator<Item = &'static EnumClass> {
    inventory::iter::<EnumClass>.into_iter()
}

/// Converts a name such as ``GuildText`` to ``GUILD_TEXT``.
pub fn upper_snake(name: &str) -> String {
    let mut out = String::with_capacity(name.len() + 4);
    let chars: Vec<char> = name.chars().collect();
    for (i, c) in chars.iter().enumerate() {
        let next_lower = chars.get(i + 1).is_some_and(|n| n.is_lowercase());
        if c.is_uppercase()
            && i > 0
            && (chars[i - 1].is_lowercase() || chars[i - 1].is_ascii_digit() || next_lower)
        {
            out.push('_');
        }
        out.extend(c.to_uppercase());
    }
    out
}

/// Returns the Python class of an enum, if ``rcrd.enums`` can be imported.
#[doc(hidden)]
pub fn python_class<'py>(
    py: pyo3::Python<'py>,
    cell: &pyo3::sync::PyOnceLock<Option<pyo3::Py<pyo3::PyAny>>>,
    name: &str,
) -> Option<pyo3::Bound<'py, pyo3::PyAny>> {
    use pyo3::prelude::*;
    cell.get_or_init(py, || {
        py.import("rcrd.enums")
            .and_then(|module| module.getattr(name))
            .ok()
            .map(Bound::unbind)
    })
    .as_ref()
    .map(|class| class.bind(py).clone())
}

/// Makes an enum available in Python.
macro_rules! enum_hook {
    (@topy $name:ident, $raw:expr) => {
        impl $crate::python::convert::ToPy for $name {
            /// Converts the value to a Python object.
            fn to_py<'py>(&self, py: ::pyo3::Python<'py>) -> ::pyo3::PyResult<::pyo3::Bound<'py, ::pyo3::PyAny>> {
                use ::pyo3::types::PyAnyMethods;
                /// The Python class of the enum.
                static CLASS: ::pyo3::sync::PyOnceLock<Option<::pyo3::Py<::pyo3::PyAny>>> = ::pyo3::sync::PyOnceLock::new();
                let raw = ::pyo3::IntoPyObjectExt::into_bound_py_any($raw(self), py)?;
                match $crate::python::enums::python_class(py, &CLASS, stringify!($name)) {
                    Some(class) => Ok(class.call1((&raw,)).unwrap_or(raw)),
                    None => Ok(raw),
                }
            }
        }
    };
    (flags $(#[$($meta:tt)*])* $name:ident : $repr:ty [$($(#[$($fmeta:tt)*])* $flag:ident),*]) => {
        $crate::python::enums::enum_hook!(@topy $name, |value: &$name| value.bits());

        impl<'a, 'py> ::pyo3::FromPyObject<'a, 'py> for $name {
            /// The error returned when the operation fails.
            type Error = ::pyo3::PyErr;
            /// Converts a Python argument to the Rust type.
            fn extract(obj: ::pyo3::Borrowed<'a, 'py, ::pyo3::PyAny>) -> ::pyo3::PyResult<Self> {
                Ok(Self::from_bits_retain(::pyo3::types::PyAnyMethods::extract::<$repr>(&*obj)?))
            }
        }

        ::inventory::submit! {
            $crate::python::enums::EnumClass {
                name: stringify!($name),
                doc: $crate::python::stubs::doc_text!($(#[$($meta)*])*),
                kind: $crate::python::enums::EnumKind::Flags,
                members: || vec![$((stringify!($flag).to_owned(), $name::$flag.bits().to_string(), $crate::python::stubs::doc_text!($(#[$($fmeta)*])*))),*],
            }
        }
    };
    (int $(#[$($meta:tt)*])* $name:ident : $repr:ty [$($(#[$($vmeta:tt)*])* $variant:ident = $value:literal),*]) => {
        $crate::python::enums::enum_hook!(@topy $name, |value: &$name| value.value());

        impl<'a, 'py> ::pyo3::FromPyObject<'a, 'py> for $name {
            /// The error returned when the operation fails.
            type Error = ::pyo3::PyErr;
            /// Converts a Python argument to the Rust type.
            fn extract(obj: ::pyo3::Borrowed<'a, 'py, ::pyo3::PyAny>) -> ::pyo3::PyResult<Self> {
                Ok(Self::from_value(::pyo3::types::PyAnyMethods::extract::<$repr>(&*obj)?))
            }
        }

        ::inventory::submit! {
            $crate::python::enums::EnumClass {
                name: stringify!($name),
                doc: $crate::python::stubs::doc_text!($(#[$($meta)*])*),
                kind: $crate::python::enums::EnumKind::Int,
                members: || vec![$(($crate::python::enums::upper_snake(stringify!($variant)), ($value as i128).to_string(), $crate::python::stubs::doc_text!($(#[$($vmeta)*])*))),*],
            }
        }
    };
    (str $(#[$($meta:tt)*])* $name:ident [$($(#[$($vmeta:tt)*])* $variant:ident = $value:literal),*]) => {
        $crate::python::enums::enum_hook!(@topy $name, |value: &$name| value.as_str().to_owned());

        impl<'a, 'py> ::pyo3::FromPyObject<'a, 'py> for $name {
            /// The error returned when the operation fails.
            type Error = ::pyo3::PyErr;
            /// Converts a Python argument to the Rust type.
            fn extract(obj: ::pyo3::Borrowed<'a, 'py, ::pyo3::PyAny>) -> ::pyo3::PyResult<Self> {
                let value: String = ::pyo3::types::PyAnyMethods::extract(&*obj)?;
                Ok(Self::from(value.as_str()))
            }
        }

        ::inventory::submit! {
            $crate::python::enums::EnumClass {
                name: stringify!($name),
                doc: $crate::python::stubs::doc_text!($(#[$($meta)*])*),
                kind: $crate::python::enums::EnumKind::Str,
                members: || vec![$(($crate::python::enums::upper_snake(stringify!($variant)), format!("{:?}", $value), $crate::python::stubs::doc_text!($(#[$($vmeta)*])*))),*],
            }
        }
    };
}

pub(crate) use enum_hook;
