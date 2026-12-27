//! The Python methods of users.

use pyo3::prelude::*;

use crate::internal::models::{AllowedMentions, Embed, MessageFlags, User};
use crate::python::convert::{Json, PyFields, awaitable, json};
use crate::python::http::{PyFile, files};
use crate::python::stubs::stubs;

#[pymethods]
impl User {
    /// :class:`str`: The string used to mention the user.
    #[getter(mention)]
    fn py_mention<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.py_property(py, "mention", || self.mention())
    }

    /// :class:`str`: The user's display name, or the username if no display name is set.
    #[getter(display_name)]
    fn py_display_name<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.py_property(py, "display_name", || self.display_name().to_owned())
    }

    /// :class:`Asset` | :data:`None`: The user's avatar, if it has one.
    #[getter(avatar)]
    fn py_avatar<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.py_property(py, "avatar", || self.avatar())
    }

    /// :class:`Asset`: The avatar Discord shows for the user if it does not have one.
    #[getter(default_avatar)]
    fn py_default_avatar<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.py_property(py, "default_avatar", || self.default_avatar())
    }

    /// :class:`Asset`: The user's avatar, or the default avatar if it does not have one.
    #[getter(display_avatar)]
    fn py_display_avatar<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.py_property(py, "display_avatar", || self.display_avatar())
    }

    /// :class:`Asset` | :data:`None`: The user's banner, if it has one.
    #[getter(banner)]
    fn py_banner<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.py_property(py, "banner", || self.banner())
    }

    /// |coro|
    ///
    /// Opens a direct message with the user, or returns the existing one.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Opening the direct message failed.
    ///
    /// Returns
    /// --------
    /// :class:`DMChannel`
    ///     The direct message channel.
    #[pyo3(name = "create_dm")]
    fn py_create_dm<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let user = self.clone();
        awaitable(py, async move { user.create_dm().await })
    }

    /// |coro|
    ///
    /// Fetches the user again.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the user failed.
    ///
    /// Returns
    /// --------
    /// :class:`User`
    ///     The user with up-to-date data.
    #[pyo3(name = "refresh")]
    fn py_refresh<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let user = self.clone();
        awaitable(py, async move { user.refresh().await })
    }

    /// |coro|
    ///
    /// Sends a direct message to the user.
    ///
    /// Parameters
    /// -----------
    /// content: :class:`str`
    ///     The content of the message.
    /// embeds: Sequence[:class:`Embed` | Mapping[:class:`str`, Any]] | :data:`None`
    ///     The embeds to send with the message.
    /// files: Sequence[:class:`File`] | :data:`None`
    ///     The files to upload with the message.
    /// components: Sequence[:class:`MessageComponentLike`] | :data:`None`
    ///     The components to send with the message.
    /// allowed_mentions: Mapping[:class:`str`, Any] | :data:`None`
    ///     The mentions that are allowed to notify users.
    /// flags: :class:`MessageFlags` | :class:`int` | :data:`None`
    ///     The flags to set on the message.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Sending the message failed.
    ///
    /// Returns
    /// --------
    /// :class:`Message`
    ///     The message that was sent.
    #[pyo3(name = "send", signature = (content = String::new(), *, embeds = None, files = None, components = None, allowed_mentions = None, flags = None))]
    fn py_send<'py>(
        &self,
        py: Python<'py>,
        content: String,
        embeds: Option<Json<Vec<Embed>>>,
        files: Option<Vec<PyFile>>,
        components: Option<Vec<crate::internal::models::Component>>,
        allowed_mentions: Option<Json<AllowedMentions>>,
        flags: Option<MessageFlags>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let user = self.clone();
        let files = self::files(files);
        awaitable(py, async move {
            user.send(content)
                .maybe_embeds(json(embeds))
                .files(files)
                .maybe_components(components)
                .maybe_allowed_mentions(json(allowed_mentions))
                .maybe_flags(flags)
                .await
        })
    }
}

stubs! {
    "User" => r#"
    @property
    def mention(self) -> str: ...
    @property
    def display_name(self) -> str: ...
    @property
    def avatar(self) -> Asset | None: ...
    @property
    def default_avatar(self) -> Asset: ...
    @property
    def display_avatar(self) -> Asset: ...
    @property
    def banner(self) -> Asset | None: ...
    async def create_dm(self) -> DMChannel: ...
    async def refresh(self) -> User: ...
    async def send(
        self,
        content: str = "",
        *,
        embeds: Sequence[Embed | Mapping[str, Any]] | None = None,
        files: Sequence[File] | None = None,
        components: Sequence[MessageComponentLike] | None = None,
        allowed_mentions: Mapping[str, Any] | None = None,
        flags: MessageFlags | int | None = None,
    ) -> Message: ...
"#
}
