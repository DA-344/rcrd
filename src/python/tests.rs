//! Tests of the Python bindings.

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyType};

use crate::internal::http::Http;
use crate::internal::models::Message;

const MESSAGE: &str = r#"{
    "id": "10", "channel_id": "20", "guild_id": "30", "type": 0,
    "author": {"id": "40", "username": "a", "discriminator": "0", "global_name": null, "avatar": null},
    "member": {"roles": ["50"], "joined_at": "2020-01-01T00:00:00Z", "deaf": false, "mute": false, "flags": 0},
    "content": "hi", "timestamp": "2020-01-01T00:00:00Z", "edited_timestamp": null,
    "tts": false, "mention_everyone": false, "mentions": [], "mention_roles": [],
    "attachments": [], "embeds": [
        {"title": "t"},
        {"type": "components", "components": [{"type": 17, "components": [{"type": 10, "content": "Preview"}]}]}
    ], "pinned": false
}"#;

fn module(py: Python<'_>) -> Bound<'_, PyModule> {
    let module = PyModule::new(py, "rcrd").unwrap();
    super::register(&module).unwrap();
    module
}

#[test]
fn models_are_python_classes() {
    Python::initialize();
    Python::attach(|py| {
        let module = module(py);
        assert!(module.getattr("Message").is_ok());
        assert!(module.getattr("GuildCreate").is_ok());
        assert!(module.getattr("HTTPException").is_ok());

        // No two classes share a Python name (one would silently replace the other).
        let mut names: Vec<&str> = super::model::classes()
            .map(|c| c.name)
            .chain(super::enums::classes().map(|c| c.name))
            .chain([
                "AuditLogDiff",
                "Http",
                "File",
                "GatewayClient",
                "MemoryCache",
                "VoiceConnection",
                "VoiceConnectionInfo",
                "AudioFrame",
            ])
            .chain([
                "DiscordException",
                "HTTPException",
                "NotFound",
                "Forbidden",
                "ConnectionFailed",
                "RateLimitExceeded",
                "GatewayException",
                "ClientException",
            ])
            .collect();
        names.sort_unstable();
        let duplicates: Vec<_> = names
            .windows(2)
            .filter(|w| w[0] == w[1])
            .map(|w| w[0])
            .collect();
        assert!(
            duplicates.is_empty(),
            "duplicate Python class names: {duplicates:?}"
        );

        let message: Message = serde_json::from_str(MESSAGE).unwrap();
        let message = message.with_client(&Http::without_token());
        let obj = Bound::new(py, message).unwrap().into_any();

        let locals = PyDict::new(py);
        locals.set_item("m", &obj).unwrap();
        locals.set_item("rcrd", &module).unwrap();
        py.run(
            cr#"
assert m.id == 10 and isinstance(m.id, int)
assert "id" in type(m).__dict__  # runtime protocols inspect descriptors statically
assert m.content == "hi"
assert type(m.author).__name__ == "User" and m.author.id == 40
assert m.member.guild_id == 30          # scoped by the Rust side
assert m.member.roles == [50]
assert isinstance(m.member.id, int) and m.member.id == m.author.id
assert "id" in type(m.member).__dict__
for name in dir(m.author):
    if not name.startswith("_"):
        assert hasattr(m.member, name), name
for name in ("username", "discriminator", "global_name", "bot", "system", "mention", "display_name", "avatar", "default_avatar", "display_avatar", "banner"):
    assert getattr(m.member, name) == getattr(m.author, name), name
assert m.author.avatar is None and str(m.author.display_avatar) == m.author.default_avatar.url
data = {**m.member.to_dict(), "avatar": "a_g"}
data["user"] = {**data["user"], "avatar": "u"}
member = rcrd.Member.from_dict(data)
assert member.avatar.key == "u"
for value in (member, member.user):
    assert not hasattr(value, "avatar_hash") and "avatar_hash" not in dir(value)
assert member.guild_avatar == member.display_avatar != member.avatar
assert len({member.guild_avatar, member.display_avatar}) == 1
assert member.guild_avatar.url == "https://cdn.discordapp.com/guilds/30/users/40/avatars/a_g.webp?size=1024&animated=true"
assert member.avatar.replace(size=64, format="webp").url == "https://cdn.discordapp.com/avatars/40/u.webp?size=64"
assert member.to_dict()["avatar"] == "a_g"
try:
    member.avatar.replace(size=65)
    raise SystemExit("expected ValueError")
except ValueError:
    pass
unknown = rcrd.Member.from_dict({"roles": [], "nick": "n"})
assert unknown.user is None and unknown.display_name == "n"
for name in ("id", "username", "bot", "mention"):
    try:
        getattr(unknown, name)
        raise SystemExit("expected ClientException")
    except rcrd.ClientException as error:
        assert "`user`" in str(error)
assert type(m.embeds[0]).__name__ == "Embed" and m.embeds[0].title == "t"
assert m.embeds[0].components is None
preview = m.embeds[1]
assert preview.kind == "components"
assert isinstance(preview.components[0], rcrd.Container)
assert preview.components[0].components[0].content == "Preview"
assert preview.components[0].children[0].content == "Preview"
row = rcrd.ActionRow([rcrd.Button(custom_id="open")])
section = rcrd.Section(["Read"], rcrd.Button(custom_id="more"))
assert row.children[0].custom_id == "open"
assert [type(child) for child in section.children] == [rcrd.TextDisplay, rcrd.Button]
assert "author" in dir(m) and "reply" in dir(m)
assert repr(m).startswith("<Message id=10")
d = m.to_dict()
assert d["author"]["id"] == 40 and "http" not in d
assert "components" not in d["embeds"][0]
assert d["embeds"][1]["components"][0]["type"] == 17
again = rcrd.Message.from_dict(d)
assert again.id == 10 and again.author.username == "a"
try:
    m.nope
    raise SystemExit("expected AttributeError")
except AttributeError:
    pass
"#,
            None,
            Some(&locals),
        )
        .unwrap();
    });
}

#[test]
fn errors_map_to_exceptions() {
    Python::initialize();
    Python::attach(|py| {
        let module = module(py);
        let err: PyErr = crate::internal::Error::NoClient.into();
        assert!(err.is_instance(py, &module.getattr("ClientException").unwrap()));
        assert!(err.is_instance(py, &module.getattr("DiscordException").unwrap()));
        let err: PyErr = crate::internal::Error::InvalidToken.into();
        assert!(err.is_instance_of::<pyo3::exceptions::PyValueError>(py));
        for name in [
            "NotFound",
            "Forbidden",
            "ConnectionFailed",
            "RateLimitExceeded",
        ] {
            let class = module.getattr(name).unwrap();
            let base = module.getattr("HTTPException").unwrap();
            assert!(class.cast::<PyType>().unwrap().is_subclass(&base).unwrap());
            for field in ["status", "code", "message", "errors"] {
                assert!(class.hasattr(field).unwrap(), "{name}.{field}");
            }
        }
    });
}

#[cfg(feature = "gateway")]
#[test]
fn events_convert_to_name_and_payload() {
    use crate::internal::gateway::Event;
    Python::initialize();
    Python::attach(|py| {
        let event = Event::from_dispatch("MESSAGE_CREATE", MESSAGE);
        let (name, payload) = super::event::event_to_py(py, &event).unwrap();
        assert_eq!(name, "MESSAGE_CREATE");
        assert_eq!(payload.getattr("id").unwrap().extract::<u64>().unwrap(), 10);
    });
}

#[test]
fn stubs() {
    Python::initialize();
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("python")
        .join("rcrd");
    let write = std::env::var_os("RCRD_WRITE_STUBS").is_some();
    let mut stale = Vec::new();
    for (name, contents) in super::stubs::generate() {
        let path = dir.join(name);
        if std::fs::read_to_string(&path).ok().as_deref() == Some(contents.as_str()) {
            continue;
        }
        if write {
            std::fs::write(&path, &contents).unwrap();
        } else {
            stale.push(name);
        }
    }
    assert!(
        stale.is_empty(),
        "{stale:?} out of date: run `RCRD_WRITE_STUBS=1 cargo test python::tests::stubs`"
    );

    let pyi = super::stubs::generate()
        .into_iter()
        .find(|(name, _)| *name == "_rcrd.pyi")
        .unwrap()
        .1;
    Python::attach(|py| {
        let module = module(py);
        let locals = PyDict::new(py);
        locals.set_item("native", &module).unwrap();
        locals.set_item("pyi", &pyi).unwrap();
        py.run(
            cr#"
import ast, inspect

problems = []
tree = ast.parse(pyi)
for node in tree.body:
    if not isinstance(node, ast.ClassDef) or not hasattr(native, node.name):
        continue
    cls = getattr(native, node.name)
    if isinstance(cls, type) and issubclass(cls, BaseException):
        continue
    stubbed = {}
    for item in node.body:
        if isinstance(item, (ast.FunctionDef, ast.AsyncFunctionDef)):
            decorators = [getattr(d, "id", getattr(d, "attr", "")) for d in item.decorator_list]
            if "overload" in decorators:
                stubbed.setdefault(item.name, ("overload", item))
                continue
            if item.name in stubbed and stubbed[item.name][0] != "overload":
                problems.append(f"{node.name}.{item.name}: defined twice (a method hiding a field?)")
            stubbed[item.name] = ("property" if "property" in decorators else "method", item)

    for name, (kind, item) in stubbed.items():
        if kind == "property":
            continue
        # The slot of a native __getattr__ has another name.
        attr = cls.__dict__.get("__getattribute__" if name == "__getattr__" else name)
        if attr is None and name != "__init__":
            problems.append(f"{node.name}.{name}: stubbed but missing at runtime")
            continue
        try:
            sig = inspect.signature(cls if name == "__init__" else attr)
        except (TypeError, ValueError):
            continue
        real = [(p.name, p.kind == p.KEYWORD_ONLY) for p in sig.parameters.values() if p.name not in ("self", "slf", "cls") or p.kind == p.KEYWORD_ONLY]
        args = item.args
        params = args.posonlyargs + args.args
        want = [(a.arg, False) for a in params if a.arg not in ("self", "cls")] + [(a.arg, True) for a in args.kwonlyargs]
        if [n for n, _ in real] != [n for n, _ in want] or [k for _, k in real] != [k for _, k in want]:
            problems.append(f"{node.name}.{name}: stub {want} != real {real}")

    for name, attr in vars(cls).items():
        if name.startswith("_") or name in stubbed:
            continue
        if callable(attr) or isinstance(attr, (staticmethod, classmethod)) or type(attr).__name__ in ("getset_descriptor", "method_descriptor"):
            problems.append(f"{node.name}.{name}: no stub")

if problems:
    raise AssertionError("\n".join(problems))
"#,
            None,
            Some(&locals),
        )
        .unwrap_or_else(|err| panic!("{err}"));
    });
}

#[test]
fn python_cache_bridge() {
    use crate::internal::cache::Cache;
    use crate::internal::gateway::Event;
    use crate::internal::models::Snowflake;
    use pyo3::wrap_pyfunction;

    #[pyfunction]
    fn exercise_cache(py: Python<'_>, cache: Py<PyAny>) -> PyResult<Bound<'_, PyAny>> {
        let locals = pyo3_async_runtimes::tokio::get_current_locals(py)?;
        pyo3_async_runtimes::tokio::future_into_py(py, async move {
            // Like the gateway dispatcher, this is a detached Tokio task.
            tokio::spawn(pyo3_async_runtimes::tokio::scope(locals, async move {
                let cache = super::gateway::PyCache(cache);
                cache
                    .update(&Event::from_dispatch("MESSAGE_CREATE", MESSAGE))
                    .await;
                let message = cache
                    .message(Snowflake(10))
                    .await
                    .expect("cached by Python");
                assert_eq!(message.content, "hi");
                assert!(cache.message(Snowflake(11)).await.is_none());
                assert_eq!(cache.guild_ids().await, vec![Snowflake(21)]);
                assert!(cache.guild(Snowflake(1)).await.is_none()); // async exception
                assert!(cache.members(Snowflake(1)).await.is_empty()); // missing method

                cache
                    .set_component_data("test", Snowflake(10), serde_json::json!(42))
                    .await;
                assert_eq!(
                    cache.component_data("test", Snowflake(10)).await,
                    Some(serde_json::json!(42))
                );
                cache.remove_component_data("test", Snowflake(10)).await;
                assert!(cache.component_data("test", Snowflake(10)).await.is_none());
            }))
            .await
            .unwrap();
            Ok(())
        })
    }

    Python::initialize();
    Python::attach(|py| {
        let globals = PyDict::new(py);
        globals.set_item("native", module(py)).unwrap();
        globals
            .set_item(
                "exercise_cache",
                wrap_pyfunction!(exercise_cache, py).unwrap(),
            )
            .unwrap();
        py.run(
            cr#"
import asyncio
import sys

class MyCache:
    def __init__(self):
        self.messages = {}
        self.components = {}

    async def update(self, event, payload):
        await asyncio.sleep(0)
        if event == "MESSAGE_CREATE":
            self.messages[payload.id] = payload

    def message(self, message_id):
        return self.messages.get(message_id)

    def guild_ids(self):
        result = asyncio.get_running_loop().create_future()
        result.set_result([21])
        return result

    async def guild(self, guild_id):
        raise RuntimeError("broken cache")

    async def current_user(self):
        await asyncio.sleep(0)
        return self.messages[10].author

    def set_component_data(self, custom_id, message_id, data):
        async def store():
            await asyncio.sleep(0)
            self.components[custom_id, message_id] = data
        return store()

    async def get_component_data(self, custom_id, message_id):
        return self.components.get((custom_id, message_id))

    async def remove_component_data(self, custom_id, message_id):
        await asyncio.sleep(0)
        self.components.pop((custom_id, message_id), None)

async def main():
    cache = MyCache()
    errors = []
    previous_hook = sys.unraisablehook
    sys.unraisablehook = errors.append
    try:
        await exercise_cache(cache)
    finally:
        sys.unraisablehook = previous_hook
    assert len(errors) == 1 and str(errors[0].exc_value) == "broken cache"

    gateway = native.GatewayClient("test", 0, cache=cache)
    assert (await gateway.get_user()).id == cache.messages[10].author.id
    default_gateway = native.GatewayClient("test", 0)
    assert default_gateway.cache.current_user() is None
    assert await default_gateway.get_user() is None

asyncio.run(main())
"#,
            Some(&globals),
            None,
        )
        .unwrap_or_else(|err| {
            err.print(py);
            panic!("Python cache integration failed");
        });
    });
}

#[test]
fn login_and_guild_references_use_the_native_client() {
    use pyo3::wrap_pyfunction;

    #[pyfunction]
    fn test_http(port: u16, token: String) -> super::http::PyHttp {
        super::http::PyHttp(
            Http::builder()
                .token(token)
                .base_url(format!("http://127.0.0.1:{port}"))
                .timeout(std::time::Duration::from_secs(5))
                .build(),
        )
    }

    Python::initialize();
    Python::attach(|py| {
        let globals = PyDict::new(py);
        globals.set_item("native", module(py)).unwrap();
        globals
            .set_item("test_http", wrap_pyfunction!(test_http, py).unwrap())
            .unwrap();
        py.run(
            cr#"
import asyncio
import json

async def main():
    requests = []

    async def respond(reader, writer):
        try:
            headers = (await reader.readuntil(b"\r\n\r\n")).decode()
            _, path, _ = headers.splitlines()[0].split()
            requests.append(path)
            status = "200 OK"
            if path == "/users/@me" and "authorization: bot invalid" in headers.lower():
                status, result = "401 Unauthorized", {"message": "Unauthorized"}
            elif path == "/users/@me":
                result = {"id": "40", "username": "bot", "discriminator": "0"}
            elif path == "/users/@me/guilds":
                result = [{"id": "30", "name": "Guild"}]
            else:
                assert path == "/channels/42"
                result = {"id": "42", "type": 2, "guild_id": "30"}
            body = json.dumps(result).encode()
            writer.write(f"HTTP/1.1 {status}\r\nConnection: close\r\nContent-Length: {len(body)}\r\n\r\n".encode() + body)
            await writer.drain()
        finally:
            writer.close()

    server = await asyncio.start_server(respond, "127.0.0.1", 0)
    async with server:
        port = server.sockets[0].getsockname()[1]
        gateway = native.GatewayClient("test", 0, http=test_http(port, "test"))
        assert gateway.authenticated_user is None
        assert (await gateway.login()).id == gateway.authenticated_user.id == gateway.user_id == 40
        assert not gateway.is_ready

        invalid = native.GatewayClient("invalid", 0, http=test_http(port, "invalid"))
        try:
            await invalid.login()
        except native.HTTPException as error:
            assert error.status == 401
        else:
            raise AssertionError("invalid credentials were accepted")
        assert invalid.authenticated_user is None

        partial, = await gateway.http.fetch_my_guilds()
        guild = gateway.guild(30)
        assert partial.reference().id == guild.id == 30
        for model in (partial, guild):
            try:
                model.request_members()
            except native.GatewayException:
                pass  # The object is bound to the gateway, which has no shards yet.
            else:
                raise AssertionError("requested members without a shard")
        voice = guild.voice_channel(42)
        assert (voice.guild_id, voice.id) == (30, 42)
        assert (await voice.fetch()).id == 42
        assert requests == ["/users/@me", "/users/@me", "/users/@me/guilds", "/channels/42"]

asyncio.run(main())
"#,
            Some(&globals),
            None,
        )
        .unwrap_or_else(|err| {
            err.print(py);
            panic!("Python login and object integration failed");
        });
    });
}

#[test]
fn sent_components_wait_for_python_cache() {
    use pyo3::wrap_pyfunction;

    #[pyfunction]
    fn test_http(port: u16) -> super::http::PyHttp {
        super::http::PyHttp(
            Http::builder()
                .token("test".into())
                .base_url(format!("http://127.0.0.1:{port}"))
                .timeout(std::time::Duration::from_secs(5))
                .build(),
        )
    }

    Python::initialize();
    Python::attach(|py| {
        let globals = PyDict::new(py);
        globals.set_item("native", module(py)).unwrap();
        globals
            .set_item("test_http", wrap_pyfunction!(test_http, py).unwrap())
            .unwrap();
        globals.set_item("message_json", MESSAGE).unwrap();
        py.run(
            cr#"
import asyncio
import json

class Cache:
    def __init__(self):
        self.data = {}

    async def set_component_data(self, custom_id, message_id, data):
        await asyncio.sleep(0.01)
        self.data[custom_id, message_id] = data

    async def get_component_data(self, custom_id, message_id):
        return self.data.get((custom_id, message_id))

    def set_modal_data(self, custom_id, user_id, data):
        self.data["modal", custom_id, user_id] = data

    async def get_modal_data(self, custom_id, user_id):
        return self.data.get(("modal", custom_id, user_id))

async def build_data():
    await asyncio.sleep(0)
    return {"selected": 42}

async def main():
    requests = []

    async def respond(reader, writer):
        try:
            headers = (await reader.readuntil(b"\r\n\r\n")).decode()
            lengths = [line.split(":", 1)[1] for line in headers.splitlines()
                       if line.lower().startswith("content-length:")]
            payload = json.loads(await reader.readexactly(int(lengths[0])))
            request_line = headers.splitlines()[0]
            requests.append((request_line, payload))
            if request_line.startswith("POST /interactions/"):
                writer.write(b"HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n")
                await writer.drain()
                return
            message = json.loads(message_json)
            if request_line == "POST /channels/21/threads HTTP/1.1":
                message.update(id="11", channel_id="81", components=payload["message"]["components"])
                response = {"id": "81", "type": 11, "message": message}
            else:
                message["components"] = payload["components"]
                response = message
            body = json.dumps(response).encode()
            writer.write(b"HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Type: application/json\r\n"
                         + f"Content-Length: {len(body)}\r\n\r\n".encode() + body)
            await writer.drain()
        finally:
            writer.close()

    server = await asyncio.start_server(respond, "127.0.0.1", 0)
    async with server:
        cache = Cache()
        gateway = native.GatewayClient("test", 0, cache=cache, http=test_http(server.sockets[0].getsockname()[1]))
        channel = native.Channel.from_dict({"id": "20", "type": 0}, gateway.http)
        button = native.Button(style=1, custom_id="select:42", label="Select", cache_data=lambda: 42)
        item = native.MenuActionItem("Confirm", custom_id="confirm:42", cache_data=build_data)
        menu = native.OverflowMenu([native.OverflowMenuGroup([item])])
        message = await channel._send(components=[native.ActionRow([button, menu])], flags=32768)
        assert cache.data == {("select:42", 10): 42, ("confirm:42", 10): {"selected": 42}}
        request, payload = requests[0]
        assert request == "POST /channels/20/messages HTTP/1.1"
        assert payload["flags"] == 32768
        assert "cache_data" not in repr(payload)
        assert await message.components[0].components[0].get_cached_data() == 42

        # An interaction can still load data when its message omits components.
        original = message.to_dict()
        original["components"] = []
        interaction = native.Interaction.from_dict({
            "id": "60", "application_id": "70", "type": 3, "token": "test", "version": 1,
            "message": original, "data": {"component_type": 26, "custom_id": "confirm:42"},
        }, gateway.http)
        assert isinstance(interaction.component, native.MenuActionItem)
        assert await interaction.component.get_cached_data() == {"selected": 42}

        forum = native.Channel.from_dict({"id": "21", "type": 15, "guild_id": "30"}, gateway.http)
        thread = await forum._create_post("A post", "Hello", components=[native.ActionRow([button])], applied_tags=[50])
        request, payload = requests[1]
        assert request == "POST /channels/21/threads HTTP/1.1"
        assert payload["name"] == "A post" and payload["message"]["content"] == "Hello"
        assert payload["applied_tags"] == ["50"]
        assert thread.guild_id == thread.message.guild_id == 30
        assert await thread.message.components[0].children[0].get_cached_data() == 42
        try:
            await channel._create_post("Wrong channel", "Hello")
        except native.DiscordException:
            assert len(requests) == 2
        else:
            raise AssertionError("create_post accepted a text channel")

        # The interaction reads and replaces the data of its component.
        assert await interaction.get_cached_data() == {"selected": 42}
        await interaction.set_cached_data({"selected": 43})
        assert cache.data["confirm:42", 10] == {"selected": 43}

        # The data of a modal belongs to the user who opened it.
        user = {"id": "5", "username": "u", "discriminator": "0", "global_name": None, "avatar": None}
        def used(kind, **data):
            return native.Interaction.from_dict({
                "id": "61", "application_id": "70", "type": kind, "token": "test", "version": 1,
                "user": user, "data": data,
            }, gateway.http)
        fields = [native.Label("Name", native.TextInput("name"))]
        await used(2, name="open", type=1).send_modal("form:1", "Form", fields, cache_data=build_data)
        assert "cache_data" not in repr(requests[-1][1])
        assert cache.data["modal", "form:1", 5] == {"selected": 42}
        assert await used(5, custom_id="form:1").get_cached_data() == {"selected": 42}
        assert await used(5, custom_id="form:2").get_cached_data() is None
        assert await used(2, name="open", type=1).get_cached_data() is None

asyncio.run(main())
"#,
            Some(&globals),
            None,
        )
        .unwrap_or_else(|err| {
            err.print(py);
            panic!("Python component integration failed");
        });
    });
}

#[test]
fn rate_limiters_control_requests() {
    use pyo3::wrap_pyfunction;

    #[pyfunction]
    fn test_http(port: u16, limiter: Bound<'_, PyAny>) -> super::http::PyHttp {
        super::http::PyHttp(
            Http::builder()
                .token("test".into())
                .base_url(format!("http://127.0.0.1:{port}"))
                .timeout(std::time::Duration::from_secs(5))
                .rate_limiter(super::ratelimit::to_limiter(&limiter))
                .build(),
        )
    }

    Python::initialize();
    Python::attach(|py| {
        let globals = PyDict::new(py);
        globals.set_item("native", module(py)).unwrap();
        globals
            .set_item("test_http", wrap_pyfunction!(test_http, py).unwrap())
            .unwrap();
        py.run(
            cr#"
import asyncio
import json
import time

class Limiter:
    def __init__(self):
        self.inner = native.MemoryRateLimiter()
        self.calls = []

    async def acquire(self, request):
        self.calls.append(("acquire", request.id, request.route, request.major))
        if request.major == "channels:13":
            raise LookupError("not allowed")
        await self.inner.acquire(request)

    def update(self, request, response):
        self.calls.append(("update", request.id, response.status, response.retry_after))
        self.inner.update(request, response)

    async def release(self, request):
        self.calls.append(("release", request.id))
        self.inner.release(request)

async def main():
    count = 0
    hang = asyncio.Event()

    async def respond(reader, writer):
        nonlocal count
        try:
            _, path, _ = (await reader.readuntil(b"\r\n\r\n")).decode().splitlines()[0].split()
            if path == "/channels/7":
                hang.set()
                await reader.read()
                return
            count += 1
            status, headers, result = "200 OK", "", {"id": "1", "type": 2}
            if path == "/channels/1" and count == 1:
                status, result = "429 Too Many Requests", {"retry_after": 0.3, "global": False}
            elif path == "/channels/2":
                headers = "X-RateLimit-Limit: 1\r\nX-RateLimit-Remaining: 0\r\nX-RateLimit-Reset-After: 0.3\r\nX-RateLimit-Bucket: b\r\n"
            body = json.dumps(result).encode()
            writer.write(f"HTTP/1.1 {status}\r\nConnection: close\r\n{headers}Content-Length: {len(body)}\r\n\r\n".encode() + body)
            await writer.drain()
        finally:
            writer.close()

    async with await asyncio.start_server(respond, "127.0.0.1", 0) as server:
        port = server.sockets[0].getsockname()[1]
        limiter = Limiter()
        http = test_http(port, limiter)
        assert http.rate_limiter is limiter
        assert native.GatewayClient("test", 0, rate_limiter=limiter).http.rate_limiter is limiter
        assert isinstance(native.Http().rate_limiter, native.MemoryRateLimiter)

        start = time.monotonic()
        await http.fetch_channel(1)
        assert time.monotonic() - start >= 0.29
        (_, first, route, major), update, (_, second, *_), _ = limiter.calls
        assert (route, major) == ("GET /channels/{major}", "channels:1")
        assert update == ("update", first, 429, 0.3) and first != second

        limiter.calls.clear()
        try:
            await http.fetch_channel(13)
        except LookupError as error:
            assert str(error) == "not allowed"
        else:
            raise AssertionError("the request was sent")

        task = asyncio.ensure_future(http.fetch_channel(7))
        await hang.wait()
        task.cancel()
        while limiter.calls[-1][0] != "release" or len(limiter.calls) < 4:
            await asyncio.sleep(0.01)
        assert [call[0] for call in limiter.calls] == ["acquire", "release"] * 2

        count = 10
        start = time.monotonic()
        http = test_http(port, native.MemoryRateLimiter())
        await asyncio.gather(*(http.fetch_channel(2) for _ in range(3)))
        assert 0.59 <= time.monotonic() - start < 3
        assert count == 13

        # Without a rate limiter, the client still waits before it tries again.
        count = 0
        start = time.monotonic()
        await test_http(port, object()).fetch_channel(1)
        assert time.monotonic() - start >= 0.29

asyncio.run(main())
"#,
            Some(&globals),
            None,
        )
        .unwrap_or_else(|err| {
            err.print(py);
            panic!("Python rate limiter integration failed");
        });
    });
}

#[cfg(feature = "voice")]
#[test]
fn voice_connections_can_be_subclassed() {
    Python::initialize();
    Python::attach(|py| {
        let globals = PyDict::new(py);
        globals.set_item("native", module(py)).unwrap();
        let server = include_str!("../../python/tests/fake_discord.py");
        let server = std::ffi::CString::new(server).unwrap();
        py.run(&server, Some(&globals), None).unwrap();
        py.run(
            cr#"
import asyncio
import gc
import weakref

class Player(native.VoiceConnection):
    def __init__(self, connection):
        super().__init__(connection)
        self.queue = []

class Broken(native.VoiceConnection):
    def __init__(self, connection):
        raise LookupError("broken player")

async def main():
    async with FakeDiscord() as discord:
        http = native.Http("test", base_url=discord.base_url)
        gateway = native.GatewayClient("test", 0, http=http, compress=False)
        await gateway.start()
        assert (await gateway.next_event())[0] == "READY"
        guild = gateway.guild(30)
        channel = guild.voice_channel(42)

        player = await channel.connect(cls=Player)
        assert type(player) is Player and player.is_connected
        assert repr(player) == "<Player guild_id=30 connected=true>"
        player.queue.append("song")
        del player
        gc.collect()
        player = guild.voice_connection(Player)
        assert player.queue == ["song"] and player.guild_id == 30
        assert gateway.voice_connections == [player]
        # Events are not limited to the object that connect() returned.
        name, data = await player.next_event()
        assert name == "ready" and data["ssrc"] == 7

        # Without a class, it is the same object every time as well.
        connection = await channel.connect()
        assert type(connection) is native.VoiceConnection
        assert guild.voice_connection() is connection
        assert (await guild.voice_connection().next_event())[0] == "ready"
        await until(lambda: not player.is_connected)
        await player.leave()  # It was replaced, so this does nothing.
        assert guild.voice_connection() is connection
        reference = weakref.ref(player)
        del player
        gc.collect()
        assert reference() is None

        await connection.leave()
        assert guild.voice_connection() is None and gateway.voice_connections == []
        await until(lambda: discord.voice_updates == ["42", "42", None])

        try:
            await channel.connect(cls=Broken)
            raise SystemExit("expected LookupError")
        except LookupError:
            pass
        await until(lambda: discord.voice_updates[3:] == ["42", None])
        assert guild.voice_connection() is None

        # A connection that ended is not returned.
        connection = await channel.connect(cls=Player)
        connection.disconnect()
        await until(lambda: guild.voice_connection() is None)
        gateway.close()

asyncio.run(main())
"#,
            Some(&globals),
            None,
        )
        .unwrap_or_else(|err| {
            err.print(py);
            panic!("voice connections failed");
        });
    });
}

/// Encrypts an RTP packet like the voice server of the tests.
#[cfg(feature = "voice")]
#[pyfunction]
fn voice_packet(ssrc: u32, sequence: u16, timestamp: u32, opus: Vec<u8>) -> Vec<u8> {
    use crate::internal::voice::{Cipher, EncryptionMode, rtp::RtpHeader};

    let cipher = Cipher::new(&EncryptionMode::AeadXChaCha20Poly1305Rtpsize, &[1; 32]).unwrap();
    let header = RtpHeader::build(sequence, timestamp, ssrc);
    cipher
        .encrypt_packet(&header, &opus, sequence.into())
        .unwrap()
}

/// Returns Opus frames with a tone.
#[cfg(feature = "voice")]
#[pyfunction]
fn opus_tone(count: usize) -> Vec<Vec<u8>> {
    let mut encoder =
        opus_pure::OpusEncoder::new(48_000, 2, opus_pure::Application::Audio).unwrap();
    (0..count)
        .map(|frame| {
            let pcm: Vec<i16> = (0..960)
                .flat_map(|i| {
                    let time = (frame * 960 + i) as f32 / 48_000.0;
                    [((time * 440.0 * std::f32::consts::TAU).sin() * 8000.0) as i16; 2]
                })
                .collect();
            let mut packet = vec![0; opus_pure::MAX_PACKET_BYTES];
            let size = encoder.encode_s16(&pcm, 960, &mut packet).unwrap();
            packet.truncate(size);
            packet
        })
        .collect()
}

#[cfg(feature = "voice")]
#[test]
fn voice_connections_can_be_recorded() {
    Python::initialize();
    Python::attach(|py| {
        let globals = PyDict::new(py);
        globals.set_item("native", module(py)).unwrap();
        globals
            .set_item("voice_packet", wrap_pyfunction!(voice_packet, py).unwrap())
            .unwrap();
        globals
            .set_item("opus_tone", wrap_pyfunction!(opus_tone, py).unwrap())
            .unwrap();
        globals
            .set_item(
                "package",
                concat!(env!("CARGO_MANIFEST_DIR"), "/python").to_owned(),
            )
            .unwrap();
        let server = include_str!("../../python/tests/fake_discord.py");
        let server = std::ffi::CString::new(server).unwrap();
        py.run(&server, Some(&globals), None).unwrap();
        py.run(
            cr#"
import array
import asyncio
import importlib.metadata
import io
import sys
import wave

# The sinks are written in Python. They use the module of this test.
version = importlib.metadata.version
importlib.metadata.version = lambda name: "0.0.0" if name == "rcrd" else version(name)
sys.modules["rcrd._rcrd"] = native
sys.path.insert(0, package)
import rcrd

def loudness(pcm):
    samples = array.array("h", pcm)
    return (sum(s * s for s in samples) / max(len(samples), 1)) ** 0.5

class Live(rcrd.AudioSink):
    def __init__(self):
        self.calls = []
        self.frames = []

    async def on_start(self):
        self.calls.append("start")

    async def on_ssrc(self, user_id, ssrc):
        self.calls.append(("ssrc", user_id, ssrc))

    async def on_user_connect(self, user):
        self.calls.append(("connect", user.id))

    async def on_speaking_start(self, user):
        self.calls.append(("speaking", user.username))

    async def on_speaking_stop(self, user):
        self.calls.append("silent")

    async def on_audio(self, frame):
        self.frames.append(frame)

    async def on_stop(self):
        self.calls.append("stop")

async def main():
    frames = opus_tone(50)
    async with FakeDiscord() as discord:
        http = native.Http("test", base_url=discord.base_url)
        gateway = native.GatewayClient("test", 0, http=http, compress=False)
        await gateway.start()
        assert (await gateway.next_event())[0] == "READY"
        channel = gateway.guild(30).voice_channel(42)

        def speak(start, stop, ssrc=9):
            for i in range(start, stop):
                discord.send_audio(voice_packet(ssrc, (65530 + i) % 65536, i * 960, frames[i]))

        connection = await channel.connect()
        assert connection.sink is None
        speak(0, 3)  # Nothing is recorded yet.
        await asyncio.sleep(0.1)
        sink = Live()
        await connection.start_recording(sink)
        assert connection.sink is sink and sink.connection is connection
        for other, error in ((Live(), rcrd.ClientException), (object(), TypeError)):
            try:
                await connection.start_recording(other)
                raise SystemExit("expected an error")
            except error:
                pass
        # The client sends silence first, which some voice servers wait for.
        await until(lambda: discord.audio.packets >= 5)

        # The first packets arrive before the user is known, and two are in the wrong order.
        speak(3, 5)
        speak(6, 7)
        speak(5, 6)
        await asyncio.sleep(0.05)
        assert not sink.frames
        discord.voice_socket.send(11, {"user_ids": ["40"]}, seq=1)
        discord.voice_socket.send(5, {"speaking": 1, "ssrc": 9, "user_id": "40"}, seq=2)
        speak(7, 20)
        await until(lambda: len(sink.frames) == 17)
        assert [f.opus for f in sink.frames] == frames[3:20]
        assert all(f.user_id == 40 and f.ssrc == 9 and f.duration == 0.02 for f in sink.frames)
        assert [f.sequence for f in sink.frames][:5] == [65533, 65534, 65535, 0, 1]
        assert abs(sink.frames[-1].time - sink.frames[0].time - 16 * 0.02) < 0.001
        assert len(sink.frames[-1].pcm) == 960 * 4 and loudness(sink.frames[-1].pcm) > 4000
        assert connection.user_for_ssrc(9) == 40
        await until(lambda: sink.calls[-1] == "silent")
        assert sink.calls == ["start", ("connect", 40), ("ssrc", 40, 9), ("speaking", "bot"), "silent"]
        assert await connection.stop_recording() is sink
        assert sink.calls[-1] == "stop" and connection.sink is None and sink.connection is None
        try:
            await connection.stop_recording()
            raise SystemExit("expected ClientException")
        except rcrd.ClientException:
            pass
        speak(20, 22)
        await asyncio.sleep(0.05)

        # Known users are still known to the next sink, which continues after a move.
        sink = rcrd.WAVSink(keep_silence=False)
        await connection.start_recording(sink)
        await asyncio.sleep(0.1)
        speak(22, 30)
        await until(lambda: sink.users == [40])
        await asyncio.sleep(0.1)
        old = discord.voice_socket
        discord.send_state("43")
        old.close(4014)
        await asyncio.sleep(0.05)
        discord.send_server("new")
        await until(lambda: discord.voice_socket is not old and connection.is_connected)
        while (event := await connection.next_event())[0] != "reconnecting":
            pass
        assert (await connection.next_event())[0] == "ready"
        assert connection.user_for_ssrc(9) is None
        discord.voice_socket.send(5, {"speaking": 1, "ssrc": 10, "user_id": "40"}, seq=1)
        await until(lambda: connection.user_for_ssrc(10) == 40)
        speak(30, 40, ssrc=10)
        await asyncio.sleep(0.1)

        # Leaving ends the recording, but the audio is still there.
        ended = asyncio.Event()

        @sink.event
        async def on_stop():
            ended.set()

        await connection.leave()
        await asyncio.wait_for(ended.wait(), 5)
        await until(lambda: connection.sink is None)
        with wave.open(io.BytesIO(await sink.get_audio(40))) as file:
            assert (file.getframerate(), file.getnchannels(), file.getsampwidth()) == (48000, 2, 2)
            assert file.getnframes() == 18 * 960, file.getnframes()
            assert loudness(file.readframes(file.getnframes())) > 4000
        try:
            await connection.start_recording(sink)
            raise SystemExit("expected GatewayException")
        except rcrd.GatewayException:
            pass

        # Nothing would be received.
        connection = await channel.connect(self_deaf=True)
        try:
            await connection.start_recording(sink)
            raise SystemExit("expected GatewayException")
        except rcrd.GatewayException as error:
            assert "deafened" in str(error)
        discord.send_state("42", self_deaf=False)
        for _ in range(100):
            try:
                await connection.start_recording(sink)
                break
            except rcrd.GatewayException:
                await asyncio.sleep(0.01)
        assert connection.sink is sink
        await connection.leave()
        gateway.close()

asyncio.run(main())
"#,
            Some(&globals),
            None,
        )
        .unwrap_or_else(|err| {
            err.print(py);
            panic!("recording failed");
        });
    });
}
