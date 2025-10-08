"""
The MIT License (MIT)

Copyright (c) 2025-present Developer Anonymous

Permission is hereby granted, free of charge, to any person obtaining a
copy of this software and associated documentation files (the "Software"),
to deal in the Software without restriction, including without limitation
the rights to use, copy, modify, merge, publish, distribute, sublicense,
and/or sell copies of the Software, and to permit persons to whom the
Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS
OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING
FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
"""

from __future__ import annotations

from collections.abc import Sequence
from typing import TYPE_CHECKING, Any, Literal

from .asset import Asset
from .flags import ApplicationFlags, Permissions
from .guild import PartialGuild
from .mixins import Hashable
from .teams import Team
from .enums import ApplicationWebhookEventsStatus, WebhookEventType, try_enum
from .user import PartialUser
from .utils import _get_snowflake, bytes_to_base64
from .missing import MissingOr, MISSING

if TYPE_CHECKING:
    from .cache._types import CacheProtocol

__all__ = (
    "ApplicationInfo",
    "ApplicationInstallParams",
    "ApplicationIntegrationConfig",
)


class ApplicationInfo(Hashable):
    """Represents the available information from an application."""

    name: str
    """The application name."""
    description: str
    """The application description."""
    _icon_hash: str | None
    rpc_origins: list[str]
    """The list of RPC origins (URLs) of this application."""
    public: bool
    """Whether this application's bot is public."""
    requires_code_grant: bool
    """Whether the app's bot will join after fully completing the OAuth2 grant flow."""
    bot: PartialUser | None
    """The bot user associated with this application."""
    terms_of_service_url: str | None
    """The terms of service URL of this application."""
    privacy_policy_url: str | None
    """The privacy policy URL of this application."""
    owner: PartialUser | None
    """The owner of the application."""
    verify_key: str
    """The HEX encoded key for verification in interactions and the Game SDK."""
    team: Team | None
    """The team this application is from."""
    guild_id: int | None
    """The guild ID associated with the application."""
    guild: PartialGuild | None
    """The resolved guild associated with the application."""
    primary_sku_id: int | None
    """The application's ID of the SKU created in its game, if applicable."""
    slug: str | None
    """If this application is a game, the slug shown."""
    _cover_image: str | None
    _flags: int
    approximate_guild_count: int | None
    """The approximate guild count where this application has been added to."""
    approximate_user_install_count: int | None
    """The approximate user count who have added the application to their accounts."""
    redirect_uris: list[str]
    """The redirect URIs of this application."""
    interactions_endpoint_url: str | None
    """The URL in which interactions are POST'd for this application."""
    role_connections_verification_url: str | None
    """The URL in which role connections verifications are posted for this application."""
    webhook_events_url: str | None
    """The URL in which webhook events are posted for this application."""
    webhook_events_types: list[WebhookEventType]
    """The webhook events this application has subscribed to."""
    tags: list[str]
    """The application tags."""
    install_params: ApplicationInstallParams | None
    """The install parameters of this application."""
    custom_install_url: str | None
    """The custom insatll URL for this application."""
    _integration_configs: dict[Literal["0", "1"], dict[str, Any]]

    def __init__(self, data: dict[str, Any], cache: CacheProtocol) -> None:
        self.id: int = int(data["id"])
        """The ID of this application."""
        self._cache: CacheProtocol = cache
        self._update(data)

    def _update(self, data: dict[str, Any]) -> None:
        cache = self._cache

        self.name = data["name"]
        self.description = data["description"]
        self._icon_hash = data.get("icon")
        self.rpc_origins = data.get("rpc_origins", [])
        self.public = data["bot_public"]
        self.requires_code_grant = data["bot_require_code_grant"]

        bot_data = data.get("bot")
        self.bot = cache.get_user(
            _get_snowflake("id", bot_data or {})
        )

        if self.bot is None:
            self.bot = PartialUser.from_dict(bot_data, cache)
        else:
            if bot_data is not None:
                self.bot._update(bot_data)

        self.terms_of_service_url = data.get("terms_of_service_url")
        self.privacy_policy_url = data.get("privacy_policy_url")
        self.owner = PartialUser.from_dict(data.get("owner"), cache)
        self.verify_key = data["verify_key"]
        self.team = Team.from_dict(data.get("team"), cache)
        self.guild_id = _get_snowflake("guild_id", data)
        self.guild = cache.get_guild(self.guild_id)

        guild_data = data.get("guild")
        if self.guild is None:
            self.guild = PartialGuild.from_dict(guild_data, cache)
        else:
            if guild_data is not None:
                self.guild._update(guild_data)

        self.primary_sku_id = _get_snowflake("primary_sku_id", data)
        self.slug = data.get("slug")
        self._cover_image = data.get("cover_image")
        self._flags = data.get("flags", 0)
        self.approximate_guild_count = data.get("approximate_guild_count")
        self.approximate_user_install_count = data.get(
            "approximate_user_install_count"
        )
        self.redirect_uris = data.get("redirect_uris", [])
        self.interactions_endpoint_url = data.get(
            "interactions_endpoint_url"
        )
        self.role_connections_verification_url = data.get(
            "role_connections_verification_url"
        )
        self.webhook_events_url = data.get("event_webhooks_url")
        self.webhook_events_types = [try_enum(WebhookEventType, e) for e in data.get("event_webhook_types", [])]
        self.tags = data.get("tags", [])
        self.install_params = (
            ApplicationInstallParams.from_dict(data.get("install_params"))
        )
        self.custom_install_url = data.get("custom_install_url")
        self._integration_configs = data.get(
            "integration_types_config", {}
        )

    @property
    def flags(self) -> ApplicationFlags:
        """Returns this application's flags."""
        return ApplicationFlags(self._flags)

    @classmethod
    def from_dict(
        cls, data: dict[str, Any] | None, cache: CacheProtocol
    ) -> ApplicationInfo | None:
        if data is None:
            return None
        return ApplicationInfo(data, cache)

    @property
    def icon(self) -> Asset | None:
        """The application's icon."""
        if self._icon_hash is None:
            return None
        return Asset(
            route=f"app-icons/{self.id}/{self._icon_hash}.png",
            key=self._icon_hash,
            animated=False,
            cache=self._cache,
            format="png",
        )

    @property
    def user_integration_config(self) -> ApplicationIntegrationConfig | None:
        """Returns the default settings for this application in a user-install context."""
        try:
            return ApplicationIntegrationConfig(self._integration_configs["1"])
        except KeyError:
            return None

    @property
    def guild_integration_config(self) -> ApplicationIntegrationConfig | None:
        """Returns thed default settings for this pplication in a guild-install context."""
        try:
            return ApplicationIntegrationConfig(self._integration_configs["0"])
        except KeyError:
            return None

    async def edit(
        self,
        *,
        custom_install_url: MissingOr[str] = MISSING,
        description: MissingOr[str] = MISSING,
        role_connections_verification_url: MissingOr[str] = MISSING,
        install_params: MissingOr[ApplicationInstallParams] = MISSING,
        user_install_params: MissingOr[ApplicationInstallParams] = MISSING,
        guild_install_params: MissingOr[ApplicationInstallParams] = MISSING,
        presences: MissingOr[bool] = MISSING,
        members: MissingOr[bool] = MISSING,
        message_content: MissingOr[bool] = MISSING,
        icon: MissingOr[bytes | None] = MISSING,
        cover_image: MissingOr[bytes | None] = MISSING,
        interactions_endpoint_url: MissingOr[str] = MISSING,
        tags: MissingOr[Sequence[str]] = MISSING,
        webhook_events_url: MissingOr[str] = MISSING,
        webhook_events_status: MissingOr[ApplicationWebhookEventsStatus] = MISSING,
        webhook_events_types: MissingOr[Sequence[WebhookEventType]] = MISSING,
    ) -> ApplicationInfo:
        """Edits this application info object."""

        payload: dict[str, Any] = {}

        if custom_install_url is not MISSING:
            payload["custom_install_url"] = custom_install_url
        if description is not MISSING:
            payload["description"] = description
        if role_connections_verification_url is not MISSING:
            payload["role_connections_verification_url"] = role_connections_verification_url
        if install_params is not MISSING:
            payload["install_params"] = install_params.to_dict()
        if icon is not MISSING:
            if icon is None:
                payload["icon"] = None
            else:
                payload["icon"] = bytes_to_base64(icon)
        if cover_image is not MISSING:
            if cover_image is None:
                payload["cover_image"] = None
            else:
                payload["cover_image"] = bytes_to_base64(cover_image)
        if interactions_endpoint_url is not MISSING:
            payload["interactions_endpoint_url"] = interactions_endpoint_url
        if tags is not MISSING:
            payload["tags"] = ",".join(tags)
        if webhook_events_url is not MISSING:
            payload["event_webhooks_url"] = webhook_events_url
        if webhook_events_status is not MISSING:
            payload["event_webhooks_status"] = webhook_events_status.value
        if webhook_events_types is not MISSING:
            payload["event_webhooks_types"] = [e.value for e in webhook_events_types]

        integration_types_config: dict[Literal["0", "1"], dict[str, Any]] = {}
        if guild_install_params is not MISSING:
            integration_types_config["0"] =  guild_install_params.to_dict()
        if user_install_params is not MISSING:
            integration_types_config["1"] = user_install_params.to_dict()
        if integration_types_config:
            payload["integration_types_config"] = integration_types_config

        flags = ApplicationFlags(self.flags.value)
        msg = "expected True or False, got %s instead"
        if presences is not MISSING:
            if presences is True:
                flags |= ApplicationFlags.gateway_presence_limited
            elif presences is False:
                flags |= ~ApplicationFlags.gateway_presence_limited
            else:
                raise TypeError(msg % presences)
        if members is not MISSING:
            if members is True:
                flags |= ApplicationFlags.gateway_guild_members_limited
            elif members is False:
                flags |= ~ApplicationFlags.gateway_guild_members_limited
            else:
                raise TypeError(msg % members)
        if message_content is not MISSING:
            if message_content is True:
                flags |= ApplicationFlags.gateway_message_content_limited
            elif message_content is False:
                flags |= ~ApplicationFlags.gateway_message_content_limited
            else:
                raise TypeError(msg % message_content)

        # ignore not-edited flags
        if flags.value != self.flags.value:
            payload["flags"] = flags.value

        data = await self._cache.client.http.edit_current_application(payload=payload)
        self._update(data)
        return self


class ApplicationInstallParams:
    """Represents an :class:`ApplicationInfo` install params."""

    def __init__(
        self,
        *,
        scopes: MissingOr[list[str]] = MISSING,
        permissions: MissingOr[Permissions] = MISSING,
    ) -> None:
        self.scopes: list[str] = scopes or []
        """The scopes authorized when the app is added."""
        self.permissions: Permissions = permissions or Permissions.none()
        """The permissions that the app will be granted once authorized."""

    def to_dict(self) -> dict[str, Any]:
        return {
            "scopes": self.scopes,
            "permissions": str(self.permissions.value),
        }

    @classmethod
    def from_dict(cls, data: dict[str, Any] | None) -> ApplicationInstallParams | None:
        if data is None:
            return None
        return ApplicationInstallParams(
            scopes=data["scopes"],
            permissions=Permissions(int(data["permissions"])),
        )


class ApplicationIntegrationConfig:
    """Represents the install config for certain integration type set in :attr:`ApplicationInfo.user_integration_config`
    and :attr:`ApplicationInfo.guild_integration_config`.
    """

    def __init__(self, data: dict[str, Any]) -> None:
        self.install_params: ApplicationInstallParams | None = ApplicationInstallParams.from_dict(data.get("oauth2_install_params"))
        """Represents the install params for the provided integration type."""
