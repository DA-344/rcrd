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
use std::pin::Pin;

use pyo3::IntoPyObjectExt;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyBytes, PyDict, PyFloat, PyInt, PyList, PyString, PyTuple};
use serde::ser::{self, Serialize};
use serde_json::Value;

use super::memo::FieldMemo;
use crate::internal::models::Snowflake;

pub trait PyFields {
    const FIELDS: &'static [&'static str];

    /// The converted fields, if the model remembers them.
    fn memo(&self) -> Option<&FieldMemo>;

    /// Converts a field, or returns nothing if it does not exist.
    fn convert_field<'py>(
        &self,
        py: Python<'py>,
        name: &str,
    ) -> Option<PyResult<Bound<'py, PyAny>>>;

    /// Returns a field as a Python object, or nothing if it does not exist. It is only converted the
    /// first time.
    fn py_field<'py>(&self, py: Python<'py>, name: &str) -> Option<PyResult<Bound<'py, PyAny>>> {
        let Some(memo) = self.memo() else {
            return self.convert_field(py, name);
        };
        if let Some(value) = memo.get(py, name) {
            return Some(Ok(value));
        }
        let value = self.convert_field(py, name)?;
        let name = Self::FIELDS.iter().find(|field| **field == name)?;
        Some(value.map(|value| memo.store(name, value)))
    }

    /// Returns the value of a property that is not a field. It is only created the first time.
    fn py_property<'py, T: ToPy>(
        &self,
        py: Python<'py>,
        name: &'static str,
        value: impl FnOnce() -> T,
    ) -> PyResult<Bound<'py, PyAny>> {
        if let Some(value) = self.memo().and_then(|memo| memo.get(py, name)) {
            return Ok(value);
        }
        let value = value().to_py(py)?;
        Ok(match self.memo() {
            Some(memo) => memo.store(name, value),
            None => value,
        })
    }
}

pub trait ToPy {
    fn to_py<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>>;
}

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
    fn to_py<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.as_str().into_bound_py_any(py)
    }
}

/// Bytes that are converted to :class:`bytes` instead of a list.
pub struct Bytes(pub Vec<u8>);

impl ToPy for Bytes {
    fn to_py<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        Ok(pyo3::types::PyBytes::new(py, &self.0).into_any())
    }
}

impl ToPy for Snowflake {
    fn to_py<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.0.into_bound_py_any(py)
    }
}

impl ToPy for Value {
    fn to_py<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        to_py_serde(py, self)
    }
}

impl<T: ToPy> ToPy for Option<T> {
    fn to_py<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        match self {
            Some(value) => value.to_py(py),
            None => Ok(py.None().into_bound(py)),
        }
    }
}

impl<T: ToPy + ?Sized> ToPy for Box<T> {
    fn to_py<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        (**self).to_py(py)
    }
}

impl<T: ToPy + ?Sized> ToPy for std::sync::Arc<T> {
    fn to_py<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        (**self).to_py(py)
    }
}

impl<T: ToPy> ToPy for Vec<T> {
    fn to_py<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let items = self
            .iter()
            .map(|item| item.to_py(py))
            .collect::<PyResult<Vec<_>>>()?;
        Ok(PyList::new(py, items)?.into_any())
    }
}

pub fn dir_with_fields(obj: &Bound<'_, PyAny>, fields: &[&str]) -> PyResult<Vec<String>> {
    let object = obj.py().import("builtins")?.getattr("object")?;
    let mut names: Vec<String> = object.call_method1("__dir__", (obj,))?.extract()?;
    names.extend(
        fields
            .iter()
            .filter(|field| !super::model::is_hidden(field))
            .map(|field| (*field).to_owned()),
    );
    names.sort();
    names.dedup();
    Ok(names)
}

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

#[doc(hidden)]
pub struct Probe<'a, T>(pub &'a T);

#[doc(hidden)]
pub trait ProbeToPy {
    fn probe_to_py<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>>;
}

impl<T: ToPy> ProbeToPy for Probe<'_, T> {
    fn probe_to_py<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.0.to_py(py)
    }
}

#[doc(hidden)]
pub trait ToPyFallback {
    fn probe_to_py<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>>;
}

impl<T: Serialize> ToPyFallback for &Probe<'_, T> {
    fn probe_to_py<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        to_py_serde(py, self.0)
    }
}

// ---- serde -> Python ---------------------------------------------------------------

pub fn to_py_serde<'py, T: Serialize + ?Sized>(
    py: Python<'py>,
    value: &T,
) -> PyResult<Bound<'py, PyAny>> {
    value
        .serialize(PySerializer { py })
        .map_err(|SerError(err)| err)
}

#[derive(Debug)]
pub struct SerError(PyErr);

impl fmt::Display for SerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

impl std::error::Error for SerError {}

impl ser::Error for SerError {
    fn custom<M: fmt::Display>(msg: M) -> Self {
        Self(PyValueError::new_err(msg.to_string()))
    }
}

impl From<PyErr> for SerError {
    fn from(err: PyErr) -> Self {
        Self(err)
    }
}

type SerResult<'py> = Result<Bound<'py, PyAny>, SerError>;

#[derive(Clone, Copy)]
struct PySerializer<'py> {
    py: Python<'py>,
}

impl<'py> PySerializer<'py> {
    fn any<T: IntoPyObject<'py>>(self, value: T) -> SerResult<'py>
    where
        PyErr: From<T::Error>,
    {
        Ok(value.into_bound_py_any(self.py)?)
    }
}

impl<'py> ser::Serializer for PySerializer<'py> {
    type Ok = Bound<'py, PyAny>;
    type Error = SerError;
    type SerializeSeq = Seq<'py>;
    type SerializeTuple = Tuple<'py>;
    type SerializeTupleStruct = Seq<'py>;
    type SerializeTupleVariant = Variant<Seq<'py>>;
    type SerializeMap = Map<'py>;
    type SerializeStruct = Map<'py>;
    type SerializeStructVariant = Variant<Map<'py>>;

    fn serialize_bool(self, v: bool) -> SerResult<'py> {
        self.any(v)
    }
    fn serialize_i8(self, v: i8) -> SerResult<'py> {
        self.any(v)
    }
    fn serialize_i16(self, v: i16) -> SerResult<'py> {
        self.any(v)
    }
    fn serialize_i32(self, v: i32) -> SerResult<'py> {
        self.any(v)
    }
    fn serialize_i64(self, v: i64) -> SerResult<'py> {
        self.any(v)
    }
    fn serialize_i128(self, v: i128) -> SerResult<'py> {
        self.any(v)
    }
    fn serialize_u8(self, v: u8) -> SerResult<'py> {
        self.any(v)
    }
    fn serialize_u16(self, v: u16) -> SerResult<'py> {
        self.any(v)
    }
    fn serialize_u32(self, v: u32) -> SerResult<'py> {
        self.any(v)
    }
    fn serialize_u64(self, v: u64) -> SerResult<'py> {
        self.any(v)
    }
    fn serialize_u128(self, v: u128) -> SerResult<'py> {
        self.any(v)
    }
    fn serialize_f32(self, v: f32) -> SerResult<'py> {
        self.any(v)
    }
    fn serialize_f64(self, v: f64) -> SerResult<'py> {
        self.any(v)
    }
    fn serialize_char(self, v: char) -> SerResult<'py> {
        self.any(v.to_string())
    }
    fn serialize_str(self, v: &str) -> SerResult<'py> {
        self.any(v)
    }
    fn serialize_bytes(self, v: &[u8]) -> SerResult<'py> {
        Ok(PyBytes::new(self.py, v).into_any())
    }
    fn serialize_none(self) -> SerResult<'py> {
        Ok(self.py.None().into_bound(self.py))
    }
    fn serialize_some<T: Serialize + ?Sized>(self, value: &T) -> SerResult<'py> {
        value.serialize(self)
    }
    fn serialize_unit(self) -> SerResult<'py> {
        self.serialize_none()
    }
    fn serialize_unit_struct(self, _name: &'static str) -> SerResult<'py> {
        self.serialize_none()
    }
    fn serialize_unit_variant(
        self,
        _name: &'static str,
        _index: u32,
        variant: &'static str,
    ) -> SerResult<'py> {
        self.any(variant)
    }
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
    fn serialize_seq(self, len: Option<usize>) -> Result<Seq<'py>, SerError> {
        Ok(Seq {
            ser: self,
            items: Vec::with_capacity(len.unwrap_or(0)),
        })
    }
    fn serialize_tuple(self, len: usize) -> Result<Tuple<'py>, SerError> {
        self.serialize_seq(Some(len)).map(Tuple)
    }
    fn serialize_tuple_struct(self, _name: &'static str, len: usize) -> Result<Seq<'py>, SerError> {
        self.serialize_seq(Some(len))
    }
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
    fn serialize_map(self, _len: Option<usize>) -> Result<Map<'py>, SerError> {
        Ok(Map {
            ser: self,
            dict: PyDict::new(self.py),
            key: None,
        })
    }
    fn serialize_struct(self, _name: &'static str, len: usize) -> Result<Map<'py>, SerError> {
        self.serialize_map(Some(len))
    }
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

pub struct Seq<'py> {
    ser: PySerializer<'py>,
    items: Vec<Bound<'py, PyAny>>,
}

impl<'py> Seq<'py> {
    fn push<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), SerError> {
        self.items.push(value.serialize(self.ser)?);
        Ok(())
    }

    fn finish(self) -> SerResult<'py> {
        Ok(PyList::new(self.ser.py, self.items)?.into_any())
    }
}

impl<'py> ser::SerializeSeq for Seq<'py> {
    type Ok = Bound<'py, PyAny>;
    type Error = SerError;
    fn serialize_element<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), SerError> {
        self.push(value)
    }
    fn end(self) -> SerResult<'py> {
        self.finish()
    }
}

/// An array whose size is fixed, such as ``[u32; 2]``.
pub struct Tuple<'py>(Seq<'py>);

impl<'py> ser::SerializeTuple for Tuple<'py> {
    type Ok = Bound<'py, PyAny>;
    type Error = SerError;
    fn serialize_element<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), SerError> {
        self.0.push(value)
    }
    fn end(self) -> SerResult<'py> {
        Ok(PyTuple::new(self.0.ser.py, self.0.items)?.into_any())
    }
}

impl<'py> ser::SerializeTupleStruct for Seq<'py> {
    type Ok = Bound<'py, PyAny>;
    type Error = SerError;
    fn serialize_field<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), SerError> {
        self.push(value)
    }
    fn end(self) -> SerResult<'py> {
        self.finish()
    }
}

pub struct Map<'py> {
    ser: PySerializer<'py>,
    dict: Bound<'py, PyDict>,
    key: Option<Bound<'py, PyAny>>,
}

impl<'py> ser::SerializeMap for Map<'py> {
    type Ok = Bound<'py, PyAny>;
    type Error = SerError;
    fn serialize_key<T: Serialize + ?Sized>(&mut self, key: &T) -> Result<(), SerError> {
        self.key = Some(key.serialize(self.ser)?);
        Ok(())
    }
    fn serialize_value<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), SerError> {
        let key = self
            .key
            .take()
            .ok_or_else(|| <SerError as ser::Error>::custom("value without key"))?;
        self.dict.set_item(key, value.serialize(self.ser)?)?;
        Ok(())
    }
    fn end(self) -> SerResult<'py> {
        Ok(self.dict.into_any())
    }
}

impl<'py> ser::SerializeStruct for Map<'py> {
    type Ok = Bound<'py, PyAny>;
    type Error = SerError;
    fn serialize_field<T: Serialize + ?Sized>(
        &mut self,
        key: &'static str,
        value: &T,
    ) -> Result<(), SerError> {
        self.dict.set_item(key, value.serialize(self.ser)?)?;
        Ok(())
    }
    fn end(self) -> SerResult<'py> {
        Ok(self.dict.into_any())
    }
}

pub struct Variant<I> {
    variant: &'static str,
    inner: I,
}

impl<'py> ser::SerializeTupleVariant for Variant<Seq<'py>> {
    type Ok = Bound<'py, PyAny>;
    type Error = SerError;
    fn serialize_field<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), SerError> {
        self.inner.push(value)
    }
    fn end(self) -> SerResult<'py> {
        let py = self.inner.ser.py;
        let dict = PyDict::new(py);
        dict.set_item(self.variant, self.inner.finish()?)?;
        Ok(dict.into_any())
    }
}

impl<'py> ser::SerializeStructVariant for Variant<Map<'py>> {
    type Ok = Bound<'py, PyAny>;
    type Error = SerError;
    fn serialize_field<T: Serialize + ?Sized>(
        &mut self,
        key: &'static str,
        value: &T,
    ) -> Result<(), SerError> {
        ser::SerializeStruct::serialize_field(&mut self.inner, key, value)
    }
    fn end(self) -> SerResult<'py> {
        let py = self.inner.ser.py;
        let dict = PyDict::new(py);
        dict.set_item(self.variant, self.inner.dict)?;
        Ok(dict.into_any())
    }
}

// ---- Python -> JSON ------------------------------------------------------------------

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
            if item.is_instance_of::<Unset>() {
                continue;
            }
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

pub fn from_py<T: serde::de::DeserializeOwned>(value: &Bound<'_, PyAny>) -> PyResult<T> {
    serde_json::from_value(py_to_json(value)?).map_err(|e| PyValueError::new_err(e.to_string()))
}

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
    fn to_py<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        Ok(py.None().into_bound(py))
    }
}

impl<K: ToPy, V: ToPy, S> ToPy for std::collections::HashMap<K, V, S> {
    fn to_py<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let dict = PyDict::new(py);
        for (key, value) in self {
            dict.set_item(key.to_py(py)?, value.to_py(py)?)?;
        }
        Ok(dict.into_any())
    }
}

impl<'a, 'py> FromPyObject<'a, 'py> for Snowflake {
    type Error = PyErr;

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

pub struct Json<T>(pub T);

impl<'a, 'py, T: serde::de::DeserializeOwned> FromPyObject<'a, 'py> for Json<T> {
    type Error = PyErr;

    fn extract(obj: pyo3::Borrowed<'a, 'py, PyAny>) -> PyResult<Self> {
        from_py(&obj).map(Json)
    }
}

pub fn json<T>(value: Option<Json<T>>) -> Option<T> {
    value.map(|Json(value)| value)
}

/// The value of a parameter that is left out, which is ``rcrd.UNSET`` in Python.
#[pyclass(frozen, module = "rcrd", name = "Unset")]
pub struct Unset;

#[pymethods]
impl Unset {
    fn __repr__(&self) -> &'static str {
        "UNSET"
    }

    fn __bool__(&self) -> bool {
        false
    }

    // Copies and pickles are the same object.
    fn __reduce__(&self) -> &'static str {
        "UNSET"
    }
}

/// An argument that is `None` if it was left out. `Maybe<Option<T>>` can also be set to `None` in
/// Python, which removes a value.
pub struct Maybe<T>(pub Option<T>);

impl<'a, 'py, T> FromPyObject<'a, 'py> for Maybe<T>
where
    T: FromPyObject<'a, 'py>,
{
    type Error = PyErr;

    fn extract(obj: pyo3::Borrowed<'a, 'py, PyAny>) -> PyResult<Self> {
        if obj.is_instance_of::<Unset>() {
            return Ok(Self(None));
        }
        obj.extract()
            .map(|value| Self(Some(value)))
            .map_err(Into::into)
    }
}

pub fn json_null<T>(value: Maybe<Option<Json<T>>>) -> Option<Option<T>> {
    value.0.map(json)
}

/// Replaces `None` with an empty value, for lists that are removed that way.
pub fn cleared<T: Default>(value: Option<Option<T>>) -> Option<T> {
    value.map(Option::unwrap_or_default)
}

pub fn awaitable<'py, T, F>(py: Python<'py>, future: F) -> PyResult<Bound<'py, PyAny>>
where
    T: ToPy + Send + 'static,
    F: Future<Output = crate::internal::Result<T>> + Send + 'static,
{
    spawn(
        py,
        Box::pin(async move {
            let value = future.await?;
            Python::attach(|py| Ok(value.to_py(py)?.unbind()))
        }),
    )
}

// Futures are boxed so that the bridge to asyncio is only compiled once, not for every method.
pub(super) fn spawn(
    py: Python<'_>,
    future: Pin<Box<dyn Future<Output = PyResult<Py<PyAny>>> + Send>>,
) -> PyResult<Bound<'_, PyAny>> {
    pyo3_async_runtimes::tokio::future_into_py(py, future)
}
