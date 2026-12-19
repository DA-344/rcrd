//! Rust <-> Python conversion for models.
//!
//! * [`ToPy`]: typed conversion. Models with a Python class become instances
//!   of it, IDs become `int`, `Option`/`Vec`/`Box` recurse.
//! * Anything else falls back to serde ([`to_py_serde`]): structs become
//!   `dict`, sequences `list`, enums their wire value. A `Snowflake` nested in
//!   such data still becomes an `int`.
//! * [`py_to_json`]: Python value (dict/list/str/int/... or one of our
//!   classes) to JSON, for arguments such as embeds.
//!
//! [`PyFields`] is implemented for every model by
//! [`model_hook!`](super::model::model_hook) from the struct's own field list.

use std::fmt;

use pyo3::IntoPyObjectExt;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyBytes, PyDict, PyFloat, PyInt, PyList, PyString, PyTuple};
use serde::ser::{self, Serialize};
use serde_json::Value;

use crate::internal::models::Snowflake;

/// Implemented by models to give Python access to their fields.
pub trait PyFields {
    /// The names of the fields.
    const FIELDS: &'static [&'static str];

    /// Returns a field as a Python object, or :data:`None` if it does not exist.
    fn py_field<'py>(&self, py: Python<'py>, name: &str) -> Option<PyResult<Bound<'py, PyAny>>>;
}

/// Implemented by types that can be converted to a Python object.
pub trait ToPy {
    /// Converts the value to a Python object.
    fn to_py<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>>;
}

/// Implements [`ToPy`] for types that can be copied.
macro_rules! to_py_copy {
    ($($ty:ty),*) => {
        $(impl ToPy for $ty {
            /// Converts the value to a Python object.
            fn to_py<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
                (*self).into_bound_py_any(py)
            }
        })*
    };
}

to_py_copy!(bool, u8, u16, u32, u64, i8, i16, i32, i64, f32, f64);

impl ToPy for String {
    /// Converts the value to a Python object.
    fn to_py<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.as_str().into_bound_py_any(py)
    }
}

impl ToPy for Snowflake {
    /// Converts the value to a Python object.
    fn to_py<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.0.into_bound_py_any(py)
    }
}

impl ToPy for Value {
    /// Converts the value to a Python object.
    fn to_py<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        to_py_serde(py, self)
    }
}

impl<T: ToPy> ToPy for Option<T> {
    /// Converts the value to a Python object.
    fn to_py<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        match self {
            Some(value) => value.to_py(py),
            None => Ok(py.None().into_bound(py)),
        }
    }
}

impl<T: ToPy + ?Sized> ToPy for Box<T> {
    /// Converts the value to a Python object.
    fn to_py<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        (**self).to_py(py)
    }
}

impl<T: ToPy> ToPy for Vec<T> {
    /// Converts the value to a Python object.
    fn to_py<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let items = self
            .iter()
            .map(|item| item.to_py(py))
            .collect::<PyResult<Vec<_>>>()?;
        Ok(PyList::new(py, items)?.into_any())
    }
}

/// Returns the names of an object's methods and fields.
pub fn dir_with_fields(obj: &Bound<'_, PyAny>, fields: &[&str]) -> PyResult<Vec<String>> {
    let object = obj.py().import("builtins")?.getattr("object")?;
    let mut names: Vec<String> = object.call_method1("__dir__", (obj,))?.extract()?;
    names.extend(fields.iter().map(|field| (*field).to_owned()));
    names.sort();
    names.dedup();
    Ok(names)
}

/// Returns the representation of a model, with its ID and name if it has them.
pub fn repr<T: PyFields>(py: Python<'_>, class: &str, value: &T) -> PyResult<String> {
    let mut out = format!("<{class}");
    for field in [
        "id",
        "name",
        "username",
        "user_id",
        "channel_id",
        "guild_id",
    ] {
        if let Some(converted) = value.py_field(py, field) {
            let converted = converted?;
            if !converted.is_none() && !converted.is_instance_of::<PyDict>() {
                out.push_str(&format!(" {field}={}", converted.repr()?));
            }
        }
    }
    out.push('>');
    Ok(out)
}

// ---- autoref specialization: ToPy when available, serde otherwise ------------

/// A wrapper used to select the conversion of a field.
#[doc(hidden)]
pub struct Probe<'a, T>(pub &'a T);

/// Selects the conversion of types that implement [`ToPy`].
#[doc(hidden)]
pub trait ProbeToPy {
    /// Converts the value to a Python object.
    fn probe_to_py<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>>;
}

impl<T: ToPy> ProbeToPy for Probe<'_, T> {
    /// Converts the value to a Python object.
    fn probe_to_py<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.0.to_py(py)
    }
}

/// Selects the conversion of types that do not implement [`ToPy`].
#[doc(hidden)]
pub trait ToPyFallback {
    /// Converts the value to a Python object.
    fn probe_to_py<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>>;
}

impl<T: Serialize> ToPyFallback for &Probe<'_, T> {
    /// Converts the value to a Python object.
    fn probe_to_py<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        to_py_serde(py, self.0)
    }
}

// ---- serde -> Python ---------------------------------------------------------------

/// Converts a serializable value to plain Python data.
pub fn to_py_serde<'py, T: Serialize + ?Sized>(
    py: Python<'py>,
    value: &T,
) -> PyResult<Bound<'py, PyAny>> {
    value
        .serialize(PySerializer { py })
        .map_err(|SerError(err)| err)
}

/// The error raised when a value cannot be converted to a Python object.
#[derive(Debug)]
pub struct SerError(PyErr);

impl fmt::Display for SerError {
    /// Formats the value.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

impl std::error::Error for SerError {}

impl ser::Error for SerError {
    /// Creates an error from a message.
    fn custom<M: fmt::Display>(msg: M) -> Self {
        Self(PyValueError::new_err(msg.to_string()))
    }
}

impl From<PyErr> for SerError {
    /// Converts the given value.
    fn from(err: PyErr) -> Self {
        Self(err)
    }
}

/// The result of converting a value to a Python object.
type SerResult<'py> = Result<Bound<'py, PyAny>, SerError>;

/// Converts Rust values to Python objects.
#[derive(Clone, Copy)]
struct PySerializer<'py> {
    /// The Python interpreter.
    py: Python<'py>,
}

impl<'py> PySerializer<'py> {
    /// Converts a value that has its own conversion.
    fn any<T: IntoPyObject<'py>>(self, value: T) -> SerResult<'py>
    where
        PyErr: From<T::Error>,
    {
        Ok(value.into_bound_py_any(self.py)?)
    }
}

impl<'py> ser::Serializer for PySerializer<'py> {
    /// The Python object that is produced.
    type Ok = Bound<'py, PyAny>;
    /// The error returned when the operation fails.
    type Error = SerError;
    /// The type that converts sequences.
    type SerializeSeq = Seq<'py>;
    /// The type that converts tuples.
    type SerializeTuple = Seq<'py>;
    /// The type that converts tuple structs.
    type SerializeTupleStruct = Seq<'py>;
    /// The type that converts tuple variants.
    type SerializeTupleVariant = Variant<Seq<'py>>;
    /// The type that converts maps.
    type SerializeMap = Map<'py>;
    /// The type that converts structs.
    type SerializeStruct = Map<'py>;
    /// The type that converts struct variants.
    type SerializeStructVariant = Variant<Map<'py>>;

    /// Converts a boolean.
    fn serialize_bool(self, v: bool) -> SerResult<'py> {
        self.any(v)
    }
    /// Converts an integer.
    fn serialize_i8(self, v: i8) -> SerResult<'py> {
        self.any(v)
    }
    /// Converts an integer.
    fn serialize_i16(self, v: i16) -> SerResult<'py> {
        self.any(v)
    }
    /// Converts an integer.
    fn serialize_i32(self, v: i32) -> SerResult<'py> {
        self.any(v)
    }
    /// Converts an integer.
    fn serialize_i64(self, v: i64) -> SerResult<'py> {
        self.any(v)
    }
    /// Converts an integer.
    fn serialize_i128(self, v: i128) -> SerResult<'py> {
        self.any(v)
    }
    /// Converts an integer.
    fn serialize_u8(self, v: u8) -> SerResult<'py> {
        self.any(v)
    }
    /// Converts an integer.
    fn serialize_u16(self, v: u16) -> SerResult<'py> {
        self.any(v)
    }
    /// Converts an integer.
    fn serialize_u32(self, v: u32) -> SerResult<'py> {
        self.any(v)
    }
    /// Converts an integer.
    fn serialize_u64(self, v: u64) -> SerResult<'py> {
        self.any(v)
    }
    /// Converts an integer.
    fn serialize_u128(self, v: u128) -> SerResult<'py> {
        self.any(v)
    }
    /// Converts a floating point number.
    fn serialize_f32(self, v: f32) -> SerResult<'py> {
        self.any(v)
    }
    /// Converts a floating point number.
    fn serialize_f64(self, v: f64) -> SerResult<'py> {
        self.any(v)
    }
    /// Converts a character to a string.
    fn serialize_char(self, v: char) -> SerResult<'py> {
        self.any(v.to_string())
    }
    /// Converts a string.
    fn serialize_str(self, v: &str) -> SerResult<'py> {
        self.any(v)
    }
    /// Converts bytes.
    fn serialize_bytes(self, v: &[u8]) -> SerResult<'py> {
        Ok(PyBytes::new(self.py, v).into_any())
    }
    /// Converts a missing value to :data:`None`.
    fn serialize_none(self) -> SerResult<'py> {
        Ok(self.py.None().into_bound(self.py))
    }
    /// Converts an optional value that is set.
    fn serialize_some<T: Serialize + ?Sized>(self, value: &T) -> SerResult<'py> {
        value.serialize(self)
    }
    /// Converts an empty value to :data:`None`.
    fn serialize_unit(self) -> SerResult<'py> {
        self.serialize_none()
    }
    /// Converts an empty struct to :data:`None`.
    fn serialize_unit_struct(self, _name: &'static str) -> SerResult<'py> {
        self.serialize_none()
    }
    /// Converts a variant without data to its name.
    fn serialize_unit_variant(
        self,
        _name: &'static str,
        _index: u32,
        variant: &'static str,
    ) -> SerResult<'py> {
        self.any(variant)
    }
    /// Converts a struct with a single value to that value.
    fn serialize_newtype_struct<T: Serialize + ?Sized>(
        self,
        name: &'static str,
        value: &T,
    ) -> SerResult<'py> {
        let converted = value.serialize(self)?;
        // Snowflakes are strings on the wire but ints in Python.
        if name == "Snowflake"
            && let Ok(text) = converted.extract::<String>()
            && let Ok(id) = text.parse::<u64>()
        {
            return self.any(id);
        }
        Ok(converted)
    }
    /// Converts a variant with a single value to a dictionary.
    fn serialize_newtype_variant<T: Serialize + ?Sized>(
        self,
        _name: &'static str,
        _index: u32,
        variant: &'static str,
        value: &T,
    ) -> SerResult<'py> {
        let dict = PyDict::new(self.py);
        dict.set_item(variant, value.serialize(self)?)?;
        Ok(dict.into_any())
    }
    /// Starts converting a sequence to a list.
    fn serialize_seq(self, len: Option<usize>) -> Result<Seq<'py>, SerError> {
        Ok(Seq {
            ser: self,
            items: Vec::with_capacity(len.unwrap_or(0)),
        })
    }
    /// Starts converting a tuple to a list.
    fn serialize_tuple(self, len: usize) -> Result<Seq<'py>, SerError> {
        self.serialize_seq(Some(len))
    }
    /// Starts converting a tuple struct to a list.
    fn serialize_tuple_struct(self, _name: &'static str, len: usize) -> Result<Seq<'py>, SerError> {
        self.serialize_seq(Some(len))
    }
    /// Starts converting a tuple variant to a dictionary.
    fn serialize_tuple_variant(
        self,
        _name: &'static str,
        _index: u32,
        variant: &'static str,
        len: usize,
    ) -> Result<Variant<Seq<'py>>, SerError> {
        Ok(Variant {
            variant,
            inner: self.serialize_seq(Some(len))?,
        })
    }
    /// Starts converting a map to a dictionary.
    fn serialize_map(self, _len: Option<usize>) -> Result<Map<'py>, SerError> {
        Ok(Map {
            ser: self,
            dict: PyDict::new(self.py),
            key: None,
        })
    }
    /// Starts converting a struct to a dictionary.
    fn serialize_struct(self, _name: &'static str, len: usize) -> Result<Map<'py>, SerError> {
        self.serialize_map(Some(len))
    }
    /// Starts converting a struct variant to a dictionary.
    fn serialize_struct_variant(
        self,
        _name: &'static str,
        _index: u32,
        variant: &'static str,
        len: usize,
    ) -> Result<Variant<Map<'py>>, SerError> {
        Ok(Variant {
            variant,
            inner: self.serialize_map(Some(len))?,
        })
    }
}

/// A list that is being converted.
pub struct Seq<'py> {
    /// The serializer used for the items.
    ser: PySerializer<'py>,
    /// The items converted so far.
    items: Vec<Bound<'py, PyAny>>,
}

impl<'py> Seq<'py> {
    /// Adds an item to the list.
    fn push<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), SerError> {
        self.items.push(value.serialize(self.ser)?);
        Ok(())
    }

    /// Returns the finished list.
    fn finish(self) -> SerResult<'py> {
        Ok(PyList::new(self.ser.py, self.items)?.into_any())
    }
}

impl<'py> ser::SerializeSeq for Seq<'py> {
    /// The Python object that is produced.
    type Ok = Bound<'py, PyAny>;
    /// The error returned when the operation fails.
    type Error = SerError;
    /// Adds an item to the list.
    fn serialize_element<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), SerError> {
        self.push(value)
    }
    /// Returns the finished Python object.
    fn end(self) -> SerResult<'py> {
        self.finish()
    }
}

impl<'py> ser::SerializeTuple for Seq<'py> {
    /// The Python object that is produced.
    type Ok = Bound<'py, PyAny>;
    /// The error returned when the operation fails.
    type Error = SerError;
    /// Adds an item to the list.
    fn serialize_element<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), SerError> {
        self.push(value)
    }
    /// Returns the finished Python object.
    fn end(self) -> SerResult<'py> {
        self.finish()
    }
}

impl<'py> ser::SerializeTupleStruct for Seq<'py> {
    /// The Python object that is produced.
    type Ok = Bound<'py, PyAny>;
    /// The error returned when the operation fails.
    type Error = SerError;
    /// Adds a field.
    fn serialize_field<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), SerError> {
        self.push(value)
    }
    /// Returns the finished Python object.
    fn end(self) -> SerResult<'py> {
        self.finish()
    }
}

/// A dictionary that is being converted.
pub struct Map<'py> {
    /// The serializer used for the values.
    ser: PySerializer<'py>,
    /// The entries converted so far.
    dict: Bound<'py, PyDict>,
    /// The key of the current entry.
    key: Option<Bound<'py, PyAny>>,
}

impl<'py> ser::SerializeMap for Map<'py> {
    /// The Python object that is produced.
    type Ok = Bound<'py, PyAny>;
    /// The error returned when the operation fails.
    type Error = SerError;
    /// Sets the key of the next entry.
    fn serialize_key<T: Serialize + ?Sized>(&mut self, key: &T) -> Result<(), SerError> {
        self.key = Some(key.serialize(self.ser)?);
        Ok(())
    }
    /// Adds an entry with the last key.
    fn serialize_value<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), SerError> {
        let key = self
            .key
            .take()
            .ok_or_else(|| <SerError as ser::Error>::custom("value without key"))?;
        self.dict.set_item(key, value.serialize(self.ser)?)?;
        Ok(())
    }
    /// Returns the finished Python object.
    fn end(self) -> SerResult<'py> {
        Ok(self.dict.into_any())
    }
}

impl<'py> ser::SerializeStruct for Map<'py> {
    /// The Python object that is produced.
    type Ok = Bound<'py, PyAny>;
    /// The error returned when the operation fails.
    type Error = SerError;
    /// Adds a field.
    fn serialize_field<T: Serialize + ?Sized>(
        &mut self,
        key: &'static str,
        value: &T,
    ) -> Result<(), SerError> {
        self.dict.set_item(key, value.serialize(self.ser)?)?;
        Ok(())
    }
    /// Returns the finished Python object.
    fn end(self) -> SerResult<'py> {
        Ok(self.dict.into_any())
    }
}

/// An enum variant that is being converted.
pub struct Variant<I> {
    /// The name of the variant.
    variant: &'static str,
    /// The data of the variant.
    inner: I,
}

impl<'py> ser::SerializeTupleVariant for Variant<Seq<'py>> {
    /// The Python object that is produced.
    type Ok = Bound<'py, PyAny>;
    /// The error returned when the operation fails.
    type Error = SerError;
    /// Adds a field.
    fn serialize_field<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), SerError> {
        self.inner.push(value)
    }
    /// Returns the finished Python object.
    fn end(self) -> SerResult<'py> {
        let py = self.inner.ser.py;
        let dict = PyDict::new(py);
        dict.set_item(self.variant, self.inner.finish()?)?;
        Ok(dict.into_any())
    }
}

impl<'py> ser::SerializeStructVariant for Variant<Map<'py>> {
    /// The Python object that is produced.
    type Ok = Bound<'py, PyAny>;
    /// The error returned when the operation fails.
    type Error = SerError;
    /// Adds a field.
    fn serialize_field<T: Serialize + ?Sized>(
        &mut self,
        key: &'static str,
        value: &T,
    ) -> Result<(), SerError> {
        ser::SerializeStruct::serialize_field(&mut self.inner, key, value)
    }
    /// Returns the finished Python object.
    fn end(self) -> SerResult<'py> {
        let py = self.inner.ser.py;
        let dict = PyDict::new(py);
        dict.set_item(self.variant, self.inner.dict)?;
        Ok(dict.into_any())
    }
}

// ---- Python -> JSON ------------------------------------------------------------------

/// Converts Python data to JSON. Objects are converted with their ``to_dict`` method.
pub fn py_to_json(value: &Bound<'_, PyAny>) -> PyResult<Value> {
    if value.is_none() {
        return Ok(Value::Null);
    }
    if value.is_instance_of::<PyBool>() {
        return Ok(Value::Bool(value.extract()?));
    }
    if value.is_instance_of::<PyInt>() {
        if let Ok(v) = value.extract::<i64>() {
            return Ok(v.into());
        }
        return Ok(value.extract::<u64>()?.into());
    }
    if value.is_instance_of::<PyFloat>() {
        return Ok(value.extract::<f64>()?.into());
    }
    if let Ok(text) = value.cast::<PyString>() {
        return Ok(Value::String(text.to_str()?.to_owned()));
    }
    if let Ok(dict) = value.cast::<PyDict>() {
        let mut map = serde_json::Map::new();
        for (key, item) in dict.iter() {
            map.insert(key.str()?.to_str()?.to_owned(), py_to_json(&item)?);
        }
        return Ok(Value::Object(map));
    }
    if value.is_instance_of::<PyList>() || value.is_instance_of::<PyTuple>() {
        return value
            .try_iter()?
            .map(|item| py_to_json(&item?))
            .collect::<PyResult<Vec<_>>>()
            .map(Value::Array);
    }
    if value.hasattr("to_dict")? {
        return py_to_json(&value.call_method0("to_dict")?);
    }
    Err(PyValueError::new_err(format!(
        "cannot convert {} to JSON",
        value.get_type().name()?
    )))
}

/// Converts Python data to a Rust value.
pub fn from_py<T: serde::de::DeserializeOwned>(value: &Bound<'_, PyAny>) -> PyResult<T> {
    serde_json::from_value(py_to_json(value)?).map_err(|e| PyValueError::new_err(e.to_string()))
}

/// Converts an optional Python list to a list of Rust values.
pub fn from_py_list<T: serde::de::DeserializeOwned>(
    value: Option<&Bound<'_, PyAny>>,
) -> PyResult<Vec<T>> {
    match value {
        None => Ok(Vec::new()),
        Some(value) if value.is_none() => Ok(Vec::new()),
        Some(value) => from_py(value),
    }
}

// ---- Python -> Rust argument helpers ---------------------------------------------

impl ToPy for () {
    /// Converts the value to a Python object.
    fn to_py<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        Ok(py.None().into_bound(py))
    }
}

impl<K: ToPy, V: ToPy, S> ToPy for std::collections::HashMap<K, V, S> {
    /// Converts the value to a Python object.
    fn to_py<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let dict = PyDict::new(py);
        for (key, value) in self {
            dict.set_item(key.to_py(py)?, value.to_py(py)?)?;
        }
        Ok(dict.into_any())
    }
}

/// IDs are accepted as `int`, a digit string, or any object with an `id`
/// (`member.add_role(role)` works as well as `member.add_role(role.id)`).
impl<'a, 'py> FromPyObject<'a, 'py> for Snowflake {
    /// The error returned when the operation fails.
    type Error = PyErr;

    /// Converts a Python argument to the Rust type.
    fn extract(obj: pyo3::Borrowed<'a, 'py, PyAny>) -> PyResult<Self> {
        if let Ok(id) = obj.extract::<u64>() {
            return Ok(Snowflake(id));
        }
        if let Ok(text) = obj.cast::<PyString>() {
            return text
                .to_str()?
                .parse()
                .map(Snowflake)
                .map_err(|_| PyValueError::new_err("invalid snowflake"));
        }
        if let Ok(id) = obj.getattr("id") {
            return id.extract::<u64>().map(Snowflake);
        }
        Err(pyo3::exceptions::PyTypeError::new_err(format!(
            "expected an ID (int) or an object with an id, got {}",
            obj.get_type().name()?
        )))
    }
}

/// An argument that is given as Python data and converted to a Rust value.
pub struct Json<T>(pub T);

impl<'a, 'py, T: serde::de::DeserializeOwned> FromPyObject<'a, 'py> for Json<T> {
    /// The error returned when the operation fails.
    type Error = PyErr;

    /// Converts a Python argument to the Rust type.
    fn extract(obj: pyo3::Borrowed<'a, 'py, PyAny>) -> PyResult<Self> {
        from_py(&obj).map(Json)
    }
}

/// Returns the value of an optional argument.
pub fn json<T>(value: Option<Json<T>>) -> Option<T> {
    value.map(|Json(value)| value)
}

/// Runs a future as a Python awaitable. Its result is converted to a Python object, and errors are
/// raised as exceptions.
pub fn awaitable<'py, T, F>(py: Python<'py>, future: F) -> PyResult<Bound<'py, PyAny>>
where
    T: ToPy + Send + 'static,
    F: Future<Output = crate::internal::Result<T>> + Send + 'static,
{
    pyo3_async_runtimes::tokio::future_into_py(py, async move {
        let value = future.await?;
        Python::attach(|py| Ok(value.to_py(py)?.unbind()))
    })
}
