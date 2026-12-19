//! Components in Python: constructors, conversion of component arguments,
//! `cache_data` builders and `get_cached_data()`.
//!
//! Component arguments (`components=[...]`) accept the component classes,
//! dicts in Discord's format and plain strings (text displays). Conversion
//! goes through the Discord JSON format, except that `cache_data` builders
//! (Python callables, which JSON can't hold) are collected first and put
//! back on the converted components by `custom_id`.

use std::collections::HashMap;
use std::sync::Arc;

use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PyString, PyTuple};
use serde_json::{Map, Value};

use super::convert::{ToPy, awaitable, py_to_json, to_py_serde};
use super::gateway::PyCache;
use super::stubs::{init_doc, stubs};
use crate::internal::models::component::*;

// ---- Component <-> Python ------------------------------------------------------------

/// Calls a macro with every component type.
macro_rules! for_each_component {
    ($mac:ident) => {
        $mac! {
            ActionRow(ActionRow), Button(Button), StringSelect(StringSelect), TextInput(TextInput),
            UserSelect(UserSelect), RoleSelect(RoleSelect), MentionableSelect(MentionableSelect),
            ChannelSelect(ChannelSelect), Section(Section), TextDisplay(TextDisplay), Thumbnail(Thumbnail),
            MediaGallery(MediaGallery), File(FileComponent), Separator(Separator), Container(Container),
            Label(Label), FileUpload(FileUpload), RadioGroup(RadioGroup), CheckboxGroup(CheckboxGroup),
            Checkbox(Checkbox), Collapsible(Collapsible), OverflowMenu(OverflowMenu),
            MenuActionItem(MenuActionItem), ColorPicker(ColorPicker)
        }
    };
}

/// Implements [`ToPy`] and the conversion from Python for the component types.
macro_rules! impl_to_py {
    ($($variant:ident($ty:ty)),*) => {
        impl ToPy for Component {
            /// Converts the component to an instance of its Python class. Unrecognised components
            /// are converted to dictionaries.
            fn to_py<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
                match self {
                    $(Component::$variant(component) => component.to_py(py),)*
                    Component::Unknown(value) => to_py_serde(py, value),
                }
            }
        }

        /// Returns the component held by an instance of a Python component class.
        fn native(obj: &Bound<'_, PyAny>) -> Option<Component> {
            $(
                if let Ok(component) = obj.cast::<$ty>() {
                    return Some(Component::$variant(component.get().clone()));
                }
            )*
            None
        }
    };
}

for_each_component!(impl_to_py);

impl<'a, 'py> FromPyObject<'a, 'py> for Component {
    /// The error returned when the operation fails.
    type Error = PyErr;

    /// Converts a Python argument to the Rust type.
    fn extract(obj: pyo3::Borrowed<'a, 'py, PyAny>) -> PyResult<Self> {
        let obj = obj.to_owned();
        if let Some(component) = native(&obj) {
            return Ok(component);
        }
        let mut builders = HashMap::new();
        collect_builders(&obj, &mut builders)?;
        let mut component: Component = serde_json::from_value(component_json(&obj)?)
            .map_err(|e| PyValueError::new_err(e.to_string()))?;
        if let Component::Unknown(value) = &component {
            return Err(PyValueError::new_err(format!(
                "not a valid component: {value}"
            )));
        }
        reattach(&mut component, &builders);
        Ok(component)
    }
}

/// Converts a component argument to JSON. Strings are converted to text displays.
fn component_json(obj: &Bound<'_, PyAny>) -> PyResult<Value> {
    if let Ok(text) = obj.cast::<PyString>() {
        return Ok(
            serde_json::json!({ "type": ComponentType::TextDisplay.value(), "content": text.to_str()? }),
        );
    }
    if let Some(component) = native(obj) {
        return serde_json::to_value(component).map_err(|e| PyValueError::new_err(e.to_string()));
    }
    if obj.is_instance_of::<PyDict>() || obj.hasattr("to_dict")? {
        let mut value = py_to_json(obj)?;
        // Strings inside nested component lists are text displays too.
        if let (Value::Object(map), Ok(dict)) = (&mut value, obj.cast::<PyDict>()) {
            for key in ["components", "accessory", "component"] {
                if let Some(item) = dict.get_item(key)? {
                    map.insert(key.into(), components_json(key, &item)?);
                }
            }
        }
        return Ok(value);
    }
    Err(PyTypeError::new_err(format!(
        "expected a component, a dict or a str, got {}",
        obj.get_type().name()?
    )))
}

/// Converts an argument that contains components to JSON.
fn components_json(key: &str, value: &Bound<'_, PyAny>) -> PyResult<Value> {
    match key {
        "components" if value.is_instance_of::<PyList>() || value.is_instance_of::<PyTuple>() => {
            value
                .try_iter()?
                .map(|item| component_json(&item?))
                .collect::<PyResult<Vec<_>>>()
                .map(Value::Array)
        }
        "accessory" | "component" => component_json(value),
        _ => py_to_json(value),
    }
}

/// The functions that build cached data, mapped by custom ID.
type Builders = HashMap<String, CacheData>;

/// Collects the ``cache_data`` functions of the components in an argument, including components
/// inside others.
fn collect_builders(obj: &Bound<'_, PyAny>, out: &mut Builders) -> PyResult<()> {
    if let Some(component) = native(obj) {
        for nested in component.walk() {
            if let Some(interactive) = nested.as_interactive()
                && let (Some(custom_id), Some(builder)) =
                    (interactive.custom_id(), interactive.cache_data_builder())
            {
                out.insert(custom_id.to_owned(), builder.clone());
            }
        }
    } else if let Ok(dict) = obj.cast::<PyDict>() {
        for value in dict.values() {
            collect_builders(&value, out)?;
        }
    } else if obj.is_instance_of::<PyList>() || obj.is_instance_of::<PyTuple>() {
        for item in obj.try_iter()? {
            collect_builders(&item?, out)?;
        }
    } else if !obj.is_instance_of::<PyString>()
        && let Ok(items) = obj.cast::<OverflowMenuGroup>()
    {
        for item in &items.get().components {
            collect_builders(&item.to_py(obj.py())?, out)?;
        }
    } else if let Ok(item) = obj.cast::<CollapsibleItem>() {
        for component in &item.get().components {
            collect_builders(&component.to_py(obj.py())?, out)?;
        }
    }
    Ok(())
}

/// Restores the ``cache_data`` functions of a component and the components inside it.
fn reattach(component: &mut Component, builders: &Builders) {
    if let Some(interactive) = component.as_interactive_mut()
        && interactive.cache_data_builder().is_none()
        && let Some(builder) = interactive.custom_id().and_then(|id| builders.get(id))
    {
        interactive.set_cache_data_builder(Some(builder.clone()));
    }
    for child in component.children_mut() {
        reattach(child, builders);
    }
}

/// Creates a builder from a ``cache_data`` argument, which is a function, a coroutine function or
/// the data itself.
fn cache_data(value: Bound<'_, PyAny>) -> PyResult<CacheData> {
    if !value.is_callable() {
        return Ok(CacheData::value(py_to_json(&value)?));
    }
    let callable = Arc::new(value.unbind());
    Ok(CacheData::try_new(move || {
        let callable = Arc::clone(&callable);
        async move {
            let error =
                |e: PyErr| crate::internal::Error::Other(format!("cache_data builder failed: {e}"));
            let pending = Python::attach(|py| -> PyResult<Result<Value, _>> {
                let result = callable.bind(py).call0()?;
                if result.hasattr("__await__")? {
                    Ok(Err(pyo3_async_runtimes::tokio::into_future(result)?))
                } else {
                    Ok(Ok(py_to_json(&result)?))
                }
            })
            .map_err(error)?;
            match pending {
                Ok(value) => Ok(value),
                Err(future) => {
                    let result = future.await.map_err(error)?;
                    Python::attach(|py| py_to_json(result.bind(py))).map_err(error)
                }
            }
        }
    }))
}

// ---- constructors --------------------------------------------------------------------

/// Creates a component from the arguments of its constructor.
fn build<T>(kind: ComponentType, args: Vec<(&str, Option<Bound<'_, PyAny>>)>) -> PyResult<T>
where
    T: serde::de::DeserializeOwned + Into<Component> + TryFrom<Component, Error = Component>,
{
    let mut map = Map::new();
    map.insert("type".into(), kind.value().into());
    let mut builders = Builders::new();
    for (name, value) in args {
        let Some(value) = value.filter(|v| !v.is_none()) else {
            continue;
        };
        collect_builders(&value, &mut builders)?;
        let json = match name {
            "emoji" if value.is_instance_of::<PyString>() => {
                serde_json::to_value(PartialEmoji::from(value.cast::<PyString>()?.to_str()?))
                    .unwrap_or_default()
            }
            "media" | "file" if value.is_instance_of::<PyString>() => {
                serde_json::json!({ "url": value.extract::<String>()? })
            }
            "sku_id" => {
                serde_json::to_value(value.extract::<crate::internal::models::Snowflake>()?)
                    .unwrap_or_default()
            }
            "items" if value.is_instance_of::<PyList>() || value.is_instance_of::<PyTuple>() => {
                value
                    .try_iter()?
                    .map(|item| {
                        let item = item?;
                        match item.cast::<PyString>() {
                            Ok(url) if kind == ComponentType::MediaGallery => {
                                Ok(serde_json::json!({ "media": { "url": url.to_str()? } }))
                            }
                            _ => {
                                let mut json = py_to_json(&item)?;
                                // Nested component lists (collapsible items) may hold strings.
                                if let (Value::Object(map), Ok(dict)) =
                                    (&mut json, item.cast::<PyDict>())
                                    && let Some(components) = dict.get_item("components")?
                                {
                                    map.insert(
                                        "components".into(),
                                        components_json("components", &components)?,
                                    );
                                }
                                Ok(json)
                            }
                        }
                    })
                    .collect::<PyResult<Vec<_>>>()
                    .map(Value::Array)?
            }
            other => components_json(other, &value)?,
        };
        map.insert(name.into(), json);
    }
    let value: T = serde_json::from_value(Value::Object(map))
        .map_err(|e| PyValueError::new_err(format!("invalid {kind:?} arguments: {e}")))?;
    let mut component: Component = value.into();
    reattach(&mut component, &builders);
    T::try_from(component).map_err(|_| PyValueError::new_err("component type mismatch"))
}

/// Declares the Python constructors of components, along with their type stubs.
macro_rules! constructors {
    (@stub $name:ident [$($pos:ident : $pos_ty:literal),*] [$($kw:ident : $kw_ty:literal),*] $($extra:literal)?) => {
        stubs! {
            stringify!($name) => concat!(
                "    def __init__(self",
                $(", ", stringify!($pos), ": ", $pos_ty,)*
                ", *",
                $(", ", stringify!($kw), ": ", $kw_ty, " | None = None",)*
                $(", ", $extra,)?
                ") -> None: ...\n"
            )
        }
    };
    ($(
        $(#[$($doc:tt)*])*
        $name:ident = $kind:ident $([$interactive:ident])? ( $($pos:ident : $pos_ty:literal),* ; $($kw:ident : $kw_ty:literal),* $(,)? );
    )*) => {$(
        init_doc!($name $(#[$($doc)*])*);
        constructors!(@one [$(#[$($doc)*])*] $name = $kind $([$interactive])? [$($pos : $pos_ty),*] [$($kw : $kw_ty),*]);
    )*};
    (@one [$(#[$($doc:tt)*])*] $name:ident = $kind:ident [interactive] [$($pos:ident : $pos_ty:literal),*] [$($kw:ident : $kw_ty:literal),*]) => {
        #[pymethods]
        impl $name {
            $(#[$($doc)*])*
            #[new]
            #[pyo3(signature = ($($pos,)* *, $($kw = None,)* cache_data = None))]
            #[allow(clippy::too_many_arguments)]
            fn py_new<'py>(
                $($pos: Bound<'py, PyAny>,)*
                $($kw: Option<Bound<'py, PyAny>>,)*
                cache_data: Option<Bound<'py, PyAny>>,
            ) -> PyResult<Self> {
                let mut component: Self = build(
                    ComponentType::$kind,
                    vec![$((stringify!($pos), Some($pos)),)* $((stringify!($kw), $kw),)*],
                )?;
                if let Some(builder) = cache_data.filter(|v| !v.is_none()) {
                    component.cache_data = Some(self::cache_data(builder)?);
                }
                Ok(component)
            }
        }
        constructors!(@stub $name [$($pos : $pos_ty),*] [$($kw : $kw_ty),*] "cache_data: CacheDataBuilder | None = None");
    };
    (@one [$(#[$($doc:tt)*])*] $name:ident = $kind:ident [$($pos:ident : $pos_ty:literal),*] [$($kw:ident : $kw_ty:literal),*]) => {
        #[pymethods]
        impl $name {
            $(#[$($doc)*])*
            #[new]
            #[pyo3(signature = ($($pos,)* *, $($kw = None,)*))]
            #[allow(clippy::too_many_arguments)]
            fn py_new<'py>($($pos: Bound<'py, PyAny>,)* $($kw: Option<Bound<'py, PyAny>>,)*) -> PyResult<Self> {
                build(ComponentType::$kind, vec![$((stringify!($pos), Some($pos)),)* $((stringify!($kw), $kw),)*])
            }
        }
        constructors!(@stub $name [$($pos : $pos_ty),*] [$($kw : $kw_ty),*]);
    };
}

constructors! {
    /// Creates an action row.
    ///
    /// Parameters
    /// -----------
    /// components: Sequence[:class:`ComponentLike`]
    ///     The components in the row.
    /// id: :class:`int` | :data:`None`
    ///     The action row's ID.
    ActionRow = ActionRow(components: "Sequence[ComponentLike]"; id: "int");
    /// Creates a button.
    ///
    /// Only buttons that are not links or premium buttons can have a custom ID.
    ///
    /// Parameters
    /// -----------
    /// style: :class:`ButtonStyle` | :class:`int` | :data:`None`
    ///     The button's style.
    /// label: :class:`str` | :data:`None`
    ///     The text shown on the button, up to 80 characters.
    /// emoji: :class:`EmojiLike` | :data:`None`
    ///     The emoji shown on the button.
    /// custom_id: :class:`str` | :data:`None`
    ///     The custom ID of the button, between 1 and 100 characters. This is required
    ///     unless the style is link or premium.
    /// url: :class:`str` | :data:`None`
    ///     The URL to open. This is only used by link buttons.
    /// sku_id: :class:`SnowflakeLike` | :data:`None`
    ///     The ID of the SKU to purchase. This is only used by premium buttons.
    /// disabled: :class:`bool` | :data:`None`
    ///     Whether the button is disabled.
    /// id: :class:`int` | :data:`None`
    ///     The button's ID.
    /// cache_data: :class:`CacheDataBuilder` | :data:`None`
    ///     The data to cache for the component when its message is sent, or a function that
    ///     returns it. The function can be a coroutine function. The data can be read with
    ///     :meth:`get_cached_data`.
    Button = Button [interactive](; style: "ButtonStyle | int", label: "str", emoji: "EmojiLike", custom_id: "str", url: "str", sku_id: "SnowflakeLike", disabled: "bool", id: "int");
    /// Creates a select menu.
    ///
    /// Parameters
    /// -----------
    /// custom_id: :class:`str`
    ///     The custom ID of the select menu, between 1 and 100 characters.
    /// options: Sequence[:class:`SelectOption` | Mapping[:class:`str`, Any]]
    ///     The options to choose from, up to 25.
    /// placeholder: :class:`str` | :data:`None`
    ///     The text shown when nothing is selected.
    /// min_values: :class:`int` | :data:`None`
    ///     The minimum number of options that must be selected.
    /// max_values: :class:`int` | :data:`None`
    ///     The maximum number of options that can be selected.
    /// required: :class:`bool` | :data:`None`
    ///     Whether a selection is required in a modal. Defaults to true.
    /// disabled: :class:`bool` | :data:`None`
    ///     Whether the select menu is disabled. This is not supported in modals.
    /// id: :class:`int` | :data:`None`
    ///     The select menu's ID.
    /// cache_data: :class:`CacheDataBuilder` | :data:`None`
    ///     The data to cache for the component when its message is sent, or a function that
    ///     returns it. The function can be a coroutine function. The data can be read with
    ///     :meth:`get_cached_data`.
    StringSelect = StringSelect [interactive](custom_id: "str", options: "Sequence[SelectOption | Mapping[str, Any]]"; placeholder: "str", min_values: "int", max_values: "int", required: "bool", disabled: "bool", id: "int");
    /// Creates a select menu.
    ///
    /// Parameters
    /// -----------
    /// custom_id: :class:`str`
    ///     The custom ID of the select menu, between 1 and 100 characters.
    /// placeholder: :class:`str` | :data:`None`
    ///     The text shown when nothing is selected.
    /// default_values: Sequence[:class:`SelectDefaultValue` | Mapping[:class:`str`, Any]] | :data:`None`
    ///     The values that are selected by default.
    /// min_values: :class:`int` | :data:`None`
    ///     The minimum number of values that must be selected.
    /// max_values: :class:`int` | :data:`None`
    ///     The maximum number of values that can be selected.
    /// required: :class:`bool` | :data:`None`
    ///     Whether a selection is required in a modal. Defaults to true.
    /// disabled: :class:`bool` | :data:`None`
    ///     Whether the select menu is disabled. This is not supported in modals.
    /// id: :class:`int` | :data:`None`
    ///     :class:`int`: The object's ID.
    /// cache_data: :class:`CacheDataBuilder` | :data:`None`
    ///     The data to cache for the component when its message is sent, or a function that
    ///     returns it. The function can be a coroutine function. The data can be read with
    ///     :meth:`get_cached_data`.
    UserSelect = UserSelect [interactive](custom_id: "str"; placeholder: "str", default_values: "Sequence[SelectDefaultValue | Mapping[str, Any]]", min_values: "int", max_values: "int", required: "bool", disabled: "bool", id: "int");
    /// Creates a select menu.
    ///
    /// Parameters
    /// -----------
    /// custom_id: :class:`str`
    ///     The custom ID of the select menu, between 1 and 100 characters.
    /// placeholder: :class:`str` | :data:`None`
    ///     The text shown when nothing is selected.
    /// default_values: Sequence[:class:`SelectDefaultValue` | Mapping[:class:`str`, Any]] | :data:`None`
    ///     The values that are selected by default.
    /// min_values: :class:`int` | :data:`None`
    ///     The minimum number of values that must be selected.
    /// max_values: :class:`int` | :data:`None`
    ///     The maximum number of values that can be selected.
    /// required: :class:`bool` | :data:`None`
    ///     Whether a selection is required in a modal. Defaults to true.
    /// disabled: :class:`bool` | :data:`None`
    ///     Whether the select menu is disabled. This is not supported in modals.
    /// id: :class:`int` | :data:`None`
    ///     :class:`int`: The object's ID.
    /// cache_data: :class:`CacheDataBuilder` | :data:`None`
    ///     The data to cache for the component when its message is sent, or a function that
    ///     returns it. The function can be a coroutine function. The data can be read with
    ///     :meth:`get_cached_data`.
    RoleSelect = RoleSelect [interactive](custom_id: "str"; placeholder: "str", default_values: "Sequence[SelectDefaultValue | Mapping[str, Any]]", min_values: "int", max_values: "int", required: "bool", disabled: "bool", id: "int");
    /// Creates a select menu.
    ///
    /// Parameters
    /// -----------
    /// custom_id: :class:`str`
    ///     The custom ID of the select menu, between 1 and 100 characters.
    /// placeholder: :class:`str` | :data:`None`
    ///     The text shown when nothing is selected.
    /// default_values: Sequence[:class:`SelectDefaultValue` | Mapping[:class:`str`, Any]] | :data:`None`
    ///     The values that are selected by default.
    /// min_values: :class:`int` | :data:`None`
    ///     The minimum number of values that must be selected.
    /// max_values: :class:`int` | :data:`None`
    ///     The maximum number of values that can be selected.
    /// required: :class:`bool` | :data:`None`
    ///     Whether a selection is required in a modal. Defaults to true.
    /// disabled: :class:`bool` | :data:`None`
    ///     Whether the select menu is disabled. This is not supported in modals.
    /// id: :class:`int` | :data:`None`
    ///     :class:`int`: The object's ID.
    /// cache_data: :class:`CacheDataBuilder` | :data:`None`
    ///     The data to cache for the component when its message is sent, or a function that
    ///     returns it. The function can be a coroutine function. The data can be read with
    ///     :meth:`get_cached_data`.
    MentionableSelect = MentionableSelect [interactive](custom_id: "str"; placeholder: "str", default_values: "Sequence[SelectDefaultValue | Mapping[str, Any]]", min_values: "int", max_values: "int", required: "bool", disabled: "bool", id: "int");
    /// Creates a select menu.
    ///
    /// Parameters
    /// -----------
    /// custom_id: :class:`str`
    ///     The custom ID of the select menu, between 1 and 100 characters.
    /// channel_types: Sequence[:class:`ChannelType` | :class:`int`] | :data:`None`
    ///     The types of channels that can be selected. Every type is available if this is
    ///     empty.
    /// placeholder: :class:`str` | :data:`None`
    ///     The text shown when nothing is selected.
    /// default_values: Sequence[:class:`SelectDefaultValue` | Mapping[:class:`str`, Any]] | :data:`None`
    ///     The values that are selected by default.
    /// min_values: :class:`int` | :data:`None`
    ///     The minimum number of values that must be selected.
    /// max_values: :class:`int` | :data:`None`
    ///     The maximum number of values that can be selected.
    /// required: :class:`bool` | :data:`None`
    ///     Whether a selection is required in a modal. Defaults to true.
    /// disabled: :class:`bool` | :data:`None`
    ///     Whether the select menu is disabled. This is not supported in modals.
    /// id: :class:`int` | :data:`None`
    ///     :class:`int`: The object's ID.
    /// cache_data: :class:`CacheDataBuilder` | :data:`None`
    ///     The data to cache for the component when its message is sent, or a function that
    ///     returns it. The function can be a coroutine function. The data can be read with
    ///     :meth:`get_cached_data`.
    ChannelSelect = ChannelSelect [interactive](custom_id: "str"; channel_types: "Sequence[ChannelType | int]", placeholder: "str", default_values: "Sequence[SelectDefaultValue | Mapping[str, Any]]", min_values: "int", max_values: "int", required: "bool", disabled: "bool", id: "int");
    /// Creates an action of an overflow menu.
    ///
    /// Parameters
    /// -----------
    /// label: :class:`str`
    ///     The text shown for the action, between 1 and 80 characters.
    /// custom_id: :class:`str` | :data:`None`
    ///     The custom ID of the action, between 1 and 100 characters. This is required
    ///     unless the style is link.
    /// style: :class:`MenuActionItemStyle` | :class:`int` | :data:`None`
    ///     The action's style.
    /// description: :class:`str` | :data:`None`
    ///     The action's description.
    /// url: :class:`str` | :data:`None`
    ///     The URL to open. This is only used by link actions.
    /// emoji: :class:`EmojiLike` | :data:`None`
    ///     The emoji shown with the action.
    /// disabled: :class:`bool` | :data:`None`
    ///     Whether the action is disabled.
    /// id: :class:`int` | :data:`None`
    ///     The menu action item's ID.
    /// cache_data: :class:`CacheDataBuilder` | :data:`None`
    ///     The data to cache for the component when its message is sent, or a function that
    ///     returns it. The function can be a coroutine function. The data can be read with
    ///     :meth:`get_cached_data`.
    MenuActionItem = MenuActionItem [interactive](label: "str"; custom_id: "str", style: "MenuActionItemStyle | int", description: "str", url: "str", emoji: "EmojiLike", disabled: "bool", id: "int");
    /// Creates a text input.
    ///
    /// Parameters
    /// -----------
    /// custom_id: :class:`str`
    ///     The custom ID of the text input, between 1 and 100 characters.
    /// style: :class:`TextInputStyle` | :class:`int` | :data:`None`
    ///     Whether the input has a single line or multiple lines.
    /// min_length: :class:`int` | :data:`None`
    ///     The minimum length of the text.
    /// max_length: :class:`int` | :data:`None`
    ///     The maximum length of the text.
    /// required: :class:`bool` | :data:`None`
    ///     Whether the input must be filled in.
    /// value: :class:`str` | :data:`None`
    ///     The text the input is filled with beforehand.
    /// placeholder: :class:`str` | :data:`None`
    ///     The text shown when the input is empty.
    /// id: :class:`int` | :data:`None`
    ///     The text input's ID.
    TextInput = TextInput(custom_id: "str"; style: "TextInputStyle | int", min_length: "int", max_length: "int", required: "bool", value: "str", placeholder: "str", id: "int");
    /// Creates a section.
    ///
    /// Parameters
    /// -----------
    /// components: Sequence[:class:`MessageComponentLike`]
    ///     The text displays in the section.
    /// accessory: :class:`MessageComponentLike`
    ///     The button, thumbnail or overflow menu shown next to the text.
    /// id: :class:`int` | :data:`None`
    ///     The section's ID.
    Section = Section(components: "Sequence[MessageComponentLike]", accessory: "MessageComponentLike"; id: "int");
    /// Creates a text display.
    ///
    /// Parameters
    /// -----------
    /// content: :class:`str`
    ///     The markdown text.
    /// id: :class:`int` | :data:`None`
    ///     The text display's ID.
    TextDisplay = TextDisplay(content: "str"; id: "int");
    /// Creates a thumbnail.
    ///
    /// Parameters
    /// -----------
    /// media: :class:`UnfurledMediaItem` | :class:`str` | Mapping[:class:`str`, Any]
    ///     The media to display.
    /// description: :class:`str` | :data:`None`
    ///     The alternative text of the media, up to 1024 characters.
    /// spoiler: :class:`bool` | :data:`None`
    ///     Whether the media is hidden behind a spoiler.
    /// size: :class:`ThumbnailSize` | :class:`int` | :data:`None`
    ///     The size at which the thumbnail is displayed.
    /// id: :class:`int` | :data:`None`
    ///     The thumbnail's ID.
    Thumbnail = Thumbnail(media: "UnfurledMediaItem | str | Mapping[str, Any]"; description: "str", spoiler: "bool", size: "ThumbnailSize | int", id: "int");
    /// Creates a media gallery.
    ///
    /// Parameters
    /// -----------
    /// items: Sequence[:class:`MediaGalleryItem` | :class:`str` | Mapping[:class:`str`, Any]]
    ///     The items in the gallery.
    /// id: :class:`int` | :data:`None`
    ///     The media gallery's ID.
    MediaGallery = MediaGallery(items: "Sequence[MediaGalleryItem | str | Mapping[str, Any]]"; id: "int");
    /// Creates a file component.
    ///
    /// Parameters
    /// -----------
    /// file: :class:`UnfurledMediaItem` | :class:`str` | Mapping[:class:`str`, Any]
    ///     The file to display. Only ``attachment://<filename>`` URLs are supported.
    /// spoiler: :class:`bool` | :data:`None`
    ///     Whether the file is hidden behind a spoiler.
    /// id: :class:`int` | :data:`None`
    ///     The file component's ID.
    FileComponent = File(file: "UnfurledMediaItem | str | Mapping[str, Any]"; spoiler: "bool", id: "int");
    /// Creates a separator.
    ///
    /// Parameters
    /// -----------
    /// divider: :class:`bool` | :data:`None`
    ///     Whether a divider is displayed. Defaults to true.
    /// spacing: :class:`SeparatorSpacing` | :class:`int` | :data:`None`
    ///     The amount of space the separator adds.
    /// id: :class:`int` | :data:`None`
    ///     The separator's ID.
    Separator = Separator(; divider: "bool", spacing: "SeparatorSpacing | int", id: "int");
    /// Creates a container.
    ///
    /// Parameters
    /// -----------
    /// components: Sequence[:class:`MessageComponentLike`]
    ///     The components in the container.
    /// accent_color: :class:`int` | :data:`None`
    ///     The colour of the container's accent bar as an RGB integer.
    /// spoiler: :class:`bool` | :data:`None`
    ///     Whether the container is hidden behind a spoiler.
    /// id: :class:`int` | :data:`None`
    ///     The container's ID.
    Container = Container(components: "Sequence[MessageComponentLike]"; accent_color: "int", spoiler: "bool", id: "int");
    /// Creates a label.
    ///
    /// Parameters
    /// -----------
    /// label: :class:`str`
    ///     The label's text, up to 45 characters.
    /// component: :class:`ModalComponentLike`
    ///     The labelled component.
    /// description: :class:`str` | :data:`None`
    ///     The label's description.
    /// id: :class:`int` | :data:`None`
    ///     The label's ID.
    Label = Label(label: "str", component: "ModalComponentLike"; description: "str", id: "int");
    /// Creates a file upload.
    ///
    /// Parameters
    /// -----------
    /// custom_id: :class:`str`
    ///     The custom ID of the file upload, between 1 and 100 characters.
    /// min_values: :class:`int` | :data:`None`
    ///     The minimum number of files that must be uploaded.
    /// max_values: :class:`int` | :data:`None`
    ///     The maximum number of files that can be uploaded.
    /// required: :class:`bool` | :data:`None`
    ///     Whether a file must be uploaded.
    /// file_types: Sequence[:class:`str`] | :data:`None`
    ///     The accepted file types. These can be ``image``, ``video``, ``audio`` or file
    ///     extensions that start with a dot.
    /// id: :class:`int` | :data:`None`
    ///     The file upload's ID.
    FileUpload = FileUpload(custom_id: "str"; min_values: "int", max_values: "int", required: "bool", file_types: "Sequence[str]", id: "int");
    /// Creates a radio group.
    ///
    /// Parameters
    /// -----------
    /// custom_id: :class:`str`
    ///     The custom ID of the radio group, between 1 and 100 characters.
    /// options: Sequence[:class:`ChoiceOption` | Mapping[:class:`str`, Any]]
    ///     The options to choose from.
    /// required: :class:`bool` | :data:`None`
    ///     Whether an option must be selected.
    /// id: :class:`int` | :data:`None`
    ///     The radio group's ID.
    RadioGroup = RadioGroup(custom_id: "str", options: "Sequence[ChoiceOption | Mapping[str, Any]]"; required: "bool", id: "int");
    /// Creates a checkbox group.
    ///
    /// Parameters
    /// -----------
    /// custom_id: :class:`str`
    ///     The custom ID of the checkbox group, between 1 and 100 characters.
    /// options: Sequence[:class:`ChoiceOption` | Mapping[:class:`str`, Any]]
    ///     The options to choose from.
    /// min_values: :class:`int` | :data:`None`
    ///     The minimum number of options that must be selected.
    /// max_values: :class:`int` | :data:`None`
    ///     The maximum number of options that can be selected.
    /// required: :class:`bool` | :data:`None`
    ///     Whether an option must be selected.
    /// id: :class:`int` | :data:`None`
    ///     The checkbox group's ID.
    CheckboxGroup = CheckboxGroup(custom_id: "str", options: "Sequence[ChoiceOption | Mapping[str, Any]]"; min_values: "int", max_values: "int", required: "bool", id: "int");
    /// Creates a checkbox.
    ///
    /// Parameters
    /// -----------
    /// custom_id: :class:`str`
    ///     The custom ID of the checkbox, between 1 and 100 characters.
    /// default: :class:`bool` | :data:`None`
    ///     Whether the checkbox is checked by default.
    /// id: :class:`int` | :data:`None`
    ///     The checkbox's ID.
    Checkbox = Checkbox(custom_id: "str"; default: "bool", id: "int");
    /// Creates a collapsible.
    ///
    /// Parameters
    /// -----------
    /// items: Sequence[:class:`CollapsibleItem` | Mapping[:class:`str`, Any]]
    ///     The items of the component.
    /// id: :class:`int` | :data:`None`
    ///     The collapsible's ID.
    Collapsible = Collapsible(items: "Sequence[CollapsibleItem | Mapping[str, Any]]"; id: "int");
    /// Creates an overflow menu.
    ///
    /// Parameters
    /// -----------
    /// groups: Sequence[:class:`OverflowMenuGroup` | Mapping[:class:`str`, Any]]
    ///     The groups of actions in the menu, up to eight.
    /// id: :class:`int` | :data:`None`
    ///     The overflow menu's ID.
    OverflowMenu = OverflowMenu(groups: "Sequence[OverflowMenuGroup | Mapping[str, Any]]"; id: "int");
    /// Creates a color picker.
    ///
    /// Parameters
    /// -----------
    /// custom_id: :class:`str`
    ///     The custom ID of the colour picker, between 1 and 100 characters.
    /// required: :class:`bool` | :data:`None`
    ///     Whether a colour must be chosen.
    /// default: :class:`int` | :data:`None`
    ///     The colour selected by default, as an RGB integer.
    /// id: :class:`int` | :data:`None`
    ///     The colour picker's ID.
    ColorPicker = ColorPicker(custom_id: "str"; required: "bool", default: "int", id: "int");
}

/// Declares the Python constructors of objects used inside components.
macro_rules! part_constructors {
    ($($(#[$($doc:tt)*])* $name:ident ( $($pos:ident : $pos_ty:literal),* ; $($kw:ident : $kw_ty:literal),* $(,)? );)*) => {$(
        init_doc!($name $(#[$($doc)*])*);
        #[pymethods]
        impl $name {
            $(#[$($doc)*])*
            #[new]
            #[pyo3(signature = ($($pos,)* *, $($kw = None,)*))]
            fn py_new<'py>($($pos: Bound<'py, PyAny>,)* $($kw: Option<Bound<'py, PyAny>>,)*) -> PyResult<Self> {
                let mut map = Map::new();
                let mut builders = Builders::new();
                for (name, value) in [$((stringify!($pos), Some($pos)),)* $((stringify!($kw), $kw),)*] {
                    let Some(value) = value.filter(|v| !v.is_none()) else { continue };
                    collect_builders(&value, &mut builders)?;
                    let json = match name {
                        "emoji" if value.is_instance_of::<PyString>() => {
                            serde_json::to_value(PartialEmoji::from(value.cast::<PyString>()?.to_str()?)).unwrap_or_default()
                        }
                        "media" if value.is_instance_of::<PyString>() => serde_json::json!({ "url": value.extract::<String>()? }),
                        "id" => serde_json::to_value(value.extract::<crate::internal::models::Snowflake>()?).unwrap_or_default(),
                        other => components_json(other, &value)?,
                    };
                    map.insert(name.into(), json);
                }
                let mut part: Self = serde_json::from_value(Value::Object(map)).map_err(|e| PyValueError::new_err(e.to_string()))?;
                part_reattach(&mut part, &builders);
                Ok(part)
            }
        }
        constructors!(@stub $name [$($pos : $pos_ty),*] [$($kw : $kw_ty),*]);
    )*};
}

part_constructors! {
    /// Creates a select option.
    ///
    /// Parameters
    /// -----------
    /// label: :class:`str`
    ///     The text shown for the option, up to 100 characters.
    /// value: :class:`str`
    ///     The value sent when the option is selected, up to 100 characters.
    /// description: :class:`str` | :data:`None`
    ///     The description of the option.
    /// emoji: :class:`EmojiLike` | :data:`None`
    ///     The emoji shown with the option.
    /// default: :class:`bool` | :data:`None`
    ///     Whether the option is selected by default.
    SelectOption(label: "str", value: "str"; description: "str", emoji: "EmojiLike", default: "bool");
    /// Creates an option.
    ///
    /// Parameters
    /// -----------
    /// label: :class:`str`
    ///     The text shown for the option.
    /// value: :class:`str`
    ///     The value sent when the option is selected.
    /// description: :class:`str` | :data:`None`
    ///     The description of the option.
    /// default: :class:`bool` | :data:`None`
    ///     Whether the option is selected by default.
    ChoiceOption(label: "str", value: "str"; description: "str", default: "bool");
    /// Creates a media gallery item.
    ///
    /// Parameters
    /// -----------
    /// media: :class:`UnfurledMediaItem` | :class:`str` | Mapping[:class:`str`, Any]
    ///     The media to display.
    /// description: :class:`str` | :data:`None`
    ///     The alternative text of the media, up to 1024 characters.
    /// spoiler: :class:`bool` | :data:`None`
    ///     Whether the media is hidden behind a spoiler.
    MediaGalleryItem(media: "UnfurledMediaItem | str | Mapping[str, Any]"; description: "str", spoiler: "bool");
    /// Creates an item of a collapsible.
    ///
    /// Parameters
    /// -----------
    /// label: :class:`str`
    ///     The label of the item, between 1 and 100 characters.
    /// components: Sequence[:class:`MessageComponentLike`]
    ///     The components shown when the item is expanded. These can be action rows,
    ///     sections, text displays, media galleries, files and separators.
    /// description: :class:`str` | :data:`None`
    ///     The description of the item.
    /// expanded: :class:`bool` | :data:`None`
    ///     Whether the item is expanded when the message is first displayed. Defaults to
    ///     false.
    CollapsibleItem(label: "str", components: "Sequence[MessageComponentLike]"; description: "str", expanded: "bool");
    /// Creates a group of an overflow menu.
    ///
    /// Parameters
    /// -----------
    /// components: Sequence[:class:`MenuActionItem` | Mapping[:class:`str`, Any]]
    ///     The actions in the group.
    /// label: :class:`str` | :data:`None`
    ///     The header shown above the group, between 1 and 80 characters.
    OverflowMenuGroup(components: "Sequence[MenuActionItem | Mapping[str, Any]]"; label: "str");
    /// Creates an emoji.
    ///
    /// Parameters
    /// -----------
    /// name: :class:`str` | :data:`None`
    ///     The emoji's name, or the Unicode character itself.
    /// id: :class:`SnowflakeLike` | :data:`None`
    ///     The emoji's ID. This is not set for Unicode emojis.
    /// animated: :class:`bool` | :data:`None`
    ///     Whether the emoji is animated.
    PartialEmoji(; name: "str", id: "SnowflakeLike", animated: "bool");
}

#[pymethods]
impl SelectDefaultValue {
    /// Creates a default value.
    ///
    /// Parameters
    /// -----------
    /// id: :class:`SnowflakeLike`
    ///     The ID of the user, role or channel.
    /// kind: :class:`SelectDefaultValueType` | :class:`str`
    ///     The type of entity the ID refers to.
    #[new]
    fn py_new(id: crate::internal::models::Snowflake, kind: &str) -> Self {
        Self {
            id,
            kind: SelectDefaultValueType::from(kind),
        }
    }
}

#[pymethods]
impl UnfurledMediaItem {
    /// Creates a media item.
    ///
    /// Parameters
    /// -----------
    /// url: :class:`str`
    ///     The URL of the media. Uploaded files use the format ``attachment://filename``.
    #[new]
    fn py_new(url: String) -> Self {
        Self::new(url)
    }
}

init_doc! {
    SelectDefaultValue
    /// Creates a default value.
    ///
    /// Parameters
    /// -----------
    /// id: :class:`SnowflakeLike`
    ///     The ID of the user, role or channel.
    /// kind: :class:`SelectDefaultValueType` | :class:`str`
    ///     The type of entity the ID refers to.
}

init_doc! {
    UnfurledMediaItem
    /// Creates a media item.
    ///
    /// Parameters
    /// -----------
    /// url: :class:`str`
    ///     The URL of the media. Uploaded files use the format ``attachment://filename``.
}

init_doc! {
    ComponentEmbed
    /// Creates a component embed.
    ///
    /// Parameters
    /// -----------
    /// component: :class:`Container`
    ///     The container that is displayed as the embed.
}

stubs! {
    "SelectDefaultValue" => "    def __init__(self, id: SnowflakeLike, kind: SelectDefaultValueType | str) -> None: ...\n",
    "UnfurledMediaItem" => "    def __init__(self, url: str) -> None: ...\n",
}

/// Implemented by objects used inside components, which can contain components themselves.
trait PartReattach {
    /// Returns the components inside the value, if it can contain any.
    fn components_mut(&mut self) -> Option<&mut Vec<Component>> {
        None
    }
}

/// Restores the ``cache_data`` functions of the components inside an object.
fn part_reattach<T: PartReattach>(part: &mut T, builders: &Builders) {
    if let Some(components) = part.components_mut() {
        for component in components {
            reattach(component, builders);
        }
    }
}

impl PartReattach for CollapsibleItem {
    /// Returns the components inside the value, if it can contain any.
    fn components_mut(&mut self) -> Option<&mut Vec<Component>> {
        Some(&mut self.components)
    }
}
impl PartReattach for OverflowMenuGroup {
    /// Returns the components inside the value, if it can contain any.
    fn components_mut(&mut self) -> Option<&mut Vec<Component>> {
        Some(&mut self.components)
    }
}
impl PartReattach for SelectOption {}
impl PartReattach for ChoiceOption {}
impl PartReattach for MediaGalleryItem {}
impl PartReattach for PartialEmoji {}

// ---- cached data ---------------------------------------------------------------------

/// Returns the data that was cached for a component. Both synchronous and asynchronous caches are
/// supported.
fn get_cached_data<'py>(
    py: Python<'py>,
    component: &dyn Interactive,
    http: Option<&crate::internal::http::Http>,
) -> PyResult<Bound<'py, PyAny>> {
    let (Some(custom_id), Some(message_id), Some(cache)) = (
        component.custom_id(),
        component.message_id(),
        http.and_then(crate::internal::http::Http::cache),
    ) else {
        return awaitable(py, async { Ok(None::<Value>) });
    };
    let custom_id = custom_id.to_owned();
    pyo3_async_runtimes::tokio::future_into_py(py, async move {
        let any: &dyn std::any::Any = &*cache;
        if let Some(python) = any.downcast_ref::<PyCache>() {
            let value = python.get_component_data(&custom_id, message_id).await;
            return Ok(value.unwrap_or_else(|| Python::attach(|py| py.None())));
        }
        let value = cache.component_data(&custom_id, message_id).await;
        Python::attach(|py| Ok(value.to_py(py)?.unbind()))
    })
}

/// Declares the Python methods shared by interactive components.
macro_rules! interactive_methods {
    ($($ty:ident),*) => {$(
        #[pymethods]
        impl $ty {
            /// |coro|
            ///
            /// Returns the data that was cached for the component when its message was sent.
            ///
            /// Returns
            /// --------
            /// Any
            ///     The cached data, or :data:`None` if there is none.
            #[pyo3(name = "get_cached_data")]
            fn py_get_cached_data<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
                get_cached_data(py, self, self.http.as_ref())
            }

            /// :class:`int` | :data:`None`: The ID of the message the component is attached to.
            #[getter(message_id)]
            fn py_message_id(&self) -> Option<u64> {
                self.message_id.map(|id| id.0)
            }
        }

        stubs! {
            stringify!($ty) => "    async def get_cached_data(self) -> Any: ...\n    @property\n    def message_id(self) -> int | None: ...\n"
        }
    )*};
}

interactive_methods!(
    Button,
    StringSelect,
    UserSelect,
    RoleSelect,
    MentionableSelect,
    ChannelSelect,
    MenuActionItem
);

/// Declares the Python ``children`` property of layout components.
macro_rules! children_methods {
    ($($model:ident),* $(,)?) => {$(
        #[pymethods]
        impl $model {
            /// list[:class:`Component` | dict[:class:`str`, Any]]: The components that are
            /// directly inside the component.
            #[getter(children)]
            fn py_children<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
                let children = self.children().into_iter().map(|child| child.to_py(py)).collect::<PyResult<Vec<_>>>()?;
                Ok(PyList::new(py, children)?.into_any())
            }
        }

        stubs! {
            stringify!($model) => "    @property\n    def children(self) -> list[Component | dict[str, Any]]: ...\n"
        }
    )*};
}

children_methods!(
    ActionRow,
    Section,
    Container,
    Collapsible,
    OverflowMenu,
    Label,
    CollapsibleItem,
    OverflowMenuGroup
);

#[pymethods]
impl ComponentEmbed {
    /// Creates a component embed.
    ///
    /// Parameters
    /// -----------
    /// component: :class:`Container`
    ///     The container that is displayed as the embed.
    #[new]
    fn py_new(component: Container) -> Self {
        Self::new(component)
    }

    /// Checks whether Discord would accept the embed.
    ///
    /// Raises
    /// -------
    /// ValueError
    ///     The embed is not valid.
    #[pyo3(name = "validate")]
    fn py_validate(&self) -> PyResult<()> {
        self.validate().map_err(|e| PyValueError::new_err(e.0))
    }

    /// Converts the embed to JSON.
    ///
    /// Returns
    /// --------
    /// :class:`str`
    ///     The JSON of the embed.
    #[pyo3(name = "to_json")]
    fn py_to_json(&self) -> String {
        self.to_json()
    }

    /// Converts the embed to a ``<script>`` element that can be placed in the ``<head>`` of a
    /// web page.
    ///
    /// Raises
    /// -------
    /// ValueError
    ///     The embed is not valid.
    ///
    /// Returns
    /// --------
    /// :class:`str`
    ///     The HTML of the element.
    #[pyo3(name = "to_script_tag")]
    fn py_to_script_tag(&self) -> PyResult<String> {
        self.to_script_tag().map_err(|e| PyValueError::new_err(e.0))
    }
}

stubs! {
    "" => r#"
type CacheDataBuilder = Callable[[], Any] | Callable[[], Awaitable[Any]] | Any
"""The data to cache for a component, or a function that returns it. The function can be a coroutine function."""

"#,
    "ComponentEmbed" => "    def __init__(self, component: Container) -> None: ...\n    def validate(self) -> None: ...\n    def to_json(self) -> str: ...\n    def to_script_tag(self) -> str: ...\n",
}
