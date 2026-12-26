import base64
import fcntl
import json
import os
import select
import socket
import subprocess
import sys
import time

FLOOR = 2.0
QUIET = 1.0
LONGEST = 12.0
STUCK = 5.0
LOOK = 0.2
OVER = 50.0
CLOSE = 64
ENDLESS = ("EventSource", "WebSocket", "Media", "Ping")
STATE = """(() => {
  const text = document.documentElement ? document.documentElement.outerHTML : "";
  let hash = 0;
  for (let at = 0; at < text.length; at += 1) hash = (hash * 31 + text.charCodeAt(at)) | 0;
  const ends = (each) => each.effect && Number.isFinite(each.effect.getComputedTiming().endTime);
  const moving = document.getAnimations().some((each) => each.playState === "running" && ends(each));
  return JSON.stringify([document.readyState, text.length, hash, document.fonts.status, moving]);
})()"""

port, path, size = sys.argv[1:4]
width, height = (int(side) for side in size.split(","))


def refuse(status, why):
    print(why)
    sys.exit(status)


def apart(end):
    moved = fcntl.fcntl(end, fcntl.F_DUPFD, 10)
    os.close(end)
    return moved


class Browser:
    def __init__(self):
        reads, self.to = (apart(end) for end in os.pipe())
        self.source, writes = (apart(end) for end in os.pipe())
        self.count = 0
        self.held = b""
        self.asked = {}
        self.session = None
        self.until = time.monotonic() + OVER
        words = ["chromium", "--headless", "--no-sandbox", "--disable-gpu", "--disable-dev-shm-usage"]
        words += ["--hide-scrollbars", "--remote-debugging-pipe", f"--window-size={width},{height}", "about:blank"]

        def joined():
            os.dup2(reads, 3)
            os.dup2(writes, 4)

        with open("/tmp/said", "wb") as said:
            quiet = {"stdin": subprocess.DEVNULL, "stdout": subprocess.DEVNULL, "stderr": said}
            subprocess.Popen(words, close_fds=False, preexec_fn=joined, **quiet)
        os.close(reads)
        os.close(writes)

    def heard(self, wait):
        until = min(time.monotonic() + wait, self.until)
        while b"\0" not in self.held:
            left = until - time.monotonic()
            if left <= 0 or not select.select([self.source], [], [], left)[0]:
                if time.monotonic() >= self.until:
                    raise TimeoutError("it took too long")
                return None
            piece = os.read(self.source, 1 << 20)
            if not piece:
                raise EOFError("it ended early")
            self.held += piece
        line, self.held = self.held.split(b"\0", 1)
        told = json.loads(line)
        self.noted(told.get("method"), told.get("params") or {})
        return told

    def noted(self, method, given):
        one = given.get("requestId")
        if method == "Network.requestWillBeSent" and given.get("type") not in ENDLESS:
            self.asked[one] = time.monotonic()
        elif method in ("Network.loadingFinished", "Network.loadingFailed"):
            self.asked.pop(one, None)

    def ask(self, method, **given):
        self.count += 1
        asked = {"id": self.count, "method": method, "params": given}
        if self.session:
            asked["sessionId"] = self.session
        said = json.dumps(asked).encode() + b"\0"
        while said:
            said = said[os.write(self.to, said) :]
        while True:
            told = self.heard(OVER)
            if told and told.get("id") == self.count:
                if "error" in told:
                    raise ValueError(told["error"].get("message", "it refused"))
                return told["result"]

    def opened(self):
        target = self.ask("Target.createTarget", url="about:blank")["targetId"]
        self.session = self.ask("Target.attachToTarget", targetId=target, flatten=True)["sessionId"]
        self.ask("Page.enable")
        self.ask("Network.enable")
        shape = {"width": width, "height": height, "deviceScaleFactor": 1, "mobile": False}
        self.ask("Emulation.setDeviceMetricsOverride", **shape)

    def goes(self, address):
        self.asked.clear()
        why = self.ask("Page.navigate", url=address).get("errorText")
        if why:
            raise ValueError(why)

    def state(self):
        try:
            return json.loads(self.ask("Runtime.evaluate", expression=STATE)["result"]["value"])
        except (KeyError, ValueError):
            return None

    def busy(self, now):
        return any(now - since < STUCK for since in self.asked.values())

    def settles(self):
        began = since = time.monotonic()
        ready = last = None
        while time.monotonic() - began < LONGEST:
            state, now = self.state(), time.monotonic()
            done = state and state[0] == "complete"
            ready = (ready or now) if done else None
            still = done and state == last and state[3] == "loaded" and not state[4]
            if not still or self.busy(now):
                since = now
            last = state
            if ready and now - ready >= FLOOR and now - since >= QUIET:
                return
            pause = now + LOOK
            while time.monotonic() < pause:
                self.heard(pause - time.monotonic())

    def shot(self):
        return base64.b64decode(self.ask("Page.captureScreenshot", format="png")["data"])


try:
    socket.create_connection(("127.0.0.1", int(port)), 5).close()
except OSError:
    refuse(3, f"nothing answers on port {port} of the prototype; serve it there first")
try:
    browser = Browser()
    browser.opened()
    empty = browser.shot()
    browser.goes(f"http://127.0.0.1:{port}{path}")
    browser.settles()
    page = browser.shot()
except (OSError, EOFError, ValueError, KeyError) as error:
    with open("/tmp/said", encoding="utf-8", errors="replace") as said:
        lines = said.read().strip().splitlines() if isinstance(error, (EOFError, BrokenPipeError)) else []
    refuse(4, f"the browser took no picture: {lines[-1] if lines else error}")
if len(page) <= len(empty) + CLOSE:
    refuse(5, "the page is blank: it drew one flat color")
sys.stdout.buffer.write(page)
