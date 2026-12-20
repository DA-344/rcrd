"""A bundle, which is a class that holds commands and listeners. See main.py."""

from collections import Counter

import rcrd


# The settings apply to every command in the bundle that does not have its own.
class Moderation(
    rcrd.Bundle,
    default_member_permissions=rcrd.Permissions.KICK_MEMBERS,
    contexts=[rcrd.InteractionContextType.GUILD],
):
    def __init__(self) -> None:
        self.usage: Counter[str] = Counter()

    # The decorators are the ones of rcrd, because there is no client here.
    mod = rcrd.Group("mod", "Moderation commands.")

    @mod.command()
    async def kick(
        self,
        interaction: rcrd.Interaction,
        member: rcrd.Member,
        reason: str = "No reason given",
    ) -> None:
        """Kicks a member from the server."""
        await member.kick(reason=reason)
        await interaction.respond(f"Kicked {member.display_name}.", ephemeral=True)

    # This can be used with /mod uses and !mod uses.
    @mod.duet()
    async def uses(self, ctx: rcrd.Context) -> None:
        """Shows how often the moderation commands were used."""
        lines = [f"{name}: {count}" for name, count in self.usage.most_common()]
        await ctx.respond("\n".join(lines))

    # Checks and hooks in a bundle only apply to its commands.
    @rcrd.before_invoke
    def count_use(self, ctx: rcrd.Context) -> None:
        self.usage[ctx.command.qualified_name] += 1

    # Handles the exceptions of commands that do not have their own error handler. The first
    # parameter is what the command receives, so a Context for duets.
    @rcrd.error_handler
    async def on_failure(
        self, target: rcrd.Interaction | rcrd.Context, error: Exception
    ) -> None:
        if not isinstance(error, rcrd.HTTPException):
            raise error
        await target.respond(f"Discord did not allow this: {error}", ephemeral=True)

    @rcrd.event
    async def on_member_join(self, member: rcrd.Member) -> None:
        print(f"{member.display_name} joined")


def load(client: rcrd.Client) -> None:
    client.add(Moderation())
