//! Images of the Discord CDN.

use macro_rules_attribute::apply;
use serde::{Deserialize, Serialize};

use super::{
    Application, AvatarDecorationData, ChannelData, Emoji, Guild, GuildPreview,
    GuildScheduledEvent, IntegrationApplication, Member, PartialGuild, Role, Snowflake, Sticker,
    StickerFormatType, StickerItem, Team, User, UserPrimaryGuild, Webhook,
};
use crate::internal::error::{Error, Result};
use crate::internal::macros::api_model;

const CDN: &str = "https://cdn.discordapp.com";
const MEDIA: &str = "https://media.discordapp.net";

/// An image hosted by Discord, such as an avatar, an icon or an emoji.
#[apply(api_model)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Asset {
    /// The URL of the image. Animated images use the WebP format, which works for every animated
    /// image, and other images use PNG.
    pub url: String,
    /// The value that identifies the image, which changes when the image does. This is the hash of
    /// the image, the ID of an emoji or sticker, or the number of a default avatar.
    pub key: String,
    /// Whether the image is animated.
    pub animated: bool,
}

impl PartialEq for Asset {
    fn eq(&self, other: &Self) -> bool {
        self.url == other.url
    }
}

impl Eq for Asset {}

impl std::hash::Hash for Asset {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.url.hash(state);
    }
}

impl std::fmt::Display for Asset {
    /// Formats the image as its URL.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.url)
    }
}

impl Asset {
    fn from_url(url: String, key: impl ToString, animated: bool) -> Self {
        Self {
            url,
            key: key.to_string(),
            animated,
            #[cfg(feature = "http")]
            http: None,
            binding_data: Default::default(),
        }
    }

    pub(super) fn new(path: impl std::fmt::Display, hash: &str) -> Self {
        let animated = hash.starts_with("a_");
        let suffix = if animated {
            "webp?size=1024&animated=true"
        } else {
            "png?size=1024"
        };
        Self::from_url(format!("{CDN}/{path}/{hash}.{suffix}"), hash, animated)
    }

    fn emoji(id: Snowflake, animated: bool) -> Self {
        let query = if animated { "?animated=true" } else { "" };
        Self::from_url(format!("{CDN}/emojis/{id}.webp{query}"), id, animated)
    }

    fn sticker(id: Snowflake, format: StickerFormatType) -> Self {
        let (base, extension) = match format {
            StickerFormatType::Lottie => (CDN, "json"),
            StickerFormatType::Gif => (MEDIA, "gif"),
            _ => (CDN, "png"),
        };
        let animated = matches!(
            format,
            StickerFormatType::Apng | StickerFormatType::Lottie | StickerFormatType::Gif
        );
        Self::from_url(format!("{base}/stickers/{id}.{extension}"), id, animated)
    }

    fn decoration(hash: &str) -> Self {
        Self::from_url(
            format!("{CDN}/avatar-decoration-presets/{hash}.png?size=1024"),
            hash,
            hash.starts_with("a_"),
        )
    }

    fn default_avatar(user: &User) -> Self {
        let index = match user.discriminator.parse::<u64>() {
            Ok(number) if number != 0 => number % 5,
            // Users with a unique username.
            _ => (user.id.0 >> 22) % 6,
        };
        Self::from_url(format!("{CDN}/embed/avatars/{index}.png"), index, false)
    }

    fn has_one_size(&self) -> bool {
        self.url.contains("/embed/avatars/") || self.url.contains("/stickers/")
    }

    fn has_one_format(&self) -> bool {
        self.has_one_size() || self.url.contains("/avatar-decoration-presets/")
    }

    fn path(&self) -> &str {
        self.url
            .split_once('?')
            .map_or(self.url.as_str(), |(path, _)| path)
    }

    /// Returns the format of the image, such as ``png``. Stickers that use Lottie have the format
    /// ``json``.
    pub fn format(&self) -> &str {
        self.path()
            .rsplit_once('.')
            .map_or("png", |(_, format)| format)
    }

    /// Returns the size in the URL, which is the largest size of the image that is returned.
    pub fn size(&self) -> Option<u32> {
        let (_, query) = self.url.split_once('?')?;
        query
            .split('&')
            .find_map(|parameter| parameter.strip_prefix("size="))?
            .parse()
            .ok()
    }

    /// Returns the image with another size or format. The size is a power of two between 16 and
    /// 4096. The format is ``png``, ``jpg``, ``jpeg``, ``webp``, ``avif`` or, for animated images,
    /// ``gif``. Animated images stay animated in the formats that support it.
    ///
    /// Default avatars and stickers only have one size and format, and avatar decorations only have
    /// one format, so these are not changed.
    pub fn replace(&self, size: Option<u32>, format: Option<&str>) -> Result<Self> {
        if size.is_some_and(|size| !size.is_power_of_two() || !(16..=4096).contains(&size)) {
            return Err(Error::Other(
                "the size must be a power of two between 16 and 4096".into(),
            ));
        }
        match format {
            None | Some("png" | "jpg" | "jpeg" | "webp" | "avif") => {}
            Some("gif") if self.animated => {}
            Some("gif") => return Err(Error::Other("the image is not animated".into())),
            Some(other) => return Err(Error::Other(format!("unknown image format: {other}"))),
        }
        let mut result = self.clone();
        if self.has_one_size() {
            return Ok(result);
        }
        let format = match format {
            Some(format) if !self.has_one_format() => format,
            _ => self.format(),
        };
        let path = self.path();
        let path = path.rsplit_once('.').map_or(path, |(path, _)| path);
        let mut query = Vec::new();
        if let Some(size) = size.or(self.size()) {
            query.push(format!("size={size}"));
        }
        if self.animated && matches!(format, "webp" | "avif") {
            query.push("animated=true".into());
        }
        let separator = if query.is_empty() { "" } else { "?" };
        result.url = format!("{path}.{format}{separator}{}", query.join("&"));
        Ok(result)
    }
}

#[cfg(feature = "http")]
impl Asset {
    /// Downloads the image.
    pub async fn read(&self) -> Result<Vec<u8>> {
        self.http()?.download(&self.url).await
    }

    /// Downloads the image to a path and returns its size in bytes.
    pub async fn save(&self, path: impl Into<std::path::PathBuf>) -> Result<u64> {
        self.http()?.download_to(&self.url, path).await
    }

    fn media_type(&self) -> String {
        match self.format() {
            "json" => "application/json".into(),
            "jpg" => "image/jpeg".into(),
            format => format!("image/{format}"),
        }
    }

    /// Downloads the image as a file that can be sent. The name defaults to the key of the image.
    pub async fn to_file(
        &self,
        filename: Option<String>,
    ) -> Result<crate::internal::http::FileUpload> {
        let filename = filename.unwrap_or_else(|| format!("{}.{}", self.key, self.format()));
        Ok(crate::internal::http::FileUpload {
            filename,
            data: self.read().await?,
            content_type: Some(self.media_type()),
        })
    }

    /// Downloads the image as a data URI, which is what methods that change an image accept. Images
    /// are downloaded as PNG or GIF if Discord does not accept uploads in their format.
    pub async fn to_data_uri(&self) -> Result<String> {
        let image = match self.format() {
            "png" | "jpg" | "jpeg" | "gif" => self.clone(),
            "json" => {
                return Err(Error::Other(
                    "stickers that use Lottie are not images".into(),
                ));
            }
            _ if self.animated => self.replace(None, Some("gif"))?,
            _ => self.replace(None, Some("png"))?,
        };
        let data = image.read().await?;
        Ok(super::image_data(&image.media_type(), &data))
    }
}

macro_rules! images {
    ($($model:ident {
        $( $(#[$meta:meta])* $name:ident($self:ident) => $image:expr; )*
    })*) => {
        $(impl $model {
            $(
                $(#[$meta])*
                pub fn $name(&$self) -> Option<Asset> {
                    #[allow(unused_mut)]
                    let mut image: Asset = $image;
                    #[cfg(feature = "http")]
                    if image.http.is_none() {
                        image.http.clone_from(&$self.http);
                    }
                    Some(image)
                }
            )*
        })*
    };
}

images! {
    User {
        /// Returns the user's avatar, if it has one.
        avatar(self) => Asset::new(format!("avatars/{}", self.id), self.avatar_hash.as_deref()?);
        /// Returns the user's banner, if it has one.
        banner(self) => Asset::new(format!("banners/{}", self.id), self.banner_hash.as_deref()?);
    }
    Member {
        /// Returns the user's avatar, if it has one.
        avatar(self) => self.user.as_ref()?.avatar()?;
        /// Returns the avatar the member uses in the guild, if it has one.
        guild_avatar(self) => Asset::new(
            format!("guilds/{}/users/{}/avatars", self.guild_id?, self.id()?),
            self.guild_avatar_hash.as_deref()?,
        );
        /// Returns the avatar Discord shows for the user if it does not have one.
        default_avatar(self) => self.user.as_ref()?.default_avatar();
        /// Returns the avatar shown in the guild: the guild avatar, falling back to the avatar of
        /// the user and then to the default avatar.
        display_avatar(self) => match self.guild_avatar() {
            Some(avatar) => avatar,
            None => self.user.as_ref()?.display_avatar(),
        };
        /// Returns the user's banner, if it has one.
        banner(self) => self.user.as_ref()?.banner()?;
        /// Returns the banner the member uses in the guild, if it has one.
        guild_banner(self) => Asset::new(
            format!("guilds/{}/users/{}/banners", self.guild_id?, self.id()?),
            self.guild_banner_hash.as_deref()?,
        );
        /// Returns the banner shown in the guild: the guild banner, falling back to the banner of
        /// the user.
        display_banner(self) => self.guild_banner().or_else(|| self.banner())?;
    }
    Guild {
        /// Returns the guild's icon, if it has one.
        icon(self) => Asset::new(
            format!("icons/{}", self.id),
            self.icon_hash.as_deref().or(self.template_icon_hash.as_deref())?,
        );
        /// Returns the image shown behind invites to the guild, if it has one.
        splash(self) => Asset::new(format!("splashes/{}", self.id), self.splash_hash.as_deref()?);
        /// Returns the image shown in server discovery, if it has one.
        discovery_splash(self) => Asset::new(
            format!("discovery-splashes/{}", self.id),
            self.discovery_splash_hash.as_deref()?,
        );
        /// Returns the guild's banner, if it has one.
        banner(self) => Asset::new(format!("banners/{}", self.id), self.banner_hash.as_deref()?);
    }
    PartialGuild {
        /// Returns the guild's icon, if it has one.
        icon(self) => Asset::new(format!("icons/{}", self.id), self.icon_hash.as_deref()?);
        /// Returns the guild's banner, if it has one.
        banner(self) => Asset::new(format!("banners/{}", self.id), self.banner_hash.as_deref()?);
    }
    GuildPreview {
        /// Returns the guild's icon, if it has one.
        icon(self) => Asset::new(format!("icons/{}", self.id), self.icon_hash.as_deref()?);
        /// Returns the image shown behind invites to the guild, if it has one.
        splash(self) => Asset::new(format!("splashes/{}", self.id), self.splash_hash.as_deref()?);
        /// Returns the image shown in server discovery, if it has one.
        discovery_splash(self) => Asset::new(
            format!("discovery-splashes/{}", self.id),
            self.discovery_splash_hash.as_deref()?,
        );
    }
    Role {
        /// Returns the role's icon, if it has one.
        icon(self) => Asset::new(format!("role-icons/{}", self.id), self.icon_hash.as_deref()?);
    }
    ChannelData {
        /// Returns the icon of the group, if it has one.
        icon(self) => Asset::new(format!("channel-icons/{}", self.id), self.icon_hash.as_deref()?);
    }
    GuildScheduledEvent {
        /// Returns the event's cover image, if it has one.
        image(self) => Asset::new(format!("guild-events/{}", self.id), self.image_hash.as_deref()?);
    }
    Application {
        /// Returns the application's icon, if it has one.
        icon(self) => Asset::new(format!("app-icons/{}", self.id), self.icon_hash.as_deref()?);
        /// Returns the application's cover image, if it has one.
        cover_image(self) => Asset::new(
            format!("app-icons/{}", self.id),
            self.cover_image_hash.as_deref()?,
        );
    }
    Team {
        /// Returns the team's icon, if it has one.
        icon(self) => Asset::new(format!("team-icons/{}", self.id), self.icon_hash.as_deref()?);
    }
    IntegrationApplication {
        /// Returns the application's icon, if it has one.
        icon(self) => Asset::new(format!("app-icons/{}", self.id), self.icon_hash.as_deref()?);
    }
    Webhook {
        /// Returns the webhook's avatar, if it has one.
        avatar(self) => Asset::new(format!("avatars/{}", self.id), self.avatar_hash.as_deref()?);
    }
    Emoji {
        /// Returns the image of the emoji. This is ``None`` for Unicode emojis.
        image(self) => Asset::emoji(self.id?, self.animated);
    }
    UserPrimaryGuild {
        /// Returns the badge of the tag, if it is known.
        badge(self) => Asset::new(
            format!("guild-tag-badges/{}", self.identity_guild_id?),
            self.badge_hash.as_deref()?,
        );
    }
}

macro_rules! required_images {
    ($($model:ident {
        $( $(#[$meta:meta])* $name:ident($self:ident) => $image:expr; )*
    })*) => {
        $(impl $model {
            $(
                $(#[$meta])*
                pub fn $name(&$self) -> Asset {
                    #[allow(unused_mut)]
                    let mut image: Asset = $image;
                    #[cfg(feature = "http")]
                    if image.http.is_none() {
                        image.http.clone_from(&$self.http);
                    }
                    image
                }
            )*
        })*
    };
}

required_images! {
    User {
        /// Returns the avatar Discord shows for the user if it does not have one.
        default_avatar(self) => Asset::default_avatar(self);
        /// Returns the avatar shown in the client: the user's avatar, falling back to the default
        /// avatar.
        display_avatar(self) => self.avatar().unwrap_or_else(|| self.default_avatar());
    }
    Sticker {
        /// Returns the image of the sticker.
        image(self) => Asset::sticker(self.id, self.format_type);
    }
    StickerItem {
        /// Returns the image of the sticker.
        image(self) => Asset::sticker(self.id, self.format_type);
    }
    AvatarDecorationData {
        /// Returns the image of the decoration.
        asset(self) => Asset::decoration(&self.asset_hash);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn user(avatar: Option<&str>, discriminator: &str) -> User {
        serde_json::from_value(serde_json::json!({
            "id": "175928847299117063", "username": "u", "discriminator": discriminator,
            "avatar": avatar, "banner": "b1",
        }))
        .unwrap()
    }

    #[test]
    fn user_assets() {
        let still = user(Some("abc"), "0");
        assert_eq!(
            still.avatar().unwrap().url,
            "https://cdn.discordapp.com/avatars/175928847299117063/abc.png?size=1024"
        );
        assert_eq!(still.display_avatar(), still.avatar().unwrap());
        assert_eq!(
            still.banner().unwrap().url,
            "https://cdn.discordapp.com/banners/175928847299117063/b1.png?size=1024"
        );
        let animated = user(Some("a_abc"), "0").avatar().unwrap();
        assert!(
            animated.animated
                && animated
                    .url
                    .ends_with("/a_abc.webp?size=1024&animated=true")
        );

        let index = (175928847299117063_u64 >> 22) % 6;
        let missing = user(None, "0");
        assert!(missing.avatar().is_none());
        assert_eq!(
            missing.display_avatar().url,
            format!("https://cdn.discordapp.com/embed/avatars/{index}.png")
        );
        assert_eq!(user(None, "1337").default_avatar().key, "2");
    }

    #[test]
    fn replaced_assets() {
        let still = user(Some("abc"), "0").avatar().unwrap();
        let small = still.replace(Some(64), Some("webp")).unwrap();
        assert!(small.url.ends_with("/abc.webp?size=64"));
        assert!(
            small
                .replace(None, Some("png"))
                .unwrap()
                .url
                .ends_with("/abc.png?size=64")
        );
        assert_eq!((small.size(), small.format()), (Some(64), "webp"));
        let animated = user(Some("a_abc"), "0").avatar().unwrap();
        let small = animated.replace(Some(64), None).unwrap();
        assert!(small.url.ends_with("/a_abc.webp?size=64&animated=true"));
        let gif = small.replace(None, Some("gif")).unwrap();
        assert!(gif.url.ends_with("/a_abc.gif?size=64"));
        let frame = gif.replace(None, Some("png")).unwrap();
        assert!(frame.url.ends_with("/a_abc.png?size=64"));
        assert!(still.replace(Some(100), None).is_err());
        assert!(still.replace(Some(8192), None).is_err());
        assert!(still.replace(None, Some("gif")).is_err());
        assert!(still.replace(None, Some("bmp")).is_err());
        let default = user(None, "0").default_avatar();
        assert_eq!(default.replace(Some(64), Some("webp")).unwrap(), default);
    }

    #[test]
    fn member_assets() {
        let mut member: Member = serde_json::from_value(serde_json::json!({
            "guild_id": "3", "avatar": "g1", "banner": "a_g2", "roles": [],
        }))
        .unwrap();
        assert!(member.display_avatar().is_none());
        member.user = Some(user(Some("abc"), "0"));
        let base = "https://cdn.discordapp.com/guilds/3/users/175928847299117063";
        assert_eq!(
            member.guild_avatar().unwrap().url,
            format!("{base}/avatars/g1.png?size=1024")
        );
        assert_eq!(
            member.guild_banner().unwrap().url,
            format!("{base}/banners/a_g2.webp?size=1024&animated=true")
        );
        assert_eq!(member.avatar().unwrap().key, "abc");
        assert_eq!(member.display_avatar(), member.guild_avatar());
        assert_eq!(member.display_banner(), member.guild_banner());

        // The format of Discord does not change.
        let data = serde_json::to_value(&member).unwrap();
        assert_eq!(data["avatar"], "g1");
        assert_eq!(data["user"]["avatar"], "abc");

        member.guild_avatar_hash = None;
        member.guild_banner_hash = None;
        assert_eq!(member.display_avatar(), member.avatar());
        assert_eq!(member.display_banner().unwrap().key, "b1");
        member.user = Some(user(None, "0"));
        assert_eq!(
            member.display_avatar(),
            Some(user(None, "0").default_avatar())
        );
    }

    #[test]
    fn other_assets() {
        let emoji = |id: Option<&str>, animated: bool| -> Option<Asset> {
            serde_json::from_value::<Emoji>(serde_json::json!({
                "id": id, "name": "e", "animated": animated,
            }))
            .unwrap()
            .image()
        };
        assert!(emoji(None, false).is_none());
        let still = emoji(Some("5"), false).unwrap();
        assert_eq!(still.url, "https://cdn.discordapp.com/emojis/5.webp");
        assert_eq!(
            still.replace(None, Some("png")).unwrap().url,
            "https://cdn.discordapp.com/emojis/5.png"
        );
        let animated = emoji(Some("5"), true).unwrap();
        assert_eq!(
            animated.url,
            "https://cdn.discordapp.com/emojis/5.webp?animated=true"
        );
        assert_eq!(
            animated.replace(Some(64), None).unwrap().url,
            "https://cdn.discordapp.com/emojis/5.webp?size=64&animated=true"
        );
        assert_eq!(
            animated.replace(None, Some("gif")).unwrap().url,
            "https://cdn.discordapp.com/emojis/5.gif"
        );

        for (format, url, animated) in [
            (1, "https://cdn.discordapp.com/stickers/5.png", false),
            (2, "https://cdn.discordapp.com/stickers/5.png", true),
            (3, "https://cdn.discordapp.com/stickers/5.json", true),
            (4, "https://media.discordapp.net/stickers/5.gif", true),
        ] {
            let sticker: StickerItem = serde_json::from_value(serde_json::json!({
                "id": "5", "name": "s", "format_type": format,
            }))
            .unwrap();
            let image = sticker.image();
            assert_eq!((image.url.as_str(), image.animated), (url, animated));
            assert_eq!(image.replace(Some(64), Some("webp")).unwrap(), image);
        }

        let decoration: AvatarDecorationData =
            serde_json::from_value(serde_json::json!({"asset": "a_d", "sku_id": "1"})).unwrap();
        let small = decoration.asset().replace(Some(64), Some("webp")).unwrap();
        assert_eq!(
            small.url,
            "https://cdn.discordapp.com/avatar-decoration-presets/a_d.png?size=64"
        );
    }
}
