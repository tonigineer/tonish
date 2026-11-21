"""Connects to Proton VPN through Proton's own library, which the GTK app
is built on, with the session the app keeps in the keyring: tonish runs it
for a click, and never sees a key or a token.

    proton_helper.py connect fastest | <country code> | <server, as DE#775>
    proton_helper.py disconnect

What failed goes to stderr, its last line for the panel.
"""

import asyncio
import os
import sys

from proton.vpn.connection.enum import ConnectionStateEnum
from proton.vpn.core.api import ProtonVPNAPI
from proton.vpn.core.session_holder import ClientTypeMetadata


class Waiter:
    """Wakes the loop at each state the connection reaches, from whichever
    thread NetworkManager's client tells of it on."""

    def __init__(self, loop):
        self.loop = loop
        self.state = None
        self.changed = asyncio.Event()

    def status_update(self, state):
        self.loop.call_soon_threadsafe(self._set, state.type)

    def _set(self, state):
        self.state = state
        self.changed.set()

    async def until(self, wanted, seconds):
        async with asyncio.timeout(seconds):
            while self.state not in wanted:
                await self.changed.wait()
                self.changed.clear()
        return self.state


async def main(args):
    api = ProtonVPNAPI(ClientTypeMetadata(type="gui"))
    if not api.is_user_logged_in():
        raise SystemExit("Not logged in: log in once in Proton's app")
    # Loads the VPN session where it is not, and renews the certificate
    # the key is good for where it ran out, or soon will.
    await api.refresher.update_certificate_if_necessary()
    connector = await api.get_vpn_connector()
    waiter = Waiter(asyncio.get_running_loop())
    connector.register(waiter)
    if args[0] == "disconnect":
        if connector.is_connection_active:
            await connector.disconnect()
            await waiter.until({ConnectionStateEnum.DISCONNECTED}, 30)
        return
    what = args[1] if len(args) > 1 else "fastest"
    servers = api.server_list
    if what == "fastest":
        server = servers.get_fastest()
    elif "#" in what:
        server = servers.get_by_name(what)
    else:
        server = servers.get_fastest_in_country(what)
    settings = await api.load_settings()
    vpn_server = connector.get_vpn_server(server, api.client_config)
    await connector.connect(vpn_server, protocol=settings.protocol)
    state = await waiter.until(
        {ConnectionStateEnum.CONNECTED, ConnectionStateEnum.ERROR}, 45
    )
    if state == ConnectionStateEnum.ERROR:
        raise SystemExit(f"Could not connect to {server.name}")
    print(server.name)


if __name__ == "__main__":
    code = 0
    try:
        asyncio.run(main(sys.argv[1:] or ["connect"]))
    except SystemExit as e:
        if e.code not in (None, 0):
            print(e.code, file=sys.stderr)
            code = 1
    except TimeoutError:
        print("Proton did not answer in time", file=sys.stderr)
        code = 1
    except Exception as e:  # noqa: BLE001
        print(f"{type(e).__name__}: {e}", file=sys.stderr)
        code = 1
    sys.stdout.flush()
    sys.stderr.flush()
    # NetworkManager's client keeps a thread of its own, which would hold
    # the process open.
    os._exit(code)
