//! The Python methods of audit logs.

use std::sync::Arc;

use pyo3::exceptions::PyAttributeError;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyTuple};

use crate::internal::models::{
    AuditLogAction, AuditLogDiff, AuditLogEntry, AuditLogTarget, AuditLogValue, Guild, Snowflake,
    User, audit_log::audit_log_values,
};
#[allow(unused_imports)]
use crate::python::convert::{Probe, ProbeToPy, ToPyFallback};
use crate::python::convert::{ToPy, awaitable, dir_with_fields};
use crate::python::gateway::cached_now;
use crate::python::stubs::stubs;

macro_rules! value_to_py {
    ($($(#[$doc:meta])* $variant:ident($ty:ty),)*) => {
        impl ToPy for AuditLogValue {
            #[allow(clippy::needless_borrow)]
            fn to_py<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
                match self {
                    Self::Null => Ok(py.None().into_bound(py)),
                    $(Self::$variant(value) => (&Probe(value)).probe_to_py(py),)*
                }
            }
        }
    };
}

audit_log_values!(value_to_py);

impl ToPy for AuditLogTarget {
    fn to_py<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        match self {
            Self::Guild(value) => value.to_py(py),
            Self::Channel(value) => value.to_py(py),
            Self::Member(value) => value.to_py(py),
            Self::User(value) => value.to_py(py),
            Self::Role(value) => value.to_py(py),
            Self::Webhook(value) => value.to_py(py),
            Self::Emoji(value) => value.to_py(py),
            Self::Sticker(value) => value.to_py(py),
            Self::Integration(value) => value.to_py(py),
            Self::GuildScheduledEvent(value) => value.to_py(py),
            Self::ApplicationCommand(value) => value.to_py(py),
            Self::AutoModerationRule(value) => value.to_py(py),
        }
    }
}

/// The values of the fields that were changed by an action, either before or after it.
///
/// Which attributes exist and their types depend on the action, and they have the names the fields
/// have on the object that was changed. For example, ``entry.after.permissions`` are the new
/// :class:`Permissions` of a role that was updated, and ``entry.before.icon`` is the previous
/// :class:`Asset` of a guild that was updated.
///
/// An attribute exists on both sides, and is :data:`None` on the side where it has no value. For
/// lists that are changed item by item, such as the ``roles`` of a member, ``before`` has the items
/// that were removed and ``after`` the ones that were added.
///
/// :exc:`AttributeError` is raised for fields that were not changed. Use ``"name" in diff`` or
/// :func:`getattr` with a default to check for them. Iterating returns the names and values.
#[pyclass(name = "AuditLogDiff", module = "rcrd", frozen)]
pub(crate) struct PyAuditLogDiff {
    diffs: Arc<[AuditLogDiff; 2]>,
    side: usize,
}

impl PyAuditLogDiff {
    fn diff(&self) -> &AuditLogDiff {
        &self.diffs[self.side]
    }
}

#[pymethods]
impl PyAuditLogDiff {
    /// Returns the value of a changed field.
    ///
    /// Raises
    /// -------
    /// AttributeError
    ///     The field was not changed.
    fn __getattr__<'py>(&self, py: Python<'py>, name: &str) -> PyResult<Bound<'py, PyAny>> {
        match self.diff().value(name) {
            Some(value) => value.to_py(py),
            None => Err(PyAttributeError::new_err(format!(
                "'{name}' was not changed by this action"
            ))),
        }
    }

    /// Returns the names of the changed fields.
    fn __dir__(slf: &Bound<'_, Self>) -> PyResult<Vec<String>> {
        let names: Vec<_> = slf.get().diff().iter().map(|(name, _)| name).collect();
        dir_with_fields(slf.as_any(), &names)
    }

    /// Returns whether a field was changed.
    fn __contains__(&self, name: &str) -> bool {
        self.diff().contains(name)
    }

    /// Returns the number of changed fields.
    fn __len__(&self) -> usize {
        self.diff().len()
    }

    /// Returns an iterator of the names and values of the changed fields.
    fn __iter__<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let items = self.diff().iter();
        let items = items
            .map(|(name, value)| Ok((name, value.to_py(py)?)))
            .collect::<PyResult<Vec<_>>>()?;
        Ok(PyTuple::new(py, items)?.try_iter()?.into_any())
    }

    /// Returns the representation of the object.
    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        let mut out = String::from("<AuditLogDiff");
        for (name, value) in self.diff().iter() {
            out.push_str(&format!(" {name}={}", value.to_py(py)?.repr()?));
        }
        out.push('>');
        Ok(out)
    }

    /// Returns the values of the changed fields, mapped by their name.
    ///
    /// Returns
    /// --------
    /// dict[:class:`str`, Any]
    ///     The changed fields.
    #[allow(clippy::wrong_self_convention)]
    fn to_dict<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let dict = PyDict::new(py);
        for (name, value) in self.diff().iter() {
            dict.set_item(name, value.to_py(py)?)?;
        }
        Ok(dict)
    }
}

#[pymethods]
impl AuditLogEntry {
    /// :class:`AuditLogDiff`: The values the changed fields had before the action. The attributes
    /// depend on the action.
    #[getter(before)]
    fn py_before(&self) -> PyAuditLogDiff {
        PyAuditLogDiff {
            diffs: self.diffs().clone(),
            side: 0,
        }
    }

    /// :class:`AuditLogDiff`: The values the changed fields have after the action. The attributes
    /// depend on the action.
    #[getter(after)]
    fn py_after(&self) -> PyAuditLogDiff {
        PyAuditLogDiff {
            diffs: self.diffs().clone(),
            side: 1,
        }
    }

    /// :class:`AuditLogTargetType` | :data:`None`: The type of object that was affected, if it is
    /// known.
    #[getter(target_type)]
    fn py_target_type<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.target_type().to_py(py)
    }

    /// :class:`User` | :data:`None`: The user who did the action. This is the one sent with the audit
    /// log, or else the one in the cache.
    ///
    /// This is :data:`None` if the cache is asynchronous, use :meth:`get_user` in that case.
    #[getter(user)]
    fn py_user<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        match self.user() {
            Some(user) => user.to_py(py).map(Some),
            None => cached_now(py, self.http.as_ref(), "user", &[self.user_id]),
        }
    }

    /// The object that was affected, such as a :class:`Role`. This is the one sent with the audit
    /// log, or else the one in the cache.
    ///
    /// This is :data:`None` if the object is not known, or if the cache is not a
    /// :class:`MemoryCache`. Use :meth:`get_target` in that case.
    #[getter(target)]
    fn py_target<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.target().to_py(py)
    }

    /// |coro|
    ///
    /// Returns the user who did the action. This is the one sent with the audit log, or else the one
    /// in the cache. This does not make a request.
    ///
    /// Returns
    /// --------
    /// :class:`User` | :data:`None`
    ///     The user, or :data:`None` if they are not cached.
    #[pyo3(name = "get_user")]
    fn py_get_user<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let entry = self.clone();
        awaitable(
            py,
            async move { Ok::<Option<User>, _>(entry.get_user().await) },
        )
    }

    /// |coro|
    ///
    /// Returns the object that was affected. This is the one sent with the audit log, or else the
    /// one in the cache. This does not make a request.
    ///
    /// Returns
    /// --------
    /// :class:`AuditLogTarget` | :data:`None`
    ///     The object, or :data:`None` if it is not known.
    #[pyo3(name = "get_target")]
    fn py_get_target<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let entry = self.clone();
        awaitable(py, async move { Ok(entry.get_target().await) })
    }
}

#[pymethods]
impl Guild {
    /// |coro|
    ///
    /// Fetches a page of the audit log of the guild, with the newest entries first. This requires
    /// the :attr:`Permissions.VIEW_AUDIT_LOG` permission.
    ///
    /// Parameters
    /// -----------
    /// user_id: :class:`SnowflakeLike` | :data:`None`
    ///     The ID of the user who did the actions.
    /// action_type: :class:`AuditLogAction` | :class:`int` | :data:`None`
    ///     The type of the actions.
    /// before: :class:`SnowflakeLike` | :data:`None`
    ///     The ID the entries must come before.
    /// after: :class:`SnowflakeLike` | :data:`None`
    ///     The ID the entries must come after. The oldest entries come first if this is given.
    /// limit: :class:`int` | :data:`None`
    ///     The maximum number of entries to return, up to 100. Defaults to 50.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the audit log failed.
    ///
    /// Returns
    /// --------
    /// :class:`AuditLog`
    ///     The entries, with the objects they refer to.
    #[pyo3(name = "fetch_audit_log", signature = (*, user_id = None, action_type = None, before = None, after = None, limit = None))]
    fn py_fetch_audit_log<'py>(
        &self,
        py: Python<'py>,
        user_id: Option<Snowflake>,
        action_type: Option<AuditLogAction>,
        before: Option<Snowflake>,
        after: Option<Snowflake>,
        limit: Option<u8>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let object = self.clone();
        awaitable(py, async move {
            object
                .audit_log()
                .maybe_user_id(user_id)
                .maybe_action_type(action_type)
                .maybe_before(before)
                .maybe_after(after)
                .maybe_limit(limit)
                .await
        })
    }
}

pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<PyAuditLogDiff>()
}

stubs! {
    "" => r#"
type AuditLogTarget = Guild | Channel | Member | User | Role | Webhook | Emoji | Sticker | PartialIntegration | GuildScheduledEvent | ApplicationCommand | AutoModerationRule
"""An object that can be affected by an action of an audit log."""

class AuditLogDiff:
    def __getattr__(self, name: str) -> Any: ...
    def __contains__(self, key: str) -> bool: ...
    def __len__(self) -> int: ...
    def __iter__(self) -> Iterator[tuple[str, Any]]: ...
    def to_dict(self) -> dict[str, Any]: ...
"#,
    "Guild" => "    async def fetch_audit_log(self, *, user_id: SnowflakeLike | None = None, action_type: AuditLogAction | int | None = None, before: SnowflakeLike | None = None, after: SnowflakeLike | None = None, limit: int | None = None) -> AuditLog: ...
",
    "AuditLogEntry" => r#"
    @property
    def before(self) -> AuditLogDiff: ...
    @property
    def after(self) -> AuditLogDiff: ...
    @property
    def target_type(self) -> AuditLogTargetType | None: ...
    @property
    def user(self) -> User | None: ...
    @property
    def target(self) -> AuditLogTarget | None: ...
    async def get_user(self) -> User | None: ...
    async def get_target(self) -> AuditLogTarget | None: ...
"#,
}
