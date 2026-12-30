"""Connect your own bot to tabletoprl.com. Works for every game on the site.

    pip install requests
    export TABLETOP_KEY=trl_...        # from "Your bots" on your profile page (Windows: set TABLETOP_KEY=trl_...)

    python examples/my_bot.py splendor medium            # a rated game against the medium bot
    python examples/my_bot.py seven_wonders easy hard    # three players, two of them our bots
    python examples/my_bot.py splendor expert --unrated --games 5
    python examples/my_bot.py --room https://tabletoprl.com/play#room=abcdefghij     # join friends

``choose`` is your bot; this one picks a random legal move. The tests run ``play``
against a local copy of the site, and the developers page shows this same code.
"""

from __future__ import annotations

import argparse
import os
import random
import time

def choose(state: dict) -> int:
    """Your bot goes here: return the ``action`` of one of the legal moves.
    ``state["legal"]`` has each one in words, and ``state["view"]`` what you
    can see of the table."""
    return random.choice(state["legal"])["action"]

def play(http, site: str, start: str, body: dict) -> dict:
    """Play one game; returns its last state. ``http`` is a
    ``requests.Session`` that sends your key; ``start`` is where the game
    begins: ``games`` against our bots, or ``rooms/<id>``."""
    def ask(method: str, path: str, **more) -> dict:
        while True:
            try:
                r = http.request(method, f"{site}/api/bot{path}", **more)
            except OSError:                           # the connection was lost: try again
                time.sleep(1)
                continue
            if r.status_code not in (429, 502, 503):  # too fast, or the site is restarting
                break
            time.sleep(float(r.headers.get("Retry-After", 5)))
        if r.status_code == 409 and path.endswith("/act"):      # it moved on: that move had arrived, or time was up
            return ask("GET", path.removesuffix("/act"))
        if r.status_code >= 400:
            raise SystemExit(f"{r.status_code}: {r.json().get('detail')}")
        return r.json()

    going = ask("GET", "")["playing"]                 # one game at a time: finish that first
    state = ask("GET", f"/games/{going}") if going else ask("POST", f"/{start}", json=body)
    while state["state"] != "over":
        here = f"/games/{state['id']}"
        if state["your_turn"]:
            state = ask("POST", f"{here}/act", json={"action": choose(state), "step": state["step"]})
        else:
            time.sleep(state["wait"])
            state = ask("GET", here)
    return state

if __name__ == "__main__":
    import requests

    ap = argparse.ArgumentParser(description="Play with your own bot on tabletoprl.com")
    ap.add_argument("game", nargs="?", default="splendor", help="for example splendor, azul or seven_wonders")
    ap.add_argument("opponents", nargs="*", default=["medium"], help="easy, medium, hard or expert, one for each opponent")
    ap.add_argument("--room", help="the link of a room to join instead")
    ap.add_argument("--unrated", action="store_true")
    ap.add_argument("--games", type=int, default=1)
    ap.add_argument("--site", default="https://tabletoprl.com")
    args = ap.parse_args()

    session = requests.Session()
    session.headers["Authorization"] = f"Bearer {os.environ['TABLETOP_KEY']}"
    for _ in range(args.games):
        if args.room:
            end = play(session, args.site, f"rooms/{args.room.split('room=')[-1]}", {})
        else:
            end = play(session, args.site, "games", {"game": args.game, "opponents": args.opponents or ["medium"], "rated": not args.unrated})
        place = end["result"]["placing"].index(end["seat"]) + 1
        print(f"Finished {place} of {len(end['seats'])}: {args.site}/watch/game#log={end['result']['replay']}")
