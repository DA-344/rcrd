import asyncio
import datetime
import tempfile
import unittest
from pathlib import Path
from typing import Any

import rcrd

USER = {"id": "1", "username": "u", "discriminator": "0"}


class Files:
    """A local server that returns the same file for every request."""

    async def __aenter__(self) -> str:
        self.server = await asyncio.start_server(self.answer, "127.0.0.1", 0)
        host, port = self.server.sockets[0].getsockname()
        return f"http://{host}:{port}"

    async def __aexit__(self, *_: object) -> None:
        self.server.close()

    async def answer(
        self, reader: asyncio.StreamReader, writer: asyncio.StreamWriter
    ) -> None:
        request = await reader.readuntil(b"\r\n\r\n")
        found = b"missing" not in request.split(b"\r\n")[0]
        status, body = ("200 OK", b"data") if found else ("404 Not Found", b"")
        head = f"HTTP/1.1 {status}\r\ncontent-length: {len(body)}\r\nconnection: close\r\n\r\n"
        writer.write(head.encode() + body)
        await writer.drain()
        writer.close()


def attachment(url: str, http: rcrd.Http | None = None) -> rcrd.Attachment:
    data: dict[str, Any] = {
        "id": "5",
        "filename": "a.txt",
        "content_type": "text/plain",
        "size": 4,
        "url": url,
        "proxy_url": url,
    }
    return rcrd.Attachment.from_dict(data, http)


class AssetTests(unittest.IsolatedAsyncioTestCase):
    def test_images_of_models(self):
        guild = rcrd.PartialGuild.from_dict({"id": "3", "name": "g", "icon": "a_i"})
        assert guild.icon is not None
        self.assertEqual((guild.icon.key, guild.icon.animated), ("a_i", True))
        self.assertEqual((guild.icon.size, guild.icon.format), (1024, "webp"))
        still = guild.icon.replace(format="png", size=64)
        self.assertEqual(
            str(still), "https://cdn.discordapp.com/icons/3/a_i.png?size=64"
        )
        self.assertIsNone(guild.banner)
        self.assertEqual(guild.to_dict()["icon"], "a_i")
        self.assertFalse(hasattr(guild, "icon_hash"))

        group = rcrd.Channel.from_dict({"id": "4", "type": 3, "icon": "i"})
        assert group.icon is not None
        self.assertIn("/channel-icons/4/i.png", group.icon.url)

    async def test_images_need_a_client(self):
        avatar = rcrd.User.from_dict(USER).display_avatar
        with self.assertRaises(rcrd.ClientException):
            await avatar.read()

    async def test_downloads(self):
        http = rcrd.Http("token")
        async with Files() as base:
            file = attachment(f"{base}/a.txt", http)
            self.assertEqual(await file.read(), b"data")
            upload = await file.to_file()
            self.assertIsInstance(upload, rcrd.File)
            self.assertEqual(upload.filename, "a.txt")
            with tempfile.TemporaryDirectory() as folder:
                path = Path(folder, "saved.txt")
                self.assertEqual(await file.save(path), 4)
                self.assertEqual(path.read_bytes(), b"data")

            message = {
                "id": "7",
                "channel_id": "42",
                "timestamp": "2020-01-01T00:00:00Z",
                "author": USER,
                "attachments": [file.to_dict()],
            }
            nested = rcrd.Message.from_dict(message, http).attachments[0]
            self.assertEqual(await nested.read(), b"data")

            data = {"url": f"{base}/k.webp?size=64", "key": "k", "animated": False}
            image = rcrd.Asset.from_dict(data, http)
            self.assertEqual((await image.to_file()).filename, "k.webp")
            self.assertEqual(
                await image.to_data_uri(), "data:image/png;base64,ZGF0YQ=="
            )

            with self.assertRaises(rcrd.HTTPException) as caught:
                await attachment(f"{base}/missing", http).read()
            self.assertEqual(caught.exception.status, 404)


class AttachmentTests(unittest.TestCase):
    def test_signed_url(self):
        file = attachment(
            "https://cdn.discordapp.com/attachments/1/2/a.png?ex=65d903de&is=65c68ede&hm=2481f3&"
        )
        issued_at = datetime.datetime.fromtimestamp(0x65C68EDE, datetime.UTC)
        self.assertEqual(file.issued_at, issued_at)
        self.assertEqual(file.expires_at, issued_at + datetime.timedelta(days=14))
        self.assertEqual(file.signature, "2481f3")
        self.assertTrue(file.is_expired())

    def test_unsigned_url(self):
        file = attachment("https://cdn.discordapp.com/attachments/1/2/a.png")
        self.assertEqual(
            (file.issued_at, file.expires_at, file.signature), (None, None, None)
        )
        self.assertFalse(file.is_expired())


if __name__ == "__main__":
    unittest.main()
