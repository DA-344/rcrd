//! The Python methods of attachments.

use std::path::PathBuf;

use pyo3::prelude::*;
use pyo3::types::{PyDateTime, PyTzInfo};

use crate::internal::models::Attachment;
use crate::python::convert::{Bytes, awaitable};
use crate::python::http::PyFile;
use crate::python::stubs::stubs;

fn datetime(py: Python<'_>, timestamp: Option<u64>) -> PyResult<Option<Bound<'_, PyDateTime>>> {
    let Some(timestamp) = timestamp else {
        return Ok(None);
    };
    let utc = PyTzInfo::utc(py)?;
    PyDateTime::from_timestamp(py, timestamp as f64, Some(&utc)).map(Some)
}

#[pymethods]
impl Attachment {
    /// :class:`datetime.datetime` | :data:`None`: When the URL was signed. This is :data:`None` if the
    /// URL is not signed.
    #[getter(issued_at)]
    fn py_issued_at<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyDateTime>>> {
        datetime(py, self.issued_at())
    }

    /// :class:`datetime.datetime` | :data:`None`: When the URL stops working. This is :data:`None` if
    /// the URL is not signed.
    #[getter(expires_at)]
    fn py_expires_at<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyDateTime>>> {
        datetime(py, self.expires_at())
    }

    /// :class:`str` | :data:`None`: The signature of the URL, if it is signed.
    #[getter(signature)]
    fn py_signature(&self) -> Option<&str> {
        self.signature()
    }

    /// Returns whether the URL has stopped working. Fetching the message again returns a new URL.
    ///
    /// Returns
    /// --------
    /// :class:`bool`
    ///     Whether the URL has expired.
    #[pyo3(name = "is_expired")]
    fn py_is_expired(&self) -> bool {
        self.is_expired()
    }

    /// |coro|
    ///
    /// Downloads the attachment.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Downloading the attachment failed, for example because the URL has expired.
    ///
    /// Returns
    /// --------
    /// :class:`bytes`
    ///     The contents of the attachment.
    #[pyo3(name = "read")]
    fn py_read<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let attachment = self.clone();
        awaitable(py, async move { attachment.read().await.map(Bytes) })
    }

    /// |coro|
    ///
    /// Downloads the attachment to a path.
    ///
    /// Parameters
    /// -----------
    /// path: :class:`str` | os.PathLike[:class:`str`]
    ///     The path of the file, which is replaced if it exists.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Downloading the attachment or writing the file failed.
    ///
    /// Returns
    /// --------
    /// :class:`int`
    ///     The size of the file in bytes.
    #[pyo3(name = "save")]
    fn py_save<'py>(&self, py: Python<'py>, path: PathBuf) -> PyResult<Bound<'py, PyAny>> {
        let attachment = self.clone();
        awaitable(py, async move { attachment.save(path).await })
    }

    /// |coro|
    ///
    /// Downloads the attachment as a file that can be sent.
    ///
    /// Parameters
    /// -----------
    /// filename: :class:`str` | :data:`None`
    ///     The name of the file. Defaults to the name of the attachment.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Downloading the attachment failed.
    ///
    /// Returns
    /// --------
    /// :class:`File`
    ///     The file.
    #[pyo3(name = "to_file", signature = (filename = None))]
    fn py_to_file<'py>(
        &self,
        py: Python<'py>,
        filename: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let attachment = self.clone();
        awaitable(
            py,
            async move { attachment.to_file(filename).await.map(PyFile) },
        )
    }
}

stubs! {
    "Attachment" => r#"
    @property
    def issued_at(self) -> datetime.datetime | None: ...
    @property
    def expires_at(self) -> datetime.datetime | None: ...
    @property
    def signature(self) -> str | None: ...
    def is_expired(self) -> bool: ...
    async def read(self) -> bytes: ...
    async def save(self, path: str | os.PathLike[str]) -> int: ...
    async def to_file(self, filename: str | None = None) -> File: ...
"#,
}
