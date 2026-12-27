//! The Python methods of interactions.

use pyo3::prelude::*;

use crate::internal::models::{
    AllowedMentions, Attach, Component, ComponentType, Embed, Interaction, InteractionType,
    MessageFlags, Modal, Snowflake,
};
use crate::python::component::cache_data as cache_data_builder;
use crate::python::convert::{Json, Maybe, PyFields, ToPy, awaitable, cleared, json, json_null};
use crate::python::http::{PyFile, files};
use crate::python::stubs::{init_doc, stubs};

init_doc! {
    Interaction
    /// Creates an interaction of a subclass from another interaction.
    ///
    /// Subclasses are created by the client when its interaction class is a subclass, see
    /// :class:`Client`.
    ///
    /// Parameters
    /// -----------
    /// interaction: :class:`Interaction`
    ///     The interaction to copy.
}

#[pymethods]
impl Interaction {
    /// Creates an interaction of a subclass from another interaction.
    #[new]
    fn py_new(interaction: &Bound<'_, Interaction>) -> Self {
        interaction.get().clone()
    }

    /// :class:`User` | :data:`None`: The user who triggered the interaction.
    #[getter(author)]
    fn py_author<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.py_property(py, "author", || self.author().cloned())
    }

    /// :class:`str` | :data:`None`: The custom ID of the component or modal.
    #[getter(custom_id)]
    fn py_custom_id(&self) -> Option<String> {
        self.custom_id().map(str::to_owned)
    }

    /// list[:class:`str`]: The values selected in a select menu.
    #[getter(values)]
    fn py_values(&self) -> Vec<String> {
        self.values().to_vec()
    }

    /// :class:`Component` | dict[:class:`str`, Any] | :data:`None`: The component that was
    /// used, if the interaction comes from one.
    ///
    /// Only the type and custom ID are available if the message does not include the component.
    #[getter(component)]
    fn py_component<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        if let Some(component) = self.component() {
            return component.to_py(py);
        }
        let Some((kind, custom_id)) = self
            .data
            .as_ref()
            .and_then(|data| data.component_type.zip(data.custom_id.as_deref()))
        else {
            return Ok(py.None().into_bound(py));
        };
        if self.kind != InteractionType::MessageComponent {
            return Ok(py.None().into_bound(py));
        }
        let mut fields = serde_json::json!({"type": kind.value(), "custom_id": custom_id});
        if kind == ComponentType::MenuActionItem {
            fields["label"] = serde_json::json!("");
        }
        let mut component: Component =
            serde_json::from_value(fields).map_err(crate::internal::Error::from)?;
        if component.as_interactive().is_none() {
            return Ok(py.None().into_bound(py));
        }
        if let Ok(http) = self.http() {
            component.attach(http);
        }
        if let Some(message) = &self.message {
            component.set_message_id(message.id);
        }
        component.to_py(py)
    }

    /// dict[:class:`str`, Any]: The values submitted in a modal, mapped by the custom ID of the
    /// field. They are passed as sent by Discord: for example, a checkbox is a :class:`bool`, and the
    /// users of a :class:`UserSelect` are a list of IDs. A :func:`modal_listener` receives
    /// converted values.
    #[getter(modal_values)]
    fn py_modal_values<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.modal_values().to_py(py)
    }

    /// Returns an object that was selected or uploaded in a command, select menu or modal.
    ///
    /// Parameters
    /// -----------
    /// object_id: :class:`SnowflakeLike`
    ///     The ID of the object, such as one of :attr:`values`.
    ///
    /// Returns
    /// --------
    /// :class:`User` | :class:`Member` | :class:`Role` | :class:`Channel` | :class:`Attachment` | :data:`None`
    ///     The object, or :data:`None` if Discord did not include it.
    #[pyo3(name = "resolve")]
    fn py_resolve<'py>(
        &self,
        py: Python<'py>,
        object_id: Snowflake,
    ) -> PyResult<Bound<'py, PyAny>> {
        self.resolve(object_id).to_py(py)
    }

    /// |coro|
    ///
    /// Returns the data that was cached for the component that was used, or for the modal that
    /// was submitted.
    ///
    /// Returns
    /// --------
    /// Any
    ///     The cached data, or :data:`None` if there is none.
    #[pyo3(name = "get_cached_data")]
    fn py_get_cached_data<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let interaction = self.clone();
        awaitable(py, async move { interaction.cached_data().await })
    }

    /// |coro|
    ///
    /// Replaces the data that is cached for the component that was used, or for the modal that
    /// was submitted. Nothing happens for other interactions.
    ///
    /// Parameters
    /// -----------
    /// data: Any
    ///     The data to store.
    #[pyo3(name = "set_cached_data")]
    fn py_set_cached_data<'py>(
        &self,
        py: Python<'py>,
        data: Json<serde_json::Value>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let interaction = self.clone();
        awaitable(py, async move { interaction.set_cached_data(data.0).await })
    }

    /// |coro|
    ///
    /// Responds to the interaction with a message.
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
    /// ephemeral: :class:`bool`
    ///     Whether the message is only visible to the user who triggered the interaction.
    /// flags: :class:`MessageFlags` | :class:`int` | :data:`None`
    ///     The flags to set on the message.
    /// tts: :class:`bool` | :data:`None`
    ///     Whether the message should be sent using text-to-speech.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Sending the response failed.
    ///
    /// Returns
    /// --------
    /// :class:`Message` | :data:`None`
    ///     The message that was sent.
    #[pyo3(name = "respond", signature = (content = String::new(), *, embeds = None, files = None, components = None, allowed_mentions = None, ephemeral = false, flags = None, tts = None))]
    fn py_respond<'py>(
        &self,
        py: Python<'py>,
        content: String,
        embeds: Option<Json<Vec<Embed>>>,
        files: Option<Vec<PyFile>>,
        components: Option<Vec<Component>>,
        allowed_mentions: Option<Json<AllowedMentions>>,
        ephemeral: bool,
        flags: Option<MessageFlags>,
        tts: Option<bool>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let interaction = self.clone();
        let files = self::files(files);
        awaitable(py, async move {
            interaction
                .respond(content)
                .maybe_embeds(json(embeds))
                .files(files)
                .maybe_components(components)
                .maybe_allowed_mentions(json(allowed_mentions))
                .ephemeral(ephemeral)
                .maybe_flags(flags)
                .maybe_tts(tts)
                .await
        })
    }

    /// |coro|
    ///
    /// Acknowledges the interaction, so that a response can be sent later.
    /// For component interactions, the message of the component is edited later unless
    /// ``thinking`` is set.
    ///
    /// Parameters
    /// -----------
    /// ephemeral: :class:`bool`
    ///     Whether the later response is only visible to the user who triggered the
    ///     interaction.
    /// thinking: :class:`bool`
    ///     Whether to send a new message later, with a loading state until then. This only
    ///     applies to component interactions.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Deferring the interaction failed.
    #[pyo3(name = "defer", signature = (*, ephemeral = false, thinking = false))]
    fn py_defer<'py>(
        &self,
        py: Python<'py>,
        ephemeral: bool,
        thinking: bool,
    ) -> PyResult<Bound<'py, PyAny>> {
        let interaction = self.clone();
        awaitable(py, async move {
            interaction
                .defer()
                .ephemeral(ephemeral)
                .thinking(thinking)
                .await
        })
    }

    /// |coro|
    ///
    /// Responds to the component interaction by editing the message the component is attached
    /// to.
    /// Only the given parameters are changed.
    /// :data:`None` removes the value of a parameter that accepts it.
    ///
    /// Parameters
    /// -----------
    /// content: :class:`str` | :data:`None`
    ///     The new content.
    /// embeds: Sequence[:class:`Embed` | Mapping[:class:`str`, Any]] | :data:`None`
    ///     The new embeds.
    /// files: Sequence[:class:`File`] | :data:`None`
    ///     The files to add to the message.
    /// components: Sequence[:class:`MessageComponentLike`] | :data:`None`
    ///     The new components.
    /// allowed_mentions: Mapping[:class:`str`, Any] | :data:`None`
    ///     The mentions that are allowed to notify users.
    /// flags: :class:`MessageFlags` | :class:`int`
    ///     The new flags.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Editing the message failed.
    ///
    /// Returns
    /// --------
    /// :class:`Message` | :data:`None`
    ///     The edited message, if Discord returned it.
    #[pyo3(name = "update", signature = (*, content = Maybe(None), embeds = Maybe(None), files = None, components = Maybe(None), allowed_mentions = None, flags = Maybe(None)))]
    fn py_update<'py>(
        &self,
        py: Python<'py>,
        content: Maybe<Option<String>>,
        embeds: Maybe<Option<Json<Vec<Embed>>>>,
        files: Option<Vec<PyFile>>,
        components: Maybe<Option<Vec<Component>>>,
        allowed_mentions: Option<Json<AllowedMentions>>,
        flags: Maybe<MessageFlags>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let interaction = self.clone();
        let files = self::files(files);
        awaitable(py, async move {
            interaction
                .update()
                .maybe_content(content.0)
                .maybe_embeds(cleared(json_null(embeds)))
                .files(files)
                .maybe_components(cleared(components.0))
                .maybe_allowed_mentions(json(allowed_mentions))
                .maybe_flags(flags.0)
                .await
        })
    }

    /// |coro|
    ///
    /// Responds to the interaction by opening a modal.
    ///
    /// The ``custom_id`` of the modal selects the :func:`modal_listener` that is called when it is
    /// submitted. The ``custom_id`` of every field in it is the name of the parameter that
    /// receives the value of the field: ``rcrd.TextInput("idea")`` is passed to ``idea``.
    ///
    /// Parameters
    /// -----------
    /// custom_id: :class:`str`
    ///     The custom ID of the modal.
    /// title: :class:`str`
    ///     The title of the modal, up to 45 characters.
    /// components: Sequence[:class:`ModalComponentLike`]
    ///     The components of the modal, up to 5.
    /// cache_data: :class:`CacheDataBuilder` | :data:`None`
    ///     The data to cache until the modal is submitted, or a function that returns it. It is
    ///     returned by :meth:`get_cached_data`. Only the data of the last modal opened by a user
    ///     is kept.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Opening the modal failed.
    #[pyo3(name = "send_modal", signature = (custom_id, title, components, *, cache_data = None))]
    fn py_send_modal<'py>(
        &self,
        py: Python<'py>,
        custom_id: String,
        title: String,
        components: Vec<Component>,
        cache_data: Option<Bound<'py, PyAny>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let interaction = self.clone();
        let mut modal = Modal::new(custom_id, title, components);
        if let Some(data) = cache_data {
            modal = modal.cache_data(cache_data_builder(data)?);
        }
        awaitable(py, async move { interaction.send_modal(modal).await })
    }

    /// |coro|
    ///
    /// Responds to the autocomplete interaction with suggested choices.
    ///
    /// Parameters
    /// -----------
    /// choices: Sequence[Mapping[:class:`str`, Any]]
    ///     The choices to suggest, up to 25. Each choice has a ``name`` and a ``value``.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Sending the choices failed.
    #[pyo3(name = "autocomplete")]
    fn py_autocomplete<'py>(
        &self,
        py: Python<'py>,
        choices: Json<Vec<serde_json::Value>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let interaction = self.clone();
        awaitable(py, async move { interaction.autocomplete(choices.0).await })
    }

    /// |coro|
    ///
    /// Sends a follow-up message to the interaction.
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
    /// ephemeral: :class:`bool`
    ///     Whether the message is only visible to the user who triggered the interaction.
    /// flags: :class:`MessageFlags` | :class:`int` | :data:`None`
    ///     The flags to set on the message.
    /// tts: :class:`bool` | :data:`None`
    ///     Whether the message should be sent using text-to-speech.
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
    #[pyo3(name = "followup", signature = (content = String::new(), *, embeds = None, files = None, components = None, allowed_mentions = None, ephemeral = false, flags = None, tts = None))]
    fn py_followup<'py>(
        &self,
        py: Python<'py>,
        content: String,
        embeds: Option<Json<Vec<Embed>>>,
        files: Option<Vec<PyFile>>,
        components: Option<Vec<Component>>,
        allowed_mentions: Option<Json<AllowedMentions>>,
        ephemeral: bool,
        flags: Option<MessageFlags>,
        tts: Option<bool>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let interaction = self.clone();
        let files = self::files(files);
        awaitable(py, async move {
            interaction
                .followup(content)
                .maybe_embeds(json(embeds))
                .files(files)
                .maybe_components(components)
                .maybe_allowed_mentions(json(allowed_mentions))
                .ephemeral(ephemeral)
                .maybe_flags(flags)
                .maybe_tts(tts)
                .await
        })
    }

    /// |coro|
    ///
    /// Fetches the original response to the interaction.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the message failed.
    ///
    /// Returns
    /// --------
    /// :class:`Message`
    ///     The original response.
    #[pyo3(name = "original_response")]
    fn py_original_response<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let interaction = self.clone();
        awaitable(py, async move { interaction.original_response().await })
    }

    /// |coro|
    ///
    /// Edits the original response to the interaction. This also sends the response of a
    /// deferred interaction.
    /// Only the given parameters are changed.
    /// :data:`None` removes the value of a parameter that accepts it.
    ///
    /// Parameters
    /// -----------
    /// content: :class:`str` | :data:`None`
    ///     The new content.
    /// embeds: Sequence[:class:`Embed` | Mapping[:class:`str`, Any]] | :data:`None`
    ///     The new embeds.
    /// files: Sequence[:class:`File`] | :data:`None`
    ///     The files to add to the message.
    /// components: Sequence[:class:`MessageComponentLike`] | :data:`None`
    ///     The new components.
    /// allowed_mentions: Mapping[:class:`str`, Any] | :data:`None`
    ///     The mentions that are allowed to notify users.
    /// flags: :class:`MessageFlags` | :class:`int`
    ///     The new flags.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Editing the message failed.
    ///
    /// Returns
    /// --------
    /// :class:`Message`
    ///     The edited message.
    #[pyo3(name = "edit_original_response", signature = (*, content = Maybe(None), embeds = Maybe(None), files = None, components = Maybe(None), allowed_mentions = None, flags = Maybe(None)))]
    fn py_edit_original_response<'py>(
        &self,
        py: Python<'py>,
        content: Maybe<Option<String>>,
        embeds: Maybe<Option<Json<Vec<Embed>>>>,
        files: Option<Vec<PyFile>>,
        components: Maybe<Option<Vec<Component>>>,
        allowed_mentions: Option<Json<AllowedMentions>>,
        flags: Maybe<MessageFlags>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let interaction = self.clone();
        let files = self::files(files);
        awaitable(py, async move {
            interaction
                .edit_original_response()
                .maybe_content(content.0)
                .maybe_embeds(cleared(json_null(embeds)))
                .files(files)
                .maybe_components(cleared(components.0))
                .maybe_allowed_mentions(json(allowed_mentions))
                .maybe_flags(flags.0)
                .await
        })
    }

    /// |coro|
    ///
    /// Deletes the original response to the interaction.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Deleting the message failed.
    #[pyo3(name = "delete_original_response")]
    fn py_delete_original_response<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let interaction = self.clone();
        awaitable(
            py,
            async move { interaction.delete_original_response().await },
        )
    }

    /// |coro|
    ///
    /// Deletes a follow-up message of the interaction.
    ///
    /// Parameters
    /// -----------
    /// message_id: :class:`SnowflakeLike`
    ///     The ID of the message.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Deleting the message failed.
    #[pyo3(name = "delete_followup")]
    fn py_delete_followup<'py>(
        &self,
        py: Python<'py>,
        message_id: Snowflake,
    ) -> PyResult<Bound<'py, PyAny>> {
        let interaction = self.clone();
        awaitable(
            py,
            async move { interaction.delete_followup(message_id).await },
        )
    }
}

#[pymethods]
impl Interaction {
    /// |coro|
    ///
    /// Edits a follow-up message of the interaction.
    ///
    /// Only the given parameters are changed.
    /// :data:`None` removes the value of a parameter that accepts it.
    ///
    /// Parameters
    /// -----------
    /// message_id: :class:`SnowflakeLike`
    ///     The ID of the message.
    /// content: :class:`str` | :data:`None`
    ///     The new content.
    /// embeds: Sequence[:class:`Embed` | Mapping[:class:`str`, Any]] | :data:`None`
    ///     The new embeds.
    /// files: Sequence[:class:`File`] | :data:`None`
    ///     The files to add to the message.
    /// components: Sequence[:class:`MessageComponentLike`] | :data:`None`
    ///     The new components.
    /// allowed_mentions: Mapping[:class:`str`, Any] | :data:`None`
    ///     The mentions that are allowed to notify users.
    /// flags: :class:`MessageFlags` | :class:`int`
    ///     The new flags.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Editing the message failed.
    ///
    /// Returns
    /// --------
    /// :class:`Message`
    ///     The edited message.
    #[pyo3(name = "edit_followup", signature = (message_id, *, content = Maybe(None), embeds = Maybe(None), files = None, components = Maybe(None), allowed_mentions = None, flags = Maybe(None)))]
    fn py_edit_followup<'py>(
        &self,
        py: Python<'py>,
        message_id: Snowflake,
        content: Maybe<Option<String>>,
        embeds: Maybe<Option<Json<Vec<Embed>>>>,
        files: Option<Vec<PyFile>>,
        components: Maybe<Option<Vec<Component>>>,
        allowed_mentions: Option<Json<AllowedMentions>>,
        flags: Maybe<MessageFlags>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let interaction = self.clone();
        let files = self::files(files);
        awaitable(py, async move {
            interaction
                .edit_followup(message_id)
                .maybe_content(content.0)
                .maybe_embeds(cleared(json_null(embeds)))
                .files(files)
                .maybe_components(cleared(components.0))
                .maybe_allowed_mentions(json(allowed_mentions))
                .maybe_flags(flags.0)
                .await
        })
    }
}

stubs! {
    "Interaction" => r#"
    def __init__(self, interaction: Interaction) -> None: ...
    @property
    def author(self) -> User | None: ...
    @property
    def custom_id(self) -> str | None: ...
    @property
    def values(self) -> list[str]: ...
    @property
    def component(self) -> Component | dict[str, Any] | None: ...
    @property
    def modal_values(self) -> dict[str, Any]: ...
    def resolve(self, object_id: SnowflakeLike) -> User | Member | Role | Channel | Attachment | None: ...
    async def get_cached_data(self) -> Any: ...
    async def set_cached_data(self, data: Any) -> None: ...
    async def respond(
        self,
        content: str = "",
        *,
        embeds: Sequence[Embed | Mapping[str, Any]] | None = None,
        files: Sequence[File] | None = None,
        components: Sequence[MessageComponentLike] | None = None,
        allowed_mentions: Mapping[str, Any] | None = None,
        ephemeral: bool = False,
        flags: MessageFlags | int | None = None,
        tts: bool | None = None,
    ) -> Message | None: ...
    async def defer(self, *, ephemeral: bool = False, thinking: bool = False) -> None: ...
    async def update(
        self,
        *,
        content: str | None | Unset = UNSET,
        embeds: Sequence[Embed | Mapping[str, Any]] | None | Unset = UNSET,
        files: Sequence[File] | None = None,
        components: Sequence[MessageComponentLike] | None | Unset = UNSET,
        allowed_mentions: Mapping[str, Any] | None = None,
        flags: MessageFlags | int | Unset = UNSET,
    ) -> Message | None: ...
    async def send_modal(
        self,
        custom_id: str,
        title: str,
        components: Sequence[ModalComponentLike],
        *,
        cache_data: CacheDataBuilder | None = None,
    ) -> None: ...
    async def autocomplete(self, choices: Sequence[Mapping[str, Any]]) -> None: ...
    async def followup(
        self,
        content: str = "",
        *,
        embeds: Sequence[Embed | Mapping[str, Any]] | None = None,
        files: Sequence[File] | None = None,
        components: Sequence[MessageComponentLike] | None = None,
        allowed_mentions: Mapping[str, Any] | None = None,
        ephemeral: bool = False,
        flags: MessageFlags | int | None = None,
        tts: bool | None = None,
    ) -> Message: ...
    async def original_response(self) -> Message: ...
    async def edit_original_response(
        self,
        *,
        content: str | None | Unset = UNSET,
        embeds: Sequence[Embed | Mapping[str, Any]] | None | Unset = UNSET,
        files: Sequence[File] | None = None,
        components: Sequence[MessageComponentLike] | None | Unset = UNSET,
        allowed_mentions: Mapping[str, Any] | None = None,
        flags: MessageFlags | int | Unset = UNSET,
    ) -> Message: ...
    async def delete_original_response(self) -> None: ...
    async def delete_followup(self, message_id: SnowflakeLike) -> None: ...
    async def edit_followup(self, message_id: SnowflakeLike, *, content: str | None | Unset = UNSET, embeds: Sequence[Embed | Mapping[str, Any]] | None | Unset = UNSET, files: Sequence[File] | None = None, components: Sequence[MessageComponentLike] | None | Unset = UNSET, allowed_mentions: Mapping[str, Any] | None = None, flags: MessageFlags | int | Unset = UNSET) -> Message: ...
"#,
}
