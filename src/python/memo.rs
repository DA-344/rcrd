//! Remembers the Python objects that the fields of a model were converted to.
//!
//! Fields are converted when they are read. Without this, every read would create another object, so
//! code that keeps `user.username` for many commands would also keep as many copies of the string,
//! and `message.author.id` would copy the user each time.
//!
//! The converted objects belong to the model: they are created when they are first used, there is at
//! most one per field, and they are released together with it. Copies of a model start empty, so the
//! models in the Rust cache do not hold Python objects.

use std::sync::{Mutex, MutexGuard, OnceLock};

use pyo3::prelude::*;
use pyo3::types::{PyBool, PyDict, PyFloat, PyInt, PyList, PyTuple};

enum Converted {
    Value(Py<PyAny>),
    /// The items of a list. Every read returns another list, because lists can be changed.
    List(Py<PyTuple>),
}

impl Converted {
    // Returns nothing for objects that can be changed, and for the ones that are not worth it.
    fn new(value: &Bound<'_, PyAny>) -> Option<Self> {
        if let Ok(list) = value.cast_exact::<PyList>() {
            let shared = !list.is_empty() && list.iter().all(|item| !is_mutable(&item));
            return shared.then(|| Self::List(list.to_tuple().unbind()));
        }
        let is_cheap = value.is_none()
            || value.is_exact_instance_of::<PyInt>()
            || value.is_exact_instance_of::<PyBool>()
            || value.is_exact_instance_of::<PyFloat>();
        (!is_cheap && !is_mutable(value)).then(|| Self::Value(value.clone().unbind()))
    }

    fn get<'py>(&self, py: Python<'py>) -> Bound<'py, PyAny> {
        match self {
            Self::Value(value) => value.bind(py).clone(),
            Self::List(items) => items.bind(py).to_list().into_any(),
        }
    }
}

// The classes of the models are frozen, so only the containers can be changed.
fn is_mutable(value: &Bound<'_, PyAny>) -> bool {
    match value.cast::<PyTuple>() {
        Ok(items) => items.iter().any(|item| is_mutable(&item)),
        Err(_) => value.is_instance_of::<PyList>() || value.is_instance_of::<PyDict>(),
    }
}

type Entries = Vec<(&'static str, Converted)>;

/// The converted fields of a model. This is only allocated once a field is read from Python.
#[derive(Default)]
pub struct FieldMemo(OnceLock<Box<Mutex<Entries>>>);

impl FieldMemo {
    // No Python code runs while this is locked, so it cannot wait for the GIL.
    fn entries(&self) -> Option<MutexGuard<'_, Entries>> {
        Some(self.0.get()?.lock().unwrap_or_else(|e| e.into_inner()))
    }

    pub fn get<'py>(&self, py: Python<'py>, name: &str) -> Option<Bound<'py, PyAny>> {
        let entries = self.entries()?;
        let (_, converted) = entries.iter().find(|(key, _)| *key == name)?;
        // Creating a list can start the garbage collector, which runs Python code.
        let converted = match converted {
            Converted::Value(value) => Converted::Value(value.clone_ref(py)),
            Converted::List(items) => Converted::List(items.clone_ref(py)),
        };
        drop(entries);
        Some(converted.get(py))
    }

    /// Remembers a converted field. If another thread was faster, its object is returned.
    pub fn store<'py>(&self, name: &'static str, value: Bound<'py, PyAny>) -> Bound<'py, PyAny> {
        let Some(converted) = Converted::new(&value) else {
            return value;
        };
        self.0.get_or_init(Default::default);
        if let Some(mut entries) = self.entries()
            && !entries.iter().any(|(key, _)| *key == name)
        {
            entries.reserve_exact(1);
            entries.push((name, converted));
            return value;
        }
        self.get(value.py(), name).unwrap_or(value)
    }
}

impl Clone for FieldMemo {
    fn clone(&self) -> Self {
        Self::default()
    }
}

impl std::fmt::Debug for FieldMemo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("FieldMemo")
    }
}
