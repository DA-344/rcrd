//! Crate-internal macros shared by every model module.
//!
//! * [`api_model!`] (used as `#[apply(api_model)]`) adds a hidden,
//!   non-serialized `http` field to a model, plus `with_client()` / `http()`,
//!   so methods can make requests straight from the object.
//! * [`component_model!`] (used as `#[apply(component_model)]`) is an
//!   `api_model` for interactive components (message ID + cached data).
//! * [`child_model!`] (used as `#[apply(child_model)]`) is an `api_model` that
//!   remembers the guild it was fetched from.
//! * [`attachable!`] (used as `#[apply(attachable)]`) only forwards the client
//!   to nested models, for containers without actions of their own.
//! * [`json_map!`] builds a `serde_json::Map` from `json!` syntax.
//! * [`int_enum!`] declares a C-like enum that (de)serializes as an integer and
//!   keeps unknown values in an `Unknown(_)` variant instead of failing.
//! * [`string_enum!`] does the same for string-valued enums.
//! * [`flags!`] declares a bitflags newtype that (de)serializes either as an
//!   integer (`int`) or as a stringified integer (`string`, used by Discord for
//!   permission bitsets that can exceed 53 bits).
//!
//! Discord regularly adds enum values and flag bits. Falling back to
//! `Unknown`/retained bits means a new value never breaks deserialization of a
//! whole event.

#[allow(unused_macros)]
macro_rules! json_map {
    ($($tt:tt)*) => {
        match serde_json::json!($($tt)*) {
            serde_json::Value::Object(map) => map,
            _ => unreachable!("json_map! must be given an object literal"),
        }
    }
}

// Unrecognised values are kept in an ``Unknown`` variant.
macro_rules! int_enum {
    (
        $(#[$($meta:tt)*])*
        $vis:vis enum $name:ident : $repr:ty {
            $(
                $(#[$($vmeta:tt)*])*
                $variant:ident = $value:literal
            ),* $(,)?
        }
    ) => {
        $(#[$($meta)*])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        $vis enum $name {
            $( $(#[$($vmeta)*])* $variant, )*
            /// A value not known to this version of the library.
            Unknown($repr),
        }

        $crate::enum_hook!(int $(#[$($meta)*])* $name: $repr [$($(#[$($vmeta)*])* $variant = $value),*]);

        impl $name {
            /// Returns the value Discord uses for the variant.
            pub const fn value(self) -> $repr {
                match self {
                    $( Self::$variant => $value, )*
                    Self::Unknown(value) => value,
                }
            }

            /// Returns the variant for a value, or ``Unknown`` if it is not recognised.
            pub const fn from_value(value: $repr) -> Self {
                match value {
                    $( $value => Self::$variant, )*
                    other => Self::Unknown(other),
                }
            }
        }

        impl From<$repr> for $name {
            /// Converts the given value.
            fn from(value: $repr) -> Self { Self::from_value(value) }
        }

        impl From<$name> for $repr {
            /// Converts the given value.
            fn from(value: $name) -> Self { value.value() }
        }

        impl serde::Serialize for $name {
            /// Serializes the value in the format used by Discord.
            fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serde::Serialize::serialize(&self.value(), serializer)
            }
        }

        impl<'de> serde::Deserialize<'de> for $name {
            /// Deserializes the value from the format used by Discord.
            fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                <$repr as serde::Deserialize>::deserialize(deserializer).map(Self::from_value)
            }
        }
    };
}

// Unrecognised values are kept in an ``Unknown`` variant.
macro_rules! string_enum {
    (
        $(#[$($meta:tt)*])*
        $vis:vis enum $name:ident {
            $(
                $(#[$($vmeta:tt)*])*
                $variant:ident = $value:literal
            ),* $(,)?
        }
    ) => {
        $(#[$($meta)*])*
        #[derive(Debug, Clone, PartialEq, Eq, Hash)]
        $vis enum $name {
            $( $(#[$($vmeta)*])* $variant, )*
            /// A value not known to this version of the library.
            Unknown(String),
        }

        $crate::enum_hook!(str $(#[$($meta)*])* $name [$($(#[$($vmeta)*])* $variant = $value),*]);

        impl $name {
            /// Returns the value Discord uses for the variant.
            pub fn as_str(&self) -> &str {
                match self {
                    $( Self::$variant => $value, )*
                    Self::Unknown(value) => value.as_str(),
                }
            }
        }

        impl From<&str> for $name {
            /// Converts the given value.
            fn from(value: &str) -> Self {
                match value {
                    $( $value => Self::$variant, )*
                    other => Self::Unknown(other.to_owned()),
                }
            }
        }

        impl std::fmt::Display for $name {
            /// Formats the value.
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(self.as_str())
            }
        }

        impl serde::Serialize for $name {
            /// Serializes the value in the format used by Discord.
            fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.serialize_str(self.as_str())
            }
        }

        impl<'de> serde::Deserialize<'de> for $name {
            /// Deserializes the value from the format used by Discord.
            fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                let value = <String as serde::Deserialize>::deserialize(deserializer)?;
                Ok(Self::from(value.as_str()))
            }
        }
    };
}

macro_rules! flags {
    (
        $(#[$($meta:tt)*])*
        $vis:vis struct $name:ident : $repr:ty as $format:ident {
            $(
                $(#[$($fmeta:tt)*])*
                const $flag:ident = $value:expr;
            )*
        }
    ) => {
        $(#[$($meta)*])*
        #[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
        $vis struct $name($repr);

        $crate::enum_hook!(flags $(#[$($meta)*])* $name: $repr [$($(#[$($fmeta)*])* $flag),*]);

        #[allow(dead_code)]
        impl $name {
            $( $(#[$($fmeta)*])* pub const $flag: Self = Self($value); )*

            /// The name and value of every known flag.
            const NAMED: &'static [(&'static str, $repr)] = &[ $( (stringify!($flag), $value) ),* ];

            /// Returns an empty set of flags.
            pub const fn empty() -> Self { Self(0) }
            /// Returns a set with every known flag.
            pub const fn all() -> Self { Self(0 $( | $value )*) }
            /// Returns the integer value of the flags.
            pub const fn bits(self) -> $repr { self.0 }
            /// Creates a set of flags from an integer. Unrecognised flags are kept.
            pub const fn from_bits_retain(bits: $repr) -> Self { Self(bits) }
            /// Whether every flag in the other set is set.
            pub const fn contains(self, other: Self) -> bool { self.0 & other.0 == other.0 }
            /// Whether any flag in the other set is set.
            pub const fn intersects(self, other: Self) -> bool { self.0 & other.0 != 0 }
            /// Whether no flags are set.
            pub const fn is_empty(self) -> bool { self.0 == 0 }
            /// Returns the flags that are in either set.
            pub const fn union(self, other: Self) -> Self { Self(self.0 | other.0) }
            /// Returns the flags that are not in the other set.
            pub const fn difference(self, other: Self) -> Self { Self(self.0 & !other.0) }
            /// Adds flags to the set.
            pub fn insert(&mut self, other: Self) { self.0 |= other.0; }
            /// Removes flags from the set.
            pub fn remove(&mut self, other: Self) { self.0 &= !other.0; }
            /// Adds or removes flags, depending on the value.
            pub fn set(&mut self, other: Self, value: bool) {
                if value { self.insert(other) } else { self.remove(other) }
            }
            /// Returns the names of the known flags that are set.
            pub fn names(self) -> impl Iterator<Item = &'static str> {
                Self::NAMED.iter().filter(move |(_, bit)| self.0 & *bit == *bit && *bit != 0).map(|(name, _)| *name)
            }
        }

        impl std::fmt::Debug for $name {
            /// Formats the value.
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                write!(f, "{}(", stringify!($name))?;
                let mut known: $repr = 0;
                let mut first = true;
                for (name, bit) in Self::NAMED {
                    if *bit != 0 && self.0 & *bit == *bit {
                        if !first { f.write_str(" | ")?; }
                        f.write_str(name)?;
                        known |= *bit;
                        first = false;
                    }
                }
                let rest = self.0 & !known;
                if rest != 0 {
                    if !first { f.write_str(" | ")?; }
                    write!(f, "{:#x}", rest)?;
                }
                f.write_str(")")
            }
        }

        /// Returns the flags that are in either set.
        impl std::ops::BitOr for $name { type Output = Self; fn bitor(self, rhs: Self) -> Self { Self(self.0 | rhs.0) } }
        /// Returns the flags that are in both sets.
        impl std::ops::BitAnd for $name { type Output = Self; fn bitand(self, rhs: Self) -> Self { Self(self.0 & rhs.0) } }
        /// Returns the flags that are in exactly one of the sets.
        impl std::ops::BitXor for $name { type Output = Self; fn bitxor(self, rhs: Self) -> Self { Self(self.0 ^ rhs.0) } }
        /// Returns the flags that are not in the other set.
        impl std::ops::Sub for $name { type Output = Self; fn sub(self, rhs: Self) -> Self { Self(self.0 & !rhs.0) } }
        /// Returns the complement of the flags.
        impl std::ops::Not for $name { type Output = Self; fn not(self) -> Self { Self(!self.0) } }
        impl std::ops::BitOrAssign for $name {
            /// Adds the flags of the other set.
            fn bitor_assign(&mut self, rhs: Self) { self.0 |= rhs.0; }
        }
        impl std::ops::BitAndAssign for $name {
            /// Keeps only the flags that are in both sets.
            fn bitand_assign(&mut self, rhs: Self) { self.0 &= rhs.0; }
        }
        impl std::ops::SubAssign for $name {
            /// Removes the flags of the other set.
            fn sub_assign(&mut self, rhs: Self) { self.0 &= !rhs.0; }
        }

        impl From<$repr> for $name {
            /// Creates a set of flags from an integer.
            fn from(bits: $repr) -> Self { Self(bits) }
        }
        impl From<$name> for $repr {
            /// Returns the integer value of the flags.
            fn from(flags: $name) -> Self { flags.0 }
        }

        $crate::internal::macros::flags!(@serde $format $name $repr);
    };

    (@serde int $name:ident $repr:ty) => {
        impl serde::Serialize for $name {
            /// Serializes the value in the format used by Discord.
            fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serde::Serialize::serialize(&self.0, serializer)
            }
        }

        impl<'de> serde::Deserialize<'de> for $name {
            /// Deserializes the value from the format used by Discord.
            fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                $crate::internal::models::de_u64_lenient(deserializer).map(|v| Self(v as $repr))
            }
        }
    };

    (@serde string $name:ident $repr:ty) => {
        impl serde::Serialize for $name {
            /// Serializes the value in the format used by Discord.
            fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.collect_str(&self.0)
            }
        }

        impl<'de> serde::Deserialize<'de> for $name {
            /// Deserializes the value from the format used by Discord.
            fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                $crate::internal::models::de_u64_lenient(deserializer).map(|v| Self(v as $repr))
            }
        }
    };
}

// `#[apply(api_model)]`: a model that carries the REST client it came from.
//
// Adds `#[serde(skip)] http: Option<Http>` (only with the `http` feature), `with_client()`,
// `http()` and an `Attach` impl that also attaches every nested model field.
macro_rules! api_model {
    (
        $(#[$meta:meta])*
        $vis:vis struct $name:ident { $($body:tt)* }
    ) => {
        $crate::internal::macros::api_model! { @hidden {} $(#[$meta])* $vis struct $name { $($body)* } }
    };
    (
        @hidden { $($extra:tt)* }
        $(#[$meta:meta])*
        $vis:vis struct $name:ident {
            $(
                $( #[$($fmeta:tt)*] )*
                $fvis:vis $field:ident : $fty:ty
            ),* $(,)?
        }
    ) => {
        $crate::model_hook! {
            $(#[$meta])*
            $vis struct $name {
                $(
                    $( #[$($fmeta)*] )*
                    $fvis $field: $fty,
                )*
            }
            hidden {
                /// The HTTP client the object was fetched with. It is never serialized.
                #[cfg(feature = "http")]
                #[serde(skip)]
                pub(crate) http: ::core::option::Option<$crate::internal::http::Http>,
                /// The data of the language bindings. It is never serialized.
                #[serde(skip)]
                #[allow(dead_code)]
                pub(crate) binding_data: $crate::BindingData,
                $($extra)*
            }
        }

        #[cfg(feature = "http")]
        impl $name {
            /// Attaches an HTTP client to the object and everything inside it, which is used to
            /// make requests.
            pub fn with_client(mut self, http: &$crate::internal::http::Http) -> Self {
                $crate::internal::models::Attach::attach(&mut self, http);
                self
            }

            /// Returns the attached HTTP client.
            pub fn http(&self) -> $crate::internal::Result<&$crate::internal::http::Http> {
                self.http.as_ref().ok_or($crate::internal::Error::NoClient)
            }
        }

        $crate::internal::macros::attachable!(@impl $name [self, http => { self.http = http.attached(); }] $($field)*);
    };
}

macro_rules! component_model {
    ($($item:tt)*) => {
        $crate::internal::macros::api_model! {
            @hidden {
                /// The ID of the message the component is attached to. It is never serialized.
                #[serde(skip)]
                pub(crate) message_id: ::core::option::Option<$crate::internal::models::Snowflake>,
                /// The function that builds the component's cached data when it is sent.
                #[serde(skip)]
                pub(crate) cache_data: ::core::option::Option<$crate::internal::models::component::CacheData>,
            }
            $($item)*
        }
    };
}

// `#[apply(child_model)]`: an `api_model` that belongs to a guild, and remembers the guild it was
// fetched from.
macro_rules! child_model {
    ($($item:tt)*) => {
        $crate::internal::macros::api_model! {
            @hidden {
                /// The guild the object was fetched from. It is never serialized.
                #[cfg(feature = "http")]
                #[serde(skip)]
                pub(crate) guild: $crate::internal::models::ParentGuild,
            }
            $($item)*
        }
    };
}

// `#[apply(received_model)]`: an `attachable` that is only received from Discord. Unlike the ones that
// users create, it can have a hidden field for the language bindings.
macro_rules! received_model {
    (
        $(#[$meta:meta])*
        $vis:vis struct $name:ident {
            $(
                $( #[$($fmeta:tt)*] )*
                $fvis:vis $field:ident : $fty:ty
            ),* $(,)?
        }
    ) => {
        $crate::model_hook! {
            $(#[$meta])*
            $vis struct $name {
                $(
                    $( #[$($fmeta)*] )*
                    $fvis $field: $fty,
                )*
            }
            hidden {
                /// The data of the language bindings. It is never serialized.
                #[serde(skip)]
                #[allow(dead_code)]
                pub(crate) binding_data: $crate::BindingData,
            }
        }

        $crate::internal::macros::attachable!(@impl $name [self, http => {}] $($field)*);
    };
}

macro_rules! attachable {
    (@impl $name:ident [$self:ident, $http:ident => $set:block] $($field:ident)*) => {
        #[cfg(feature = "http")]
        impl $crate::internal::models::Attach for $name {
            /// Attaches the HTTP client to the value and everything inside it.
            #[allow(clippy::needless_borrow, unused_imports)]
            fn attach(&mut $self, $http: &$crate::internal::http::Http) {
                use $crate::internal::models::attach::{AfterAttachFallback, AttachFallback, ProbeAfterAttach, ProbeAttach};
                $set
                $(
                    (&$crate::internal::models::attach::Probe::new(&mut $self.$field)).probe_attach($http);
                )*
                (&$crate::internal::models::attach::Probe::new($self)).probe_after_attach();
            }
        }
    };
    (
        $(#[$meta:meta])*
        $vis:vis struct $name:ident {
            $(
                $( #[$($fmeta:tt)*] )*
                $fvis:vis $field:ident : $fty:ty
            ),* $(,)?
        }
    ) => {
        $crate::model_hook! {
            $(#[$meta])*
            $vis struct $name {
                $(
                    $( #[$($fmeta)*] )*
                    $fvis $field: $fty,
                )*
            }
        }

        $crate::internal::macros::attachable!(@impl $name [self, http => {}] $($field)*);
    };
}

#[allow(unused_imports)]
pub(crate) use json_map;
pub(crate) use {api_model, attachable, child_model, component_model, received_model};
pub(crate) use {flags, int_enum, string_enum};
