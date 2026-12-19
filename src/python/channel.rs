//! Native storage shared by the Python channel subclasses.

use std::sync::Arc;

use pyo3::Borrowed;
use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyDict, PyType};

use crate::internal::models::{Channel, ChannelData};

use super::convert::{PyFields, ToPy, dir_with_fields, from_py, repr, to_py_serde};
use super::http::PyHttp;
use super::model::ModelClass;

/// The Python classes registered for each channel type.
static CHANNEL_TYPES: PyOnceLock<Py<PyDict>> = PyOnceLock::new();

/// Represents a channel.
///
/// This is the base class of every channel type, such as :class:`TextChannel`.
#[pyclass(name = "Channel", module = "rcrd", frozen, from_py_object, subclass)]
#[derive(Clone)]
pub(crate) struct PyChannel(Arc<Channel>);

impl std::ops::Deref for PyChannel {
    /// The type of the inner value.
    type Target = Channel;

    /// Returns a reference to the inner value.
    fn deref(&self) -> &Channel {
        &self.0
    }
}

/// Returns the Python class registered for a channel type.
fn channel_class(py: Python<'_>, kind: u8) -> PyResult<Option<Bound<'_, PyType>>> {
    let Some(types) = CHANNEL_TYPES.get(py) else {
        return Ok(None);
    };
    let types = types.bind(py);
    let class = match types.get_item(kind)? {
        Some(class) => Some(class),
        None => types.get_item(-1)?,
    };
    class
        .map(|class| class.cast_into::<PyType>().map_err(Into::into))
        .transpose()
}

impl ToPy for Channel {
    /// Converts the value to a Python object.
    fn to_py<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let class = channel_class(py, self.kind.value())?;
        to_python(py, self.clone(), class.as_ref())
    }
}

/// Creates an instance of the channel's Python class.
fn to_python<'py>(
    py: Python<'py>,
    channel: Channel,
    class: Option<&Bound<'py, PyType>>,
) -> PyResult<Bound<'py, PyAny>> {
    let base = Bound::new(py, PyChannel(Arc::new(channel)))?;
    match class {
        Some(class) => class.call1((base,)),
        None => Ok(base.into_any()),
    }
}

impl<'a, 'py> FromPyObject<'a, 'py> for Channel {
    /// The error returned when the operation fails.
    type Error = PyErr;

    /// Converts a Python argument to the Rust type.
    fn extract(obj: Borrowed<'a, 'py, PyAny>) -> PyResult<Self> {
        Ok((*obj.cast::<PyChannel>()?.get().0).clone())
    }
}

#[pymethods]
impl PyChannel {
    /// Creates a channel of a Python class from another channel.
    #[new]
    #[classmethod]
    fn new(cls: &Bound<'_, PyType>, source: &Bound<'_, PyChannel>) -> PyResult<Self> {
        let channel = source.get();
        if let Some(expected) = channel_class(cls.py(), channel.kind.value())?
            && cls.is_subclass(&expected)?
        {
            return Ok(channel.clone());
        }
        Err(PyTypeError::new_err(
            "use the channel class's from_dict() method",
        ))
    }

    /// Creates a channel from a dictionary in Discord's format.
    ///
    /// Parameters
    /// -----------
    /// data: Mapping[:class:`str`, Any]
    ///     The data of the channel.
    /// http: :class:`Http` | :data:`None`
    ///     The HTTP client the channel uses to make requests.
    ///
    /// Returns
    /// --------
    /// :class:`Channel`
    ///     The created channel.
    #[classmethod]
    #[pyo3(signature = (data, http = None))]
    fn from_dict<'py>(
        cls: &Bound<'py, PyType>,
        data: &Bound<'py, PyAny>,
        http: Option<PyHttp>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let mut channel: Channel = from_py(data)?;
        if let Some(http) = http {
            channel = channel.with_client(&http.0);
        }
        let resolved = channel_class(cls.py(), channel.kind.value())?;
        let class = match &resolved {
            Some(actual) if actual.is_subclass(cls)? => Some(actual),
            Some(actual) if cls.is_subclass(actual)? => Some(cls),
            None if cls.is(cls.py().get_type::<Self>()) => None,
            _ => {
                return Err(PyValueError::new_err(
                    "the channel's type tag does not match the requested class",
                ));
            }
        };
        to_python(cls.py(), channel, class)
    }

    /// :class:`int`: The channel's ID.
    #[getter]
    fn id(&self) -> u64 {
        self.0.id.0
    }

    /// :class:`ChannelType` | :class:`int`: The channel's type.
    #[getter]
    fn kind<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.0.kind.to_py(py)
    }

    /// Returns a field of the channel.
    ///
    /// Raises
    /// -------
    /// AttributeError
    ///     The field does not exist.
    fn __getattr__<'py>(&self, py: Python<'py>, name: &str) -> PyResult<Bound<'py, PyAny>> {
        ChannelData::py_field(self, py, name).unwrap_or_else(|| {
            Err(pyo3::exceptions::PyAttributeError::new_err(format!(
                "channel has no attribute '{name}'"
            )))
        })
    }

    /// Returns the names of the channel's methods and fields.
    fn __dir__(slf: &Bound<'_, Self>) -> PyResult<Vec<String>> {
        dir_with_fields(slf.as_any(), ChannelData::FIELDS)
    }

    /// Returns the representation of the object.
    fn __repr__(slf: &Bound<'_, Self>) -> PyResult<String> {
        repr(slf.py(), slf.get_type().name()?.to_str()?, &**slf.get().0)
    }

    /// Converts the channel to a dictionary in Discord's format.
    ///
    /// Returns
    /// --------
    /// dict[:class:`str`, Any]
    ///     The data of the channel.
    #[allow(clippy::wrong_self_convention)]
    fn to_dict<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        to_py_serde(py, &*self.0)
    }
}

inventory::submit! {
    ModelClass {
        name: "Channel",
        fields: ChannelData::PYTHON_FIELDS,
        add: |module| module.add_class::<PyChannel>(),
    }
}

/// Registers the Python class used for each channel type.
#[pyfunction]
fn _register_channel_types(py: Python<'_>, classes: &Bound<'_, PyDict>) -> PyResult<()> {
    CHANNEL_TYPES
        .set(py, classes.copy()?.unbind())
        .map_err(|_| PyTypeError::new_err("channel classes are already registered"))
}

/// Adds the classes and functions to the native Python module.
pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(_register_channel_types, module)?)
}
