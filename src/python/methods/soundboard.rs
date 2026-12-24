//! The Python methods of soundboard sounds.

use pyo3::prelude::*;

use crate::internal::models::{Guild, Snowflake, SoundboardSound};
use crate::python::convert::{Bytes, Maybe, awaitable};
use crate::python::stubs::stubs;

#[pymethods]
impl Guild {
    /// |coro|
    ///
    /// Fetches the soundboard sounds of the guild.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the sounds failed.
    ///
    /// Returns
    /// --------
    /// list[:class:`SoundboardSound`]
    ///     The guild's soundboard sounds.
    #[pyo3(name = "fetch_soundboard_sounds")]
    fn py_fetch_soundboard_sounds<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let object = self.clone();
        awaitable(py, async move { object.soundboard_sounds().await })
    }

    /// |coro|
    ///
    /// Fetches a soundboard sound of the guild.
    ///
    /// Parameters
    /// -----------
    /// sound_id: :class:`SnowflakeLike`
    ///     The ID of the sound.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the sound failed.
    ///
    /// Returns
    /// --------
    /// :class:`SoundboardSound`
    ///     The requested sound.
    #[pyo3(name = "fetch_soundboard_sound", signature = (sound_id))]
    fn py_fetch_soundboard_sound<'py>(
        &self,
        py: Python<'py>,
        sound_id: Snowflake,
    ) -> PyResult<Bound<'py, PyAny>> {
        let object = self.clone();
        awaitable(
            py,
            async move { object.fetch_soundboard_sound(sound_id).await },
        )
    }

    /// |coro|
    ///
    /// Creates a soundboard sound in the guild.
    ///
    /// Parameters
    /// -----------
    /// name: :class:`str`
    ///     The name of the sound.
    /// sound: :class:`str`
    ///     The MP3 or Ogg file, as a data URI. It can have up to 512 KB and 5.2 seconds.
    /// volume: :class:`float` | :data:`None`
    ///     The volume of the sound, from 0 to 1.
    /// emoji_id: :class:`SnowflakeLike` | :data:`None`
    ///     The ID of the custom emoji of the sound.
    /// emoji_name: :class:`str` | :data:`None`
    ///     The Unicode character of the emoji of the sound.
    /// reason: :class:`str` | :data:`None`
    ///     The reason for doing this action. Shows up on the audit log.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Creating the sound failed.
    ///
    /// Returns
    /// --------
    /// :class:`SoundboardSound`
    ///     The created sound.
    #[pyo3(name = "create_soundboard_sound", signature = (name, sound, *, volume = None, emoji_id = None, emoji_name = None, reason = None))]
    fn py_create_soundboard_sound<'py>(
        &self,
        py: Python<'py>,
        name: String,
        sound: String,
        volume: Option<f64>,
        emoji_id: Option<Snowflake>,
        emoji_name: Option<String>,
        reason: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let object = self.clone();
        awaitable(py, async move {
            object
                .create_soundboard_sound(name, sound)
                .maybe_volume(volume)
                .maybe_emoji_id(emoji_id)
                .maybe_emoji_name(emoji_name)
                .maybe_reason(reason)
                .await
        })
    }
}

#[pymethods]
impl SoundboardSound {
    /// :class:`str`: The URL of the audio file, which is an MP3 or Ogg file.
    #[getter(url)]
    fn py_url(&self) -> String {
        self.url()
    }

    /// :class:`bool`: Whether the sound can be used in every guild.
    #[getter(is_default)]
    fn py_is_default(&self) -> bool {
        self.is_default()
    }

    /// |coro|
    ///
    /// Fetches the sound again. Default sounds can not be fetched.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the sound failed.
    ///
    /// Returns
    /// --------
    /// :class:`SoundboardSound`
    ///     The sound with up-to-date data.
    #[pyo3(name = "refresh")]
    fn py_refresh<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let object = self.clone();
        awaitable(py, async move { object.refresh().await })
    }

    /// |coro|
    ///
    /// Downloads the sound.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Downloading the sound failed.
    ///
    /// Returns
    /// --------
    /// :class:`bytes`
    ///     The contents of the audio file.
    #[pyo3(name = "read")]
    fn py_read<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let object = self.clone();
        awaitable(py, async move { object.read().await.map(Bytes) })
    }

    /// |coro|
    ///
    /// Plays the sound in a voice channel the client is connected to.
    ///
    /// Parameters
    /// -----------
    /// channel_id: :class:`SnowflakeLike`
    ///     The ID of the voice channel.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Playing the sound failed.
    #[pyo3(name = "play", signature = (channel_id))]
    fn py_play<'py>(&self, py: Python<'py>, channel_id: Snowflake) -> PyResult<Bound<'py, PyAny>> {
        let object = self.clone();
        awaitable(py, async move { object.play(channel_id).await })
    }

    /// |coro|
    ///
    /// Edits the sound.
    ///
    /// Only the given parameters are changed.
    /// :data:`None` removes the value of a parameter that accepts it.
    ///
    /// Parameters
    /// -----------
    /// name: :class:`str`
    ///     The new name.
    /// volume: :class:`float` | :data:`None`
    ///     The volume of the sound, from 0 to 1.
    /// emoji_id: :class:`SnowflakeLike` | :data:`None`
    ///     The ID of the custom emoji of the sound.
    /// emoji_name: :class:`str` | :data:`None`
    ///     The Unicode character of the emoji of the sound.
    /// reason: :class:`str` | :data:`None`
    ///     The reason for doing this action. Shows up on the audit log.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Editing the sound failed.
    ///
    /// Returns
    /// --------
    /// :class:`SoundboardSound`
    ///     The edited sound.
    #[pyo3(name = "edit", signature = (*, name = Maybe(None), volume = Maybe(None), emoji_id = Maybe(None), emoji_name = Maybe(None), reason = None))]
    fn py_edit<'py>(
        &self,
        py: Python<'py>,
        name: Maybe<String>,
        volume: Maybe<Option<f64>>,
        emoji_id: Maybe<Option<Snowflake>>,
        emoji_name: Maybe<Option<String>>,
        reason: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let object = self.clone();
        awaitable(py, async move {
            object
                .edit()
                .maybe_name(name.0)
                .maybe_volume(volume.0)
                .maybe_emoji_id(emoji_id.0)
                .maybe_emoji_name(emoji_name.0)
                .maybe_reason(reason)
                .await
        })
    }

    /// |coro|
    ///
    /// Deletes the sound.
    ///
    /// Parameters
    /// -----------
    /// reason: :class:`str` | :data:`None`
    ///     The reason for doing this action. Shows up on the audit log.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Deleting the sound failed.
    #[pyo3(name = "delete", signature = (*, reason = None))]
    fn py_delete<'py>(
        &self,
        py: Python<'py>,
        reason: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let object = self.clone();
        awaitable(
            py,
            async move { object.delete().maybe_reason(reason).await },
        )
    }
}

stubs! {
    "Guild" => r#"
    async def fetch_soundboard_sounds(self) -> list[SoundboardSound]: ...
    async def fetch_soundboard_sound(self, sound_id: SnowflakeLike) -> SoundboardSound: ...
    async def create_soundboard_sound(self, name: str, sound: str, *, volume: float | None = None, emoji_id: SnowflakeLike | None = None, emoji_name: str | None = None, reason: str | None = None) -> SoundboardSound: ...
"#,
    "SoundboardSound" => r#"
    @property
    def url(self) -> str: ...
    @property
    def is_default(self) -> bool: ...
    async def refresh(self) -> SoundboardSound: ...
    async def read(self) -> bytes: ...
    async def play(self, channel_id: SnowflakeLike) -> None: ...
    async def edit(self, *, name: str | Unset = UNSET, volume: float | None | Unset = UNSET, emoji_id: SnowflakeLike | None | Unset = UNSET, emoji_name: str | None | Unset = UNSET, reason: str | None = None) -> SoundboardSound: ...
    async def delete(self, *, reason: str | None = None) -> None: ...
"#,
}
