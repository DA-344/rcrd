//! The Python methods of images, and the images of the models.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::PathBuf;

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

use crate::internal::models::{
    Application, Asset, AvatarDecorationData, Emoji, Guild, GuildPreview, GuildScheduledEvent,
    IntegrationApplication, PartialGuild, Role, Sticker, StickerItem, Team, UserPrimaryGuild,
    Webhook,
};
use crate::python::convert::{Bytes, PyFields, awaitable};
use crate::python::http::PyFile;
use crate::python::stubs::stubs;

#[pymethods]
impl Asset {
    /// :class:`str`: The format of the image, such as ``png``. Stickers that use Lottie have the
    /// format ``json``.
    #[getter(format)]
    fn py_format(&self) -> &str {
        self.format()
    }

    /// :class:`int` | :data:`None`: The size in the URL, which is the largest size of the image that
    /// is returned.
    #[getter(size)]
    fn py_size(&self) -> Option<u32> {
        self.size()
    }

    /// Returns the image with another size or format. Animated images stay animated in the formats
    /// that support it, so ``png`` can be used to get a still image.
    ///
    /// Default avatars and stickers only have one size and format, and avatar decorations only have
    /// one format, so these are not changed.
    ///
    /// Parameters
    /// -----------
    /// size: :class:`int` | :data:`None`
    ///     The new size, which is a power of two between 16 and 4096.
    /// format: :class:`str` | :data:`None`
    ///     The new format: ``png``, ``jpg``, ``jpeg``, ``webp``, ``avif`` or, for animated images,
    ///     ``gif``.
    ///
    /// Raises
    /// -------
    /// ValueError
    ///     The size or the format is not valid.
    ///
    /// Returns
    /// --------
    /// :class:`Asset`
    ///     The new image.
    #[pyo3(name = "replace", signature = (*, size = None, format = None))]
    fn py_replace(&self, size: Option<u32>, format: Option<&str>) -> PyResult<Self> {
        self.replace(size, format)
            .map_err(|error| PyValueError::new_err(error.to_string()))
    }

    /// |coro|
    ///
    /// Downloads the image.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Downloading the image failed.
    ///
    /// Returns
    /// --------
    /// :class:`bytes`
    ///     The contents of the image.
    #[pyo3(name = "read")]
    fn py_read<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let image = self.clone();
        awaitable(py, async move { image.read().await.map(Bytes) })
    }

    /// |coro|
    ///
    /// Downloads the image to a path.
    ///
    /// Parameters
    /// -----------
    /// path: :class:`str` | os.PathLike[:class:`str`]
    ///     The path of the file, which is replaced if it exists.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Downloading the image or writing the file failed.
    ///
    /// Returns
    /// --------
    /// :class:`int`
    ///     The size of the file in bytes.
    #[pyo3(name = "save")]
    fn py_save<'py>(&self, py: Python<'py>, path: PathBuf) -> PyResult<Bound<'py, PyAny>> {
        let image = self.clone();
        awaitable(py, async move { image.save(path).await })
    }

    /// |coro|
    ///
    /// Downloads the image as a file that can be sent.
    ///
    /// Parameters
    /// -----------
    /// filename: :class:`str` | :data:`None`
    ///     The name of the file. Defaults to the key of the image.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Downloading the image failed.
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
        let image = self.clone();
        awaitable(py, async move { image.to_file(filename).await.map(PyFile) })
    }

    /// |coro|
    ///
    /// Downloads the image as a data URI, which is what methods that change an image accept, such as
    /// :meth:`Guild.edit`. Images are downloaded as PNG or GIF if Discord does not accept uploads in
    /// their format.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Downloading the image failed.
    /// ClientException
    ///     The image is a sticker that uses Lottie.
    ///
    /// Returns
    /// --------
    /// :class:`str`
    ///     The data URI.
    #[pyo3(name = "to_data_uri")]
    fn py_to_data_uri<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let image = self.clone();
        awaitable(py, async move { image.to_data_uri().await })
    }

    /// Returns the URL of the image.
    fn __str__(&self) -> &str {
        &self.url
    }

    /// Returns whether both images have the same URL.
    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other.cast::<Self>().is_ok_and(|other| other.get() == self)
    }

    /// Returns the hash of the URL.
    fn __hash__(&self) -> u64 {
        let mut hasher = DefaultHasher::new();
        self.hash(&mut hasher);
        hasher.finish()
    }
}

#[pymethods]
impl Guild {
    /// :class:`Asset` | :data:`None`: The guild's icon, if it has one.
    #[getter(icon)]
    fn py_icon<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.py_property(py, "icon", || self.icon())
    }

    /// :class:`Asset` | :data:`None`: The image shown behind invites to the guild, if it has one.
    #[getter(splash)]
    fn py_splash<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.py_property(py, "splash", || self.splash())
    }

    /// :class:`Asset` | :data:`None`: The image shown in server discovery, if it has one.
    #[getter(discovery_splash)]
    fn py_discovery_splash<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.py_property(py, "discovery_splash", || self.discovery_splash())
    }

    /// :class:`Asset` | :data:`None`: The guild's banner, if it has one.
    #[getter(banner)]
    fn py_banner<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.py_property(py, "banner", || self.banner())
    }
}

#[pymethods]
impl PartialGuild {
    /// :class:`Asset` | :data:`None`: The guild's icon, if it has one.
    #[getter(icon)]
    fn py_icon<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.py_property(py, "icon", || self.icon())
    }

    /// :class:`Asset` | :data:`None`: The guild's banner, if it has one.
    #[getter(banner)]
    fn py_banner<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.py_property(py, "banner", || self.banner())
    }
}

#[pymethods]
impl GuildPreview {
    /// :class:`Asset` | :data:`None`: The guild's icon, if it has one.
    #[getter(icon)]
    fn py_icon<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.py_property(py, "icon", || self.icon())
    }

    /// :class:`Asset` | :data:`None`: The image shown behind invites to the guild, if it has one.
    #[getter(splash)]
    fn py_splash<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.py_property(py, "splash", || self.splash())
    }

    /// :class:`Asset` | :data:`None`: The image shown in server discovery, if it has one.
    #[getter(discovery_splash)]
    fn py_discovery_splash<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.py_property(py, "discovery_splash", || self.discovery_splash())
    }
}

#[pymethods]
impl Role {
    /// :class:`Asset` | :data:`None`: The role's icon, if it has one.
    #[getter(icon)]
    fn py_icon<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.py_property(py, "icon", || self.icon())
    }
}

#[pymethods]
impl Webhook {
    /// :class:`Asset` | :data:`None`: The webhook's avatar, if it has one.
    #[getter(avatar)]
    fn py_avatar<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.py_property(py, "avatar", || self.avatar())
    }
}

#[pymethods]
impl Emoji {
    /// :class:`Asset` | :data:`None`: The image of the emoji. This is :data:`None` for Unicode emojis.
    #[getter(image)]
    fn py_image<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.py_property(py, "image", || self.image())
    }
}

#[pymethods]
impl UserPrimaryGuild {
    /// :class:`Asset` | :data:`None`: The badge of the tag, if it is known.
    #[getter(badge)]
    fn py_badge<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.py_property(py, "badge", || self.badge())
    }
}

#[pymethods]
impl Sticker {
    /// :class:`Asset`: The image of the sticker.
    #[getter(image)]
    fn py_image<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.py_property(py, "image", || self.image())
    }
}

#[pymethods]
impl StickerItem {
    /// :class:`Asset`: The image of the sticker.
    #[getter(image)]
    fn py_image<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.py_property(py, "image", || self.image())
    }
}

#[pymethods]
impl AvatarDecorationData {
    /// :class:`Asset`: The image of the decoration.
    #[getter(asset)]
    fn py_asset<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.py_property(py, "asset", || self.asset())
    }
}

#[pymethods]
impl GuildScheduledEvent {
    /// :class:`Asset` | :data:`None`: The event's cover image, if it has one.
    #[getter(image)]
    fn py_image<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.py_property(py, "image", || self.image())
    }
}

#[pymethods]
impl Application {
    /// :class:`Asset` | :data:`None`: The application's icon, if it has one.
    #[getter(icon)]
    fn py_icon<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.py_property(py, "icon", || self.icon())
    }

    /// :class:`Asset` | :data:`None`: The application's cover image, if it has one.
    #[getter(cover_image)]
    fn py_cover_image<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.py_property(py, "cover_image", || self.cover_image())
    }
}

#[pymethods]
impl Team {
    /// :class:`Asset` | :data:`None`: The team's icon, if it has one.
    #[getter(icon)]
    fn py_icon<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.py_property(py, "icon", || self.icon())
    }
}

#[pymethods]
impl IntegrationApplication {
    /// :class:`Asset` | :data:`None`: The application's icon, if it has one.
    #[getter(icon)]
    fn py_icon<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.py_property(py, "icon", || self.icon())
    }
}

stubs! {
    "Asset" => r#"
    @property
    def format(self) -> str: ...
    @property
    def size(self) -> int | None: ...
    def replace(self, *, size: int | None = None, format: Literal["png", "jpg", "jpeg", "webp", "avif", "gif"] | None = None) -> Asset: ...
    async def read(self) -> bytes: ...
    async def save(self, path: str | os.PathLike[str]) -> int: ...
    async def to_file(self, filename: str | None = None) -> File: ...
    async def to_data_uri(self) -> str: ...
"#,
    "Guild" => r#"
    @property
    def icon(self) -> Asset | None: ...
    @property
    def splash(self) -> Asset | None: ...
    @property
    def discovery_splash(self) -> Asset | None: ...
    @property
    def banner(self) -> Asset | None: ...
"#,
    "PartialGuild" => r#"
    @property
    def icon(self) -> Asset | None: ...
    @property
    def banner(self) -> Asset | None: ...
"#,
    "GuildPreview" => r#"
    @property
    def icon(self) -> Asset | None: ...
    @property
    def splash(self) -> Asset | None: ...
    @property
    def discovery_splash(self) -> Asset | None: ...
"#,
    "Role" => r#"
    @property
    def icon(self) -> Asset | None: ...
"#,
    "Webhook" => r#"
    @property
    def avatar(self) -> Asset | None: ...
"#,
    "Emoji" => r#"
    @property
    def image(self) -> Asset | None: ...
"#,
    "UserPrimaryGuild" => r#"
    @property
    def badge(self) -> Asset | None: ...
"#,
    "Sticker" => r#"
    @property
    def image(self) -> Asset: ...
"#,
    "StickerItem" => r#"
    @property
    def image(self) -> Asset: ...
"#,
    "AvatarDecorationData" => r#"
    @property
    def asset(self) -> Asset: ...
"#,
    "GuildScheduledEvent" => r#"
    @property
    def image(self) -> Asset | None: ...
"#,
    "Application" => r#"
    @property
    def icon(self) -> Asset | None: ...
    @property
    def cover_image(self) -> Asset | None: ...
"#,
    "Team" => r#"
    @property
    def icon(self) -> Asset | None: ...
"#,
    "IntegrationApplication" => r#"
    @property
    def icon(self) -> Asset | None: ...
"#,
}
