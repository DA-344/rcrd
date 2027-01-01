"""A local server with the parts of Discord that are needed to join voice channels.

It is also used by the tests in ``src/python/tests.rs``, so it must not import the library.
"""

import asyncio
import base64
import hashlib
import json
import struct
from typing import Any

USER = {"id": "40", "username": "bot", "discriminator": "0"}


class Socket:
    """The server's side of a websocket that only has short text messages."""

    def __init__(self, reader, writer):
        self.reader = reader
        self.writer = writer

    @classmethod
    async def accept(cls, reader, writer, headers):
        key = headers["sec-websocket-key"] + "258EAFA5-E914-47DA-95CA-C5AB0DC85B11"
        accept = base64.b64encode(hashlib.sha1(key.encode()).digest()).decode()
        writer.write(
            "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n"
            f"Sec-WebSocket-Accept: {accept}\r\n\r\n".encode()
        )
        return cls(reader, writer)

    def send(self, op, data, **extra):
        text = json.dumps({"op": op, "d": data, **extra}).encode()
        size = (
            bytes([len(text)])
            if len(text) < 126
            else b"\x7e" + struct.pack(">H", len(text))
        )
        self.writer.write(b"\x81" + size + text)

    def close(self, code):
        self.writer.write(b"\x88\x02" + struct.pack(">H", code))

    async def receive(self):
        """Returns the next JSON message, or None if the connection was closed."""
        while True:
            try:
                first, size = await self.reader.readexactly(2)
                size &= 0x7F
                if size == 126:
                    (size,) = struct.unpack(">H", await self.reader.readexactly(2))
                mask = await self.reader.readexactly(4)
                data = await self.reader.readexactly(size)
            except (asyncio.IncompleteReadError, ConnectionError):
                return None
            if first & 0x0F == 8:
                return None
            if first & 0x0F == 1:
                return json.loads(bytes(b ^ mask[i % 4] for i, b in enumerate(data)))


class IpDiscovery(asyncio.DatagramProtocol):
    address: Any = None
    packets = 0

    def connection_made(self, transport):
        self.transport = transport

    def datagram_received(self, data, addr):
        self.address = addr
        if data[0] == 0x80:
            self.packets += 1
        if data[:2] == b"\x00\x01":
            address = addr[0].encode().ljust(64, b"\0")
            reply = b"\x00\x02" + data[2:8] + address + struct.pack(">H", addr[1])
            self.transport.sendto(reply, addr)


class FakeDiscord:
    """Answers the requests of a client, and lets it join voice channels.

    ``voice_updates`` has the channel ID of every voice state that the client sent, and
    ``voice_socket`` is the last connection to the voice server.
    """

    def __init__(self):
        self.voice_updates = []
        self.sequence = 0
        self.gateway: Any = None
        self.voice_socket: Any = None
        self.tasks = set()
        self.writers = []

    async def __aenter__(self):
        self.server = await asyncio.start_server(self.handle, "127.0.0.1", 0)
        self.voice = await asyncio.start_server(self.handle_voice, "127.0.0.1", 0)
        (
            self.udp,
            self.audio,
        ) = await asyncio.get_running_loop().create_datagram_endpoint(
            IpDiscovery, local_addr=("127.0.0.1", 0)
        )
        self.address = f"127.0.0.1:{self.server.sockets[0].getsockname()[1]}"
        self.endpoint = f"ws://127.0.0.1:{self.voice.sockets[0].getsockname()[1]}"
        self.base_url = f"http://{self.address}"
        return self

    async def __aexit__(self, *_):
        self.server.close()
        self.voice.close()
        self.udp.close()
        for writer in self.writers:
            writer.close()

    async def read_request(self, reader, writer):
        self.writers.append(writer)
        head = (await reader.readuntil(b"\r\n\r\n")).decode().split("\r\n")
        headers = dict(line.lower().split(": ", 1) for line in head[1:] if line)
        # The key is case-sensitive.
        for line in head[1:]:
            if line.lower().startswith("sec-websocket-key"):
                headers["sec-websocket-key"] = line.split(": ", 1)[1]
        return head[0].split()[1], headers

    async def handle(self, reader, writer):
        path, headers = await self.read_request(reader, writer)
        if "sec-websocket-key" in headers:
            await self.run_gateway(await Socket.accept(reader, writer, headers))
            return
        result = USER
        if path == "/gateway/bot":
            limit = {
                "total": 9,
                "remaining": 9,
                "reset_after": 0,
                "max_concurrency": 1,
            }
            result = {
                "url": f"ws://{self.address}",
                "shards": 1,
                "session_start_limit": limit,
            }
        elif "/members/" in path:
            result = {"user": USER, "roles": [], "deaf": False, "mute": False}
        body = json.dumps(result).encode()
        writer.write(
            f"HTTP/1.1 200 OK\r\nContent-Length: {len(body)}\r\nConnection: close\r\n\r\n".encode()
            + body
        )
        await writer.drain()
        writer.close()

    def dispatch(self, name, data):
        self.sequence += 1
        self.gateway.send(0, data, s=self.sequence, t=name)

    def send_state(self, channel_id, session_id="session", **changes):
        state = {
            "guild_id": "30",
            "channel_id": channel_id,
            "user_id": "40",
            "session_id": session_id,
            "deaf": False,
            "mute": False,
            "self_deaf": False,
            "self_mute": False,
            "self_video": False,
            "suppress": False,
            "request_to_speak_timestamp": None,
            **changes,
        }
        self.dispatch("VOICE_STATE_UPDATE", state)

    def send_server(self, token="token", endpoint=None):
        server = {
            "guild_id": "30",
            "token": token,
            "endpoint": self.endpoint if endpoint is None else endpoint or None,
        }
        self.dispatch("VOICE_SERVER_UPDATE", server)

    def send_audio(self, packet):
        """Sends a packet to the last client that used the voice server."""
        self.udp.sendto(packet, self.audio.address)

    async def run_gateway(self, socket):
        self.gateway = socket
        socket.send(10, {"heartbeat_interval": 60000})
        while (message := await socket.receive()) is not None:
            if message["op"] == 1:
                socket.send(11, None)
            elif message["op"] == 2:
                ready = {
                    "v": 10,
                    "user": USER,
                    "guilds": [{"id": "30", "unavailable": True}],
                    "session_id": "gateway",
                    "resume_gateway_url": f"ws://{self.address}",
                    "application": {"id": "50"},
                }
                self.dispatch("READY", ready)
            elif message["op"] == 4:
                channel_id = message["d"]["channel_id"]
                self.voice_updates.append(channel_id)
                self.send_state(channel_id)
                if channel_id is not None:
                    self.send_server()

    async def handle_voice(self, reader, writer):
        _, headers = await self.read_request(reader, writer)
        socket = await Socket.accept(reader, writer, headers)
        self.voice_socket = socket
        socket.send(8, {"heartbeat_interval": 60000, "v": 8})
        mode = "aead_xchacha20_poly1305_rtpsize"
        while (message := await socket.receive()) is not None:
            if message["op"] == 0:
                ip, port = self.udp.get_extra_info("sockname")
                socket.send(2, {"ssrc": 7, "ip": ip, "port": port, "modes": [mode]})
            elif message["op"] == 1:
                session = {
                    "mode": mode,
                    "secret_key": [1] * 32,
                    "dave_protocol_version": 0,
                }
                socket.send(4, session)


async def until(condition):
    """Waits until a condition is true, for things that happen in another thread."""
    async with asyncio.timeout(5):
        while not condition():
            await asyncio.sleep(0.005)
