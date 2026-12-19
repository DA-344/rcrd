//! The Python methods of embeds.

use pyo3::prelude::*;
use serde_json::{Map, Value};

use crate::internal::models::Embed;
use crate::python::convert::py_to_json;
use crate::python::stubs::{init_doc, stubs};

#[pymethods]
impl Embed {
    /// Creates an embed.
    ///
    /// Parameters
    /// -----------
    /// title: :class:`str` | :data:`None`
    ///     The embed's title.
    /// description: :class:`str` | :data:`None`
    ///     The embed's description.
    /// url: :class:`str` | :data:`None`
    ///     The embed's URL.
    /// timestamp: :class:`str` | :class:`datetime.datetime` | :data:`None`
    ///     The timestamp shown in the footer. Strings must be in the ISO 8601 format.
    /// color: :class:`int` | :data:`None`
    ///     The colour of the embed as an RGB integer.
    /// footer: :class:`EmbedFooter` | Mapping[:class:`str`, Any] | :data:`None`
    ///     The embed's footer.
    /// image: :class:`EmbedMedia` | Mapping[:class:`str`, Any] | :data:`None`
    ///     The embed's image.
    /// thumbnail: :class:`EmbedMedia` | Mapping[:class:`str`, Any] | :data:`None`
    ///     The embed's thumbnail.
    /// author: :class:`EmbedAuthor` | Mapping[:class:`str`, Any] | :data:`None`
    ///     The embed's author.
    /// fields: Sequence[:class:`EmbedField` | Mapping[:class:`str`, Any]] | :data:`None`
    ///     The embed's fields, up to 25.
    #[new]
    #[pyo3(signature = (*, title = None, description = None, url = None, timestamp = None, color = None, footer = None, image = None, thumbnail = None, author = None, fields = None))]
    fn py_new(
        title: Option<String>,
        description: Option<String>,
        url: Option<String>,
        timestamp: Option<&Bound<'_, PyAny>>,
        color: Option<u32>,
        footer: Option<&Bound<'_, PyAny>>,
        image: Option<&Bound<'_, PyAny>>,
        thumbnail: Option<&Bound<'_, PyAny>>,
        author: Option<&Bound<'_, PyAny>>,
        fields: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let mut map = Map::new();
        let mut put = |key: &str, value: Option<Value>| {
            if let Some(value) = value {
                map.insert(key.to_owned(), value);
            }
        };
        put("title", title.map(Value::String));
        put("description", description.map(Value::String));
        put("url", url.map(Value::String));
        let timestamp = match timestamp {
            Some(ts) if ts.hasattr("isoformat")? => {
                Some(ts.call_method0("isoformat")?.extract::<String>()?)
            }
            Some(ts) => Some(ts.extract::<String>()?),
            None => None,
        };
        put("timestamp", timestamp.map(Value::String));
        put("color", color.map(Value::from));
        put("footer", footer.map(py_to_json).transpose()?);
        put("image", image.map(py_to_json).transpose()?);
        put("thumbnail", thumbnail.map(py_to_json).transpose()?);
        put("author", author.map(py_to_json).transpose()?);
        put("fields", fields.map(py_to_json).transpose()?);
        serde_json::from_value(Value::Object(map))
            .map_err(|e| pyo3::exceptions::PyValueError::new_err(e.to_string()))
    }
}

init_doc! {
    Embed
    /// Creates an embed.
    ///
    /// Parameters
    /// -----------
    /// title: :class:`str` | :data:`None`
    ///     The embed's title.
    /// description: :class:`str` | :data:`None`
    ///     The embed's description.
    /// url: :class:`str` | :data:`None`
    ///     The embed's URL.
    /// timestamp: :class:`str` | :class:`datetime.datetime` | :data:`None`
    ///     The timestamp shown in the footer. Strings must be in the ISO 8601 format.
    /// color: :class:`int` | :data:`None`
    ///     The colour of the embed as an RGB integer.
    /// footer: :class:`EmbedFooter` | Mapping[:class:`str`, Any] | :data:`None`
    ///     The embed's footer.
    /// image: :class:`EmbedMedia` | Mapping[:class:`str`, Any] | :data:`None`
    ///     The embed's image.
    /// thumbnail: :class:`EmbedMedia` | Mapping[:class:`str`, Any] | :data:`None`
    ///     The embed's thumbnail.
    /// author: :class:`EmbedAuthor` | Mapping[:class:`str`, Any] | :data:`None`
    ///     The embed's author.
    /// fields: Sequence[:class:`EmbedField` | Mapping[:class:`str`, Any]] | :data:`None`
    ///     The embed's fields, up to 25.
}

stubs! {
    "Embed" => r#"
    def __init__(
        self,
        *,
        title: str | None = None,
        description: str | None = None,
        url: str | None = None,
        timestamp: str | datetime.datetime | None = None,
        color: int | None = None,
        footer: EmbedFooter | Mapping[str, Any] | None = None,
        image: EmbedMedia | Mapping[str, Any] | None = None,
        thumbnail: EmbedMedia | Mapping[str, Any] | None = None,
        author: EmbedAuthor | Mapping[str, Any] | None = None,
        fields: Sequence[EmbedField | Mapping[str, Any]] | None = None,
    ) -> None: ...
"#
}
