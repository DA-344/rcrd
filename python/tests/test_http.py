import asyncio
import copy
import json
import pickle
import threading
import time
import unittest
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from typing import Any
from urllib.parse import parse_qsl, urlsplit

import rcrd

USER = {
    "id": "5",
    "username": "u",
    "discriminator": "0",
    "global_name": None,
    "avatar": None,
}
MESSAGE = {
    "id": "10",
    "channel_id": "20",
    "guild_id": "3",
    "type": 0,
    "author": USER,
    "content": "hi",
    "timestamp": "2020-01-01T00:00:00Z",
    "edited_timestamp": None,
    "tts": False,
    "mention_everyone": False,
    "mentions": [],
    "mention_roles": [],
    "attachments": [],
    "embeds": [],
    "pinned": False,
}
GUILD: dict[str, Any] = {
    "id": "3",
    "name": "g",
    "owner_id": "2",
    "afk_timeout": 300,
    "verification_level": 0,
    "default_message_notifications": 0,
    "explicit_content_filter": 0,
    "roles": [],
    "emojis": [],
    "features": [],
    "mfa_level": 0,
    "system_channel_flags": 0,
    "premium_tier": 0,
    "preferred_locale": "en-US",
    "nsfw_level": 0,
    "premium_progress_bar_enabled": False,
}
APPLICATION = {
    "id": "2",
    "name": "app",
    "icon": "abc",
    "description": "",
    "bot_public": True,
    "bot_require_code_grant": False,
    "verify_key": "k",
    "team": None,
    "owner": USER,
    "flags": 0,
}


class Server(ThreadingHTTPServer):
    """Answers with the queued responses, and records the requests."""

    daemon_threads = True

    def __init__(self):
        super().__init__(("127.0.0.1", 0), Handler)
        self.requests: list[tuple[str, str, Any, Any]] = []
        self.headers: list[Any] = []
        # Each response is a status, a body and optional headers. "drop" closes the connection.
        self.responses: list[Any] = []
        # The same, for requests to one path.
        self.paths: dict[str, list[Any]] = {}


class Handler(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def handle_one_request(self):
        try:
            super().handle_one_request()
        except ConnectionError:
            self.close_connection = True

    def answer(self):
        server: Any = self.server
        length = int(self.headers.get("Content-Length") or 0)
        body = self.rfile.read(length)
        if self.headers.get("Content-Type") == "application/json":
            body = json.loads(body)
        url = urlsplit(self.path)
        server.requests.append((self.command, url.path, parse_qsl(url.query), body))
        server.headers.append(self.headers)
        responses = server.paths.get(url.path, server.responses)
        response = responses.pop(0) if responses else (204, None)
        if response == "drop":
            self.close_connection = True
            self.connection.close()
            return
        if response == "wait":
            time.sleep(1)
            response = (204, None)
        status, data, *headers = response
        if isinstance(data, bytes):
            content = data
        else:
            content = b"" if data is None else json.dumps(data).encode()
        self.send_response(status)
        for name, value in (headers[0] if headers else {}).items():
            self.send_header(name, value)
        if data is not None:
            self.send_header("Content-Type", "application/json")
        if status != 204:
            self.send_header("Content-Length", str(len(content)))
        self.end_headers()
        self.wfile.write(content)

    do_GET = do_POST = do_PUT = do_PATCH = do_DELETE = answer

    def log_message(self, format, *args): ...


def text_channel(http: rcrd.Http) -> rcrd.TextChannel:
    data = {"id": "20", "type": 0, "guild_id": "3", "topic": "t"}
    channel = rcrd.Channel.from_dict(data, http)
    assert isinstance(channel, rcrd.TextChannel)
    return channel


class HttpTests(unittest.IsolatedAsyncioTestCase):
    def setUp(self):
        self.server = Server()
        thread = threading.Thread(target=self.server.serve_forever, args=(0.01,))
        thread.start()
        self.addCleanup(thread.join)
        self.addCleanup(self.server.server_close)
        self.addCleanup(self.server.shutdown)
        self.url = f"http://127.0.0.1:{self.server.server_port}"
        self.http = rcrd.Http("token", base_url=self.url, max_retries=1)

    def respond(self, *responses: Any) -> None:
        self.server.requests.clear()
        self.server.responses[:] = responses

    async def test_request(self):
        self.assertEqual(self.http.base_url, self.url)
        self.respond((200, {"id": "123", "parent_id": None}))
        result = await self.http.request(
            "patch",
            "/channels/123",
            json={"parent_id": None},
            query={
                "a": True,
                "b": None,
                "c": [1, "x"],
                "user": rcrd.User.from_dict(USER),
            },
            reason="a reason",
        )
        self.assertEqual(result, {"id": "123", "parent_id": None})
        query = [("a", "true"), ("c", "1"), ("c", "x"), ("user", "5")]
        self.assertEqual(
            self.server.requests,
            [("PATCH", "/channels/123", query, {"parent_id": None})],
        )
        headers = self.server.headers[0]
        self.assertEqual(headers["Authorization"], "Bot token")
        self.assertEqual(headers["X-Audit-Log-Reason"], "a%20reason")
        self.assertIsNone(await self.http.request("DELETE", "/channels/123"))

        self.respond((200, []))
        file = rcrd.File(b"data", "a.txt")
        await self.http.request("POST", "/x", json={"content": "a"}, files=[file])
        body = self.server.requests[0][3]
        self.assertIn(b'filename="a.txt"', body)
        self.assertIn(b"payload_json", body)

        await rcrd.Http(base_url=self.url).request("GET", "/gateway")
        self.assertIsNone(self.server.headers[-1]["Authorization"])
        for method, path in ("GET", self.url), ("GET", "x"), ("NOPE", "/x"):
            with self.assertRaises(ValueError):
                await self.http.request(method, path)

    async def test_errors(self):
        errors = {"name": {"_errors": [{"code": "BAD", "message": "Too long"}]}}
        self.respond((400, {"code": 50035, "message": "Invalid", "errors": errors}))
        with self.assertRaises(rcrd.HTTPException) as raised:
            await self.http.request("GET", "/x")
        error = raised.exception
        self.assertIs(type(error), rcrd.HTTPException)
        self.assertEqual(
            (error.status, error.code, error.message, error.errors),
            (400, 50035, "Invalid", errors),
        )
        for status, kind in (403, rcrd.Forbidden), (404, rcrd.NotFound):
            self.respond((status, {"code": 1, "message": "m"}))
            with self.assertRaises(kind) as raised:
                await self.http.request("GET", "/x")
            self.assertEqual(raised.exception.status, status)

        self.respond("drop", "drop")
        with self.assertRaises(rcrd.ConnectionFailed) as raised:
            await self.http.request("GET", "/x")
        error = raised.exception
        self.assertEqual((error.status, error.code, error.errors), (None, None, None))
        self.assertIsNotNone(error.__cause__)
        self.assertEqual(rcrd.RateLimitExceeded("x").status, 429)

    async def test_retries(self):
        failed = (500, {"message": "m", "code": 0})
        cases = [
            (method, retry, response, sent)
            for method, retry, sent in [
                ("GET", None, 2),
                ("DELETE", None, 2),
                ("POST", None, 1),
                ("POST", True, 2),
                ("GET", False, 1),
            ]
            for response in (failed, "drop")
        ]

        async def send(index: int) -> int:
            method, retry, response, _ = cases[index]
            path = f"/case{index}"
            self.server.paths[path] = [response] * 3
            with self.assertRaises(rcrd.HTTPException):
                await self.http.request(method, path, retry=retry)
            return sum(request[1] == path for request in self.server.requests)

        sent = await asyncio.gather(*map(send, range(len(cases))))
        self.assertEqual(sent, [case[3] for case in cases])

        limited = (429, {"retry_after": 0.01, "global": False, "message": "m"})
        self.respond(limited, (200, {}))
        await self.http.request("POST", "/x")
        self.assertEqual(len(self.server.requests), 2)

        # The nonce stops Discord from creating the message twice.
        self.respond("drop", (200, MESSAGE))
        channel = rcrd.Channel.from_dict(
            {"id": "20", "type": 0, "guild_id": "3"}, self.http
        )
        assert isinstance(channel, rcrd.TextChannel)
        await channel.send("hi")
        first, second = (request[3] for request in self.server.requests)
        self.assertEqual(first, second)
        self.assertTrue(first["enforce_nonce"])
        self.assertLessEqual(len(first["nonce"]), 25)

    async def test_options(self):
        for token in "a\nb", "secret\u20ac":
            with self.assertRaises(ValueError) as raised:
                rcrd.Http(token)
            self.assertNotIn(token, str(raised.exception))
            with self.assertRaises(ValueError):
                await rcrd.Client(intents=0).login(token)
        for timeout in 0, -1, float("nan"):
            with self.assertRaises(ValueError):
                rcrd.Http(timeout=timeout)
        http = rcrd.Http("t", base_url=self.url, timeout=0.1, max_retries=0)
        self.respond("wait")
        with self.assertRaises(rcrd.ConnectionFailed):
            await http.request("GET", "/x")

    async def test_objects_without_a_client(self):
        with self.assertRaises(rcrd.ClientException):
            await rcrd.Message.from_dict(MESSAGE).delete()

    async def test_unset(self):
        self.assertEqual(repr(rcrd.UNSET), "UNSET")
        self.assertFalse(rcrd.UNSET)
        self.assertIsInstance(rcrd.UNSET, rcrd.Unset)
        for same in (
            copy.copy(rcrd.UNSET),
            copy.deepcopy(rcrd.UNSET),
            pickle.loads(pickle.dumps(rcrd.UNSET)),
        ):
            self.assertIs(same, rcrd.UNSET)

        channel = text_channel(self.http)
        data = {"id": "20", "type": 0, "guild_id": "3"}
        for arguments, body in [
            ({}, {}),
            ({"name": rcrd.UNSET, "topic": rcrd.UNSET}, {}),
            ({"topic": None, "parent_id": None}, {"topic": None, "parent_id": None}),
            ({"name": "n", "topic": "x"}, {"name": "n", "topic": "x"}),
        ]:
            edited: Any = arguments
            self.respond((200, data))
            await channel.edit(**edited)
            self.assertEqual(self.server.requests[0][3], body)
        nothing: Any = None
        with self.assertRaises(TypeError):
            await channel.edit(name=nothing)

        self.respond((200, None))
        await self.http.request(
            "PATCH", "/x", json={"a": rcrd.UNSET, "b": None, "c": {"d": rcrd.UNSET}}
        )
        self.assertEqual(self.server.requests[0][3], {"b": None, "c": {}})

        message = rcrd.Message.from_dict(MESSAGE, self.http)
        self.respond((200, MESSAGE), (200, MESSAGE))
        await message.edit(content=None, embeds=None, components=[])
        await message.edit(content="a")
        first, second = (request[3] for request in self.server.requests)
        self.assertEqual(
            (first["content"], first["embeds"], first["components"]), (None, [], [])
        )
        self.assertEqual(second, {"content": "a"})

    async def test_scheduled_event_exceptions(self):
        exception = {
            "event_id": "30",
            "event_exception_id": "31",
            "scheduled_start_time": None,
            "scheduled_end_time": None,
            "is_canceled": True,
        }
        event = rcrd.GuildScheduledEvent.from_dict(
            {
                "id": "30",
                "guild_id": "3",
                "channel_id": "20",
                "name": "e",
                "scheduled_start_time": "2030-01-01T00:00:00Z",
                "scheduled_end_time": None,
                "privacy_level": 2,
                "status": 1,
                "entity_type": 2,
                "entity_id": None,
                "entity_metadata": None,
                "recurrence_rule": None,
                "guild_scheduled_event_exceptions": [exception],
            },
            self.http,
        )
        self.assertTrue(event.exceptions[0].is_canceled)
        subscriber = {
            "guild_scheduled_event_id": "30",
            "guild_scheduled_event_exception_id": "31",
            "user": USER,
        }
        counts = {
            "guild_scheduled_event_count": 4,
            "guild_scheduled_event_exception_counts": {"31": 2},
        }
        self.respond(
            (200, exception),
            (200, exception),
            (200, [subscriber]),
            (200, counts),
            (204, None),
        )
        start = "2030-01-08T00:00:00+00:00"
        created = await event.create_exception(start, is_canceled=True)
        self.assertEqual(created.event_exception_id, 31)
        await event.edit_exception(31, start_time=None, is_canceled=False)
        users = await event.fetch_exception_users(31, limit=5)
        self.assertEqual(users[0].guild_scheduled_event_exception_id, 31)
        found = await event.fetch_user_counts([31, 32])
        self.assertEqual((found.event_count, found.exception_counts), (4, {31: 2}))
        await event.delete_exception(31)
        base = "/guilds/3/scheduled-events/30"
        requests = self.server.requests
        self.assertEqual(
            [request[:2] for request in requests],
            [
                ("POST", f"{base}/exceptions"),
                ("PATCH", f"{base}/exceptions/31"),
                ("GET", f"{base}/31/users"),
                ("GET", f"{base}/users/counts"),
                ("DELETE", f"{base}/exceptions/31"),
            ],
        )
        self.assertEqual(
            set(requests[0][3]), {"original_scheduled_start_time", "is_canceled"}
        )
        self.assertEqual(
            requests[1][3], {"scheduled_start_time": None, "is_canceled": False}
        )
        name = "guild_scheduled_event_exception_ids"
        self.assertEqual(requests[3][2], [(name, "31"), (name, "32")])

    async def test_join_requests(self):
        guild = rcrd.Guild.from_dict(GUILD, self.http)
        request = {
            "id": "40",
            "created_at": "2030-01-01T00:00:00Z",
            "application_status": "SUBMITTED",
            "guild_id": "3",
            "user_id": "5",
            "user": USER,
            "form_responses": [
                {"field_type": "TERMS", "label": "Rules", "response": True}
            ],
        }
        self.respond(
            (200, {"total": 1, "guild_join_requests": [request]}),
            (200, request),
            (200, request),
        )
        found = await guild.fetch_join_requests(status="SUBMITTED", limit=5)
        self.assertEqual(found.total, 1)
        first = found.requests[0]
        self.assertEqual(first.status, rcrd.GuildJoinRequestStatus.SUBMITTED)
        self.assertIs(first.form_responses[0].response, True)
        await first.approve()
        await guild.reject_join_request(40, reason="no")
        requests = self.server.requests
        self.assertEqual(requests[0][2], [("status", "SUBMITTED"), ("limit", "5")])
        self.assertEqual(
            [request[1:] for request in requests[1:]],
            [
                ("/guilds/3/requests/40", [], {"action": "APPROVED"}),
                (
                    "/guilds/3/requests/40",
                    [],
                    {"action": "REJECTED", "rejection_reason": "no"},
                ),
            ],
        )

    async def test_invite_target_users(self):
        invite = rcrd.Invite.from_dict({"code": "abc", "type": 0}, self.http)
        job = {"status": 1, "total_users": 2, "processed_users": 1}
        self.respond((200, b"user_id\r\n5\r\n6\r\n"), (200, job))
        self.assertEqual(await invite.fetch_target_users(), [5, 6])
        progress = await invite.fetch_target_users_job()
        self.assertEqual(progress.status, rcrd.InviteTargetUsersJobStatus.PROCESSING)
        self.respond()
        await invite.edit_target_users([5, 6])
        await invite.add_target_users([5])
        await invite.add_target_users([5, 6])
        await invite.remove_target_users([5])
        await invite.remove_target_users([5, 6])
        form = self.server.requests[0][3]
        self.assertIn(b'name="target_users_file"', form)
        self.assertIn(b"user_id\n5\n6\n", form)
        base = "/invites/abc/target-users"
        self.assertEqual(
            [request[:2] for request in self.server.requests],
            [
                ("PUT", base),
                ("PUT", f"{base}/5"),
                ("POST", f"{base}/bulk-add"),
                ("DELETE", f"{base}/5"),
                ("POST", f"{base}/bulk-delete"),
            ],
        )
        self.assertEqual(self.server.requests[2][3], {"user_ids": ["5", "6"]})
        self.respond((200, {"code": "abc", "type": 0}))
        await text_channel(self.http).create_invite(target_user_ids=[5], role_ids=[1])
        self.assertEqual(
            self.server.requests[0][3], {"target_user_ids": ["5"], "role_ids": ["1"]}
        )

    async def test_widget_and_welcome(self):
        guild = rcrd.Guild.from_dict(GUILD, self.http)
        widget = {
            "id": "3",
            "name": "g",
            "instant_invite": None,
            "channels": [{"id": "1", "name": "c", "position": 0}],
            "members": [
                {
                    "id": "0",
                    "username": "u",
                    "discriminator": "0000",
                    "avatar": None,
                    "status": "online",
                    "activity": {"name": "game"},
                    "avatar_url": "https://x",
                }
            ],
            "presence_count": 1,
        }
        welcome = {
            "guild_id": "3",
            "enabled": True,
            "welcome_message": {"author_ids": ["5"], "message": "hi"},
            "new_member_actions": [
                {
                    "channel_id": "1",
                    "action_type": 1,
                    "title": "t",
                    "description": "",
                    "emoji": {"id": None, "name": "x", "animated": False},
                }
            ],
            "resource_channels": [],
        }
        self.respond((200, widget), (200, b"png"), (200, welcome), (204, None))
        found = await guild.fetch_widget()
        assert found.members[0].activity is not None
        self.assertEqual(found.members[0].activity.name, "game")
        self.assertEqual(found.members[0].status, rcrd.Status.ONLINE)
        self.assertEqual(await guild.fetch_widget_image("banner2"), b"png")
        self.assertEqual(self.server.requests[1][2], [("style", "banner2")])
        guide = await guild.fetch_new_member_welcome()
        assert guide is not None
        action = guide.new_member_actions[0]
        self.assertEqual(action.action_type, rcrd.NewMemberActionType.TALK)
        self.assertIsNone(await guild.fetch_new_member_welcome())

    async def test_access_tokens(self):
        guild = rcrd.Guild.from_dict(GUILD, self.http)
        member = {
            "user": USER,
            "roles": [],
            "joined_at": "2020-01-01T00:00:00Z",
            "deaf": False,
            "mute": False,
            "flags": 0,
        }
        self.respond((201, member), (204, None))
        added = await guild.add_member(5, "token", nick="n")
        assert added is not None
        self.assertEqual(added.guild_id, 3)
        self.assertIsNone(await guild.add_member(5, "token"))
        self.assertEqual(
            self.server.requests[0][3], {"access_token": "token", "nick": "n"}
        )
        group = rcrd.Channel.from_dict({"id": "4", "type": 3}, self.http)
        assert isinstance(group, rcrd.GroupDMChannel)
        self.respond((201, {"id": "4", "type": 3}))
        await group.add_recipient(5, "token", nick="n")
        await group.remove_recipient(5)
        self.assertEqual(
            [request[:2] for request in self.server.requests],
            [
                ("PUT", "/channels/4/recipients/5"),
                ("DELETE", "/channels/4/recipients/5"),
            ],
        )

        http = rcrd.Http("Bearer abc", base_url=self.url)
        connection = {"platform_name": "p", "metadata": {"level": "3"}}
        info = {
            "application": {"id": "2", "name": "a"},
            "scopes": ["identify"],
            "expires": "2030-01-01T00:00:00Z",
            "user": USER,
        }
        self.respond(
            (200, connection),
            (200, connection),
            (204, None),
            (200, []),
            (200, info),
            (200, {"sub": "5", "locale": "en-US"}),
            (200, {"keys": [{"kid": "k"}]}),
        )
        self.assertEqual((await http.fetch_role_connection(2)).platform_name, "p")
        await http.edit_role_connection(2, platform_name="p", metadata={"level": "3"})
        self.assertEqual(self.server.requests[1][3]["metadata"], {"level": "3"})
        await http.delete_role_connection(2)
        await http.fetch_current_user_entitlements(
            2, sku_ids=[8, 9], exclude_consumed=True
        )
        self.assertIn(("sku_ids", "9"), self.server.requests[3][2])
        authorization = await http.fetch_authorization()
        self.assertEqual(authorization.scopes, ["identify"])
        self.assertEqual((await http.fetch_openid_user()).sub, 5)
        self.assertEqual(await http.fetch_openid_keys(), [{"kid": "k"}])
        self.assertEqual(self.server.headers[-2]["Authorization"], "Bearer abc")

        permission = {"id": "5", "type": 2, "permission": True}
        data = {"id": "7", "application_id": "2", "guild_id": "3"}
        self.respond((200, {**data, "permissions": [permission]}))
        edited = await http.edit_command_permissions(2, 3, 7, [permission])
        self.assertTrue(edited.permissions[0].permission)
        method, path, _, body = self.server.requests[0]
        self.assertEqual(method, "PUT")
        self.assertEqual(path, "/applications/2/guilds/3/commands/7/permissions")
        self.assertEqual(body, {"permissions": [permission]})

    async def test_activity_instance(self):
        instance = {
            "application_id": "2",
            "instance_id": "i-1-gc-3-20",
            "launch_id": "1",
            "location": {
                "id": "gc-3-20",
                "kind": "gc",
                "channel_id": "20",
                "guild_id": "3",
            },
            "users": ["5"],
        }
        self.respond((200, APPLICATION), (200, instance))
        found = await self.http.fetch_activity_instance("i-1-gc-3-20")
        self.assertEqual(found.location.kind, rcrd.ActivityLocationKind.GUILD_CHANNEL)
        self.assertEqual(found.users, [5])
        self.assertEqual(
            self.server.requests[-1][1],
            "/applications/2/activity-instances/i-1-gc-3-20",
        )

    async def test_webhook_formats(self):
        webhook = rcrd.Webhook.from_dict(
            {"id": "50", "type": 1, "token": "tok", "application_id": None}, self.http
        )
        self.respond((200, b"ok"), (204, None))
        await webhook.send_slack({"text": "hi"}, thread_id=9)
        await webhook.send_github("push", {"ref": "main"})
        slack, github = self.server.requests
        self.assertEqual(slack[:2], ("POST", "/webhooks/50/tok/slack"))
        self.assertIn(("thread_id", "9"), slack[2])
        self.assertEqual(github[3], {"ref": "main"})
        self.assertEqual(self.server.headers[-1]["X-GitHub-Event"], "push")

    async def test_positions(self):
        guild = rcrd.Guild.from_dict(GUILD, self.http)
        category = rcrd.Channel.from_dict({"id": "8", "type": 4, "guild_id": "3"})
        await guild.edit_channel_positions(
            [
                {"id": 1, "position": 2},
                {"id": "2", "parent_id": None},
                {"id": 3, "parent_id": category, "lock_permissions": True},
            ],
            reason="r",
        )
        self.assertEqual(
            self.server.requests,
            [
                (
                    "PATCH",
                    "/guilds/3/channels",
                    [],
                    [
                        {"id": "1", "position": 2},
                        {"id": "2", "parent_id": None},
                        {"id": "3", "lock_permissions": True, "parent_id": "8"},
                    ],
                )
            ],
        )
        role = {
            "id": "1",
            "name": "r",
            "color": 0,
            "hoist": False,
            "position": 2,
            "permissions": "0",
            "managed": False,
            "mentionable": False,
            "flags": 0,
        }
        self.respond((200, [role]))
        roles = await guild.edit_role_positions([{"id": 1, "position": 2}])
        self.assertEqual([role.guild_id for role in roles], [3])
        unknown: Any = [{"id": 1, "parent_id": 2}]
        missing: Any = [{"position": 1}]
        with self.assertRaises(ValueError):
            await guild.edit_role_positions(unknown)
        with self.assertRaises(KeyError):
            await guild.edit_channel_positions(missing)

    async def test_forum_settings(self):
        guild = rcrd.Guild.from_dict(GUILD, self.http)
        data = {"id": "8", "type": 15, "guild_id": "3", "name": "f"}
        settings: Any = {
            "available_tags": [{"name": "bug", "moderated": False}],
            "default_reaction_emoji": {"emoji_name": "x"},
            "default_sort_order": rcrd.SortOrderType.CREATION_DATE,
            "default_forum_layout": rcrd.ForumLayoutType.LIST_VIEW,
            "default_tag_setting": rcrd.ForumTagSetting.MATCH_SOME,
            "default_thread_rate_limit_per_user": 5,
            "default_auto_archive_duration": 60,
        }
        self.respond((201, data), (200, data))
        channel = await guild.create_channel(
            "f", kind=rcrd.ChannelType.GUILD_FORUM, **settings
        )
        assert isinstance(channel, rcrd.ForumChannel)
        await channel.edit(**settings)
        for request in self.server.requests:
            body = request[3]
            self.assertEqual(body["available_tags"][0]["name"], "bug")
            self.assertEqual(body["default_reaction_emoji"]["emoji_name"], "x")
            self.assertEqual(
                [body[name] for name in list(settings)[2:]],
                [1, 1, "match_some", 5, 60],
            )

    async def test_search(self):
        guild = rcrd.Guild.from_dict(GUILD, self.http)
        indexing = {"code": 110000, "message": "Index not ready", "retry_after": 0.01}
        found = {"total_results": 1, "messages": [[MESSAGE]]}
        self.respond((202, indexing), (200, found))
        result = await guild.search_messages(
            "hi", channel_ids=[1, 2], pinned=False, limit=5
        )
        self.assertEqual(result.total_results, 1)
        self.assertEqual(result.messages[0][0].content, "hi")
        method, path, query, _ = self.server.requests[1]
        self.assertEqual((method, path), ("GET", "/guilds/3/messages/search"))
        self.assertIn(("content", "hi"), query)
        self.assertIn(("pinned", "false"), query)

    async def test_other_routes(self):
        guild = rcrd.Guild.from_dict(GUILD, self.http)
        self.respond()
        await guild.edit_my_voice_state(channel_id=1, request_to_speak=True)
        await guild.edit_my_voice_state(request_to_speak=False, suppress=True)
        await guild.edit_voice_state(5, 1, suppress=True)
        first, second, third = self.server.requests
        self.assertEqual(first[1], "/guilds/3/voice-states/@me")
        self.assertRegex(first[3]["request_to_speak_timestamp"], r"^\d{4}-.*\+00:00$")
        self.assertEqual(
            second[3], {"request_to_speak_timestamp": None, "suppress": True}
        )
        self.assertEqual(third[1], "/guilds/3/voice-states/5")

        self.respond((200, {"users": [USER]}), (200, MESSAGE))
        message = rcrd.Message.from_dict(MESSAGE, self.http)
        voters = await message.fetch_poll_voters(1, limit=3)
        self.assertEqual([user.id for user in voters], [5])
        await message.end_poll()
        self.assertEqual(
            [request[1] for request in self.server.requests],
            [
                "/channels/20/polls/10/answers/1",
                "/channels/20/polls/10/expire",
            ],
        )

        thread = {"id": "9", "type": 11, "guild_id": "3", "name": "t"}
        data = {"threads": [thread], "members": [], "has_more": False}
        self.respond((200, data))
        channel = rcrd.Channel.from_dict(
            {"id": "20", "type": 0, "guild_id": "3"}, self.http
        )
        assert isinstance(channel, rcrd.TextChannel)
        threads = await channel.fetch_public_archived_threads(limit=5)
        self.assertEqual([thread.id for thread in threads.threads], [9])

        with self.assertRaises(rcrd.ClientException):
            await rcrd.Sticker.from_dict(
                {
                    "id": "1",
                    "name": "s",
                    "description": None,
                    "tags": "",
                    "type": 1,
                    "format_type": 1,
                },
                self.http,
            ).delete()

    async def test_owners(self):
        client: rcrd.Client = rcrd.Client(intents=0, base_url=self.url)
        self.respond((200, USER))
        await client.login("token")
        self.respond((200, APPLICATION))
        self.assertTrue(await client.is_owner(5))
        self.assertFalse(await client.is_owner(6))
        self.assertEqual(len(self.server.requests), 1)

        def member(user_id, state, role):
            return {
                "membership_state": state,
                "team_id": "1",
                "role": role,
                "user": {**USER, "id": str(user_id)},
            }

        team = {
            "id": "1",
            "name": "team",
            "icon": None,
            "owner_user_id": "7",
            "members": [
                member(7, 2, ""),
                member(8, 2, "developer"),
                member(9, 2, "read_only"),
                member(10, 1, "admin"),
            ],
        }
        self.respond((200, USER))
        await client.login("token")
        self.respond((200, {**APPLICATION, "team": team}))
        self.assertEqual(await client.fetch_owner_ids(), {7, 8})
        self.respond((200, APPLICATION))
        application = await self.http.fetch_application()
        assert application.owner is not None and application.icon is not None
        self.assertIn("/app-icons/2/abc", application.icon.url)

    async def test_autocomplete_checks(self):
        client: rcrd.Client = rcrd.Client(intents=0)
        asked = []

        @client.commands.command()
        async def roll(interaction, sides: int): ...

        @roll.check
        async def allowed(context) -> bool:
            if fail:
                raise RuntimeError("broken")
            return not denied

        @roll.autocomplete("sides")
        async def sides(interaction, current):
            asked.append(current)
            return [6]

        handled = []

        @roll.error
        async def on_error(interaction, error):
            handled.append(str(error))

        option = {"name": "sides", "type": 4, "value": "2", "focused": True}
        data = {
            "id": "1",
            "application_id": "2",
            "type": 4,
            "token": "t",
            "version": 1,
            "guild_id": "3",
            "data": {"id": "9", "type": 1, "name": "roll", "options": [option]},
        }
        choices = []
        fail = False
        for denied in False, True:
            self.respond()
            await client.commands.dispatch(rcrd.Interaction.from_dict(data, self.http))
            choices.append(self.server.requests[0][3]["data"]["choices"])
        self.assertEqual(choices, [[{"name": "6", "value": 6}], []])
        self.assertEqual((asked, handled), (["2"], []))


class ModelTests(unittest.TestCase):
    def test_member_of_a_message(self):
        member = {"roles": [], "joined_at": "2024-01-01T00:00:00+00:00", "flags": 0}
        message = rcrd.Message.from_dict({**MESSAGE, "member": member})
        assert message.member is not None
        self.assertEqual(message.member.guild_id, 3)

    def test_ready_shard(self):
        ready = {
            "v": 10,
            "user": USER,
            "guilds": [],
            "session_id": "s",
            "resume_gateway_url": "u",
            "shard": [0, 2],
            "application": {"id": "2", "flags": 0},
        }
        self.assertEqual(rcrd.Ready.from_dict(ready).shard, (0, 2))
