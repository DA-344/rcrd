//! The objects a model belongs to, generated from the same list as the Rust methods.
//!
//! See [`parents`](crate::internal::http::entities::parents).

use pyo3::prelude::*;

use crate::internal::gateway::event::*;
use crate::internal::http::entities::parents::parents;
use crate::internal::models::*;
use crate::python::channel::PyChannel;
use crate::python::convert::awaitable;
use crate::python::gateway::cached_now;
use crate::python::stubs::stubs;

macro_rules! implement {
    ($($model:ident: $($kind:ident),+;)*) => {
        $($(implement!(@class $kind $model);)+)*
    };

    // Channels of every type share a class.
    (@class $kind:ident ChannelData) => { implement!(@$kind PyChannel "Channel"); };
    (@class $kind:ident $model:ident) => { implement!(@$kind $model stringify!($model)); };

    (@child $model:ident $class:expr) => {
        implement!(@sync $model $class, "guild", py_guild guild(guild_id) -> Guild,
            "The guild the object belongs to. This is the guild it was fetched from, or else the guild in the cache.");
        implement!(@async $model $class, "get_guild", py_get_guild get_guild -> Guild,
            "Returns the guild the object belongs to. This is the guild it was fetched from, or else the guild in the cache. This does not make a request.");

        #[pymethods]
        impl $model {
            /// Returns the object with another guild, which is then returned by ``guild`` and
            /// ``get_guild``.
            ///
            /// Parameters
            /// -----------
            /// guild: :class:`Guild`
            ///     The guild the object belongs to.
            ///
            /// Returns
            /// --------
            #[doc = concat!(":class:`", implement!(@name $model), "`")]
            ///     The object that belongs to the guild.
            #[pyo3(name = "with_guild")]
            fn py_with_guild<'py>(&self, py: Python<'py>, guild: Guild) -> PyResult<Bound<'py, PyAny>> {
                use crate::python::convert::ToPy;
                implement!(@owned $model self).with_guild(guild.into()).to_py(py)
            }
        }
        stubs! {
            implement!(@name $model) => concat!("    def with_guild(self, guild: Guild) -> ", implement!(@name $model), ": ...\n"),
        }
    };
    (@guild $model:ident $class:expr) => {
        implement!(@sync $model $class, "guild", py_guild guild(guild_id) -> Guild,
            "The guild the object belongs to, if it is cached.");
        implement!(@get_guild $model $class);
    };
    (@get_guild $model:ident $class:expr) => {
        implement!(@async $model $class, "get_guild", py_get_guild get_guild -> Guild,
            "Returns the guild the object belongs to, if it is cached. This does not make a request.");
    };
    (@channel $model:ident $class:expr) => {
        implement!(@sync $model $class, "channel", py_channel channel(channel_id) -> Channel,
            "The channel the object belongs to, if it is cached.");
        implement!(@get_channel $model $class);
    };
    (@get_channel $model:ident $class:expr) => {
        implement!(@async $model $class, "get_channel", py_get_channel get_channel -> Channel,
            "Returns the channel the object belongs to, if it is cached. This does not make a request.");
    };
    (@parent $model:ident $class:expr) => {
        implement!(@sync $model $class, "parent", py_parent parent as channel(parent_id) -> Channel,
            "The category of the channel, or the channel of the thread, if it is cached.");
        implement!(@async $model $class, "get_parent", py_get_parent get_parent -> Channel,
            "Returns the category of the channel, or the channel of the thread, if it is cached. This does not make a request.");
    };
    (@message $model:ident $class:expr) => {
        implement!(@sync $model $class, "message", py_message message(message_id) -> Message,
            "The message the object belongs to, if it is cached.");
        implement!(@async $model $class, "get_message", py_get_message get_message -> Message,
            "Returns the message the object belongs to, if it is cached. This does not make a request.");
    };
    (@user $model:ident $class:expr) => {
        implement!(@sync $model $class, "user", py_user user(user_id) -> User,
            "The user of the object, if it is cached.");
        implement!(@async $model $class, "get_user", py_get_user get_user -> User,
            "Returns the user of the object, if it is cached. This does not make a request.");
    };
    (@member $model:ident $class:expr) => {
        implement!(@sync $model $class, "member", py_member member(guild_id, user_id) -> Member,
            "The member of the guild, if it is cached.");
        implement!(@async $model $class, "get_member", py_get_member get_member -> Member,
            "Returns the member of the guild, if it is cached. This does not make a request.");
    };

    (@name PyChannel) => { "Channel" };
    (@name $model:ident) => { stringify!($model) };
    (@owned PyChannel $value:expr) => { Channel::clone($value) };
    (@owned $model:ident $value:expr) => { $model::clone($value) };

    (@sync $model:ident $class:expr, $name:literal, $py:ident $get:ident($($id:ident),+) -> $ty:ident, $doc:literal) => {
        implement!(@sync $model $class, $name, $py $get as $get($($id),+) -> $ty, $doc);
    };
    (@sync $model:ident $class:expr, $name:literal, $py:ident $get:ident as $find:ident($($id:ident),+) -> $ty:ident, $doc:literal) => {
        #[pymethods]
        impl $model {
            #[doc = concat!(":class:`", stringify!($ty), "` | :data:`None`: ", $doc)]
            ///
            #[doc = concat!("This is :data:`None` if the cache is asynchronous, use :meth:`get_", $name, "` in that case.")]
            #[getter($name)]
            fn $py<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
                use crate::python::convert::ToPy;
                if let Some(value) = self.$get() {
                    return value.to_py(py).map(Some);
                }
                cached_now(py, self.http.as_ref(), stringify!($find), &[$(self.$id.into()),+])
            }
        }
        stubs! {
            $class => concat!("    @property\n    def ", $name, "(self) -> ", stringify!($ty), " | None: ...\n"),
        }
    };
    (@async $model:ident $class:expr, $name:literal, $py:ident $get:ident -> $ty:ident, $doc:literal) => {
        #[pymethods]
        impl $model {
            /// |coro|
            ///
            #[doc = $doc]
            ///
            /// Returns
            /// --------
            #[doc = concat!(":class:`", stringify!($ty), "` | :data:`None`")]
            ///     The object, or :data:`None` if it is not cached.
            #[pyo3(name = $name)]
            fn $py<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
                let object = self.clone();
                awaitable(py, async move { Ok(object.$get().await) })
            }
        }
        stubs! {
            $class => concat!("    async def ", $name, "(self) -> ", stringify!($ty), " | None: ...\n"),
        }
    };
}

parents!(implement);
