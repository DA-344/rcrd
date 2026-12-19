"""The smallest useful bot: connect, listen to events and answer messages.

This example reads the content of messages, so "Message Content Intent" must be enabled
for your bot in the Discord developer portal (Bot > Privileged Gateway Intents).
"""

import os

import rcrd

# Intents tell Discord which events the bot wants to receive.
# default_intents() has everything except the privileged ones. Use | to add more.
intents = rcrd.default_intents() | rcrd.Intents.MESSAGE_CONTENT

client = rcrd.Client(intents=intents)


# @client.event picks the event from the function's name: on_<name of the event>.
# READY is sent once the bot has connected.
@client.event
async def on_ready(ready: rcrd.Ready) -> None:
    print(f"Logged in as {ready.user.username} (ID: {ready.user.id})")


# Every listener receives one argument: the data of the event.
@client.event
async def on_message(message: rcrd.Message) -> None:
    # Ignore bots, including this one. Otherwise the bot could end up answering itself.
    if message.author.bot:
        return

    if message.content == "!ping":
        # reply() answers a message. mention_author=False does not notify its author.
        await message.reply("pong", mention_author=False)

    elif message.content == "!wave":
        # react() adds a reaction to the message.
        await message.react("👋")


# @client.listen takes the name of the event instead, so the function can have any name.
# An event can have as many listeners as you want.
@client.listen("MESSAGE_DELETE")
async def log_deleted_message(deleted: rcrd.MessageDelete) -> None:
    print(f"Message {deleted.id} was deleted")


# on_error is special: it is called when one of your listeners raises an exception.
# Without it, the library logs the exception for you.
@client.event
async def on_error(event: str, error: BaseException) -> None:
    print(f"Something went wrong in {event}: {error!r}")


# run() connects the bot and blocks until it is stopped with Ctrl+C.
# Keep the token out of your code: anyone who has it can control your bot.
client.run(os.environ["DISCORD_TOKEN"])
