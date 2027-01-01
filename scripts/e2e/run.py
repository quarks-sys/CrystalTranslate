"""End-to-end tests with real key presses and mouse movements in a window of our own.

    npx.cmd tauri build --debug --no-bundle
    python scripts/e2e/run.py [group ...]      groups: keys light faults card model

The program runs with its own data folder, so the settings and history of the user stay untouched.
Keys are sent only while our window is in front, and only after the computer was idle for a moment.
Afterwards the copy that the desktop shortcut starts is opened again. `model` needs Ollama.
"""
import ctypes as C
import ctypes.wintypes as W
import http.server
import json
import os
import pathlib
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import threading
import time

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[1]
DEBUG = ROOT / "src-tauri/target/debug"
EXE = DEBUG / "crystal-translate.exe"
DATA = DEBUG / "user_data"  # next to the program, so the program uses it instead of %APPDATA%
DAILY = pathlib.Path(os.environ.get("CRYSTAL_DAILY", ROOT / "src-tauri/target/daily/crystal-translate.exe"))
LOG = pathlib.Path(tempfile.gettempdir()) / "crystal-e2e.log"

SOURCE = (HERE / "box.txt").read_text(encoding="utf-8")
TRADITIONAL = "明天我不在辦公室"
CTRL, ALT, SHIFT, RIGHT_CTRL, RIGHT_ALT, CAPS = 0xA2, 0xA4, 0xA0, 0xA3, 0xA5, 0x14
HOME, END, LEFT, ESC = 0x24, 0x23, 0x25, 0x1B
EXTENDED = {RIGHT_CTRL, RIGHT_ALT, HOME, END, LEFT}

user32 = C.windll.user32
user32.SetProcessDPIAware()
for name in ("GetForegroundWindow", "FindWindowW", "WindowFromPoint", "GetAncestor"):
    getattr(user32, name).restype = W.HWND
user32.WindowFromPoint.argtypes = [W.POINT]
results = []


class Stop(Exception):
    """Something outside the test got in the way"""


def say(ok, name, extra=""):
    results.append(bool(ok))
    print("ok   " if ok else "FAIL ", name, extra, flush=True)


def powershell(command):
    command = "[Console]::OutputEncoding=[Text.Encoding]::UTF8;" + command
    done = subprocess.run(["powershell", "-NoProfile", "-Command", command], capture_output=True)
    return done.stdout.decode("utf-8", "replace").strip()


# ---- our text box

def text():
    """What is in the box, or None if another window is in front"""
    title = C.create_unicode_buffer(4000)
    user32.GetWindowTextW(user32.GetForegroundWindow(), title, 4000)
    return title.value[9:] if title.value.startswith("CRYSTEST|") else None


def wait_for(check, seconds):
    end = time.time() + seconds
    while time.time() < end:
        now = text()
        if now is not None and check(now):
            return now
        time.sleep(0.04)


def key(code, up):
    if text() is None:
        raise Stop("another window came to the front, no key was sent")
    flags = (2 if up else 0) | (1 if code in EXTENDED else 0)
    user32.keybd_event(code, user32.MapVirtualKeyW(code, 0), flags, 0)
    time.sleep(0.035)


def tap(code, *held):
    for k in held:
        key(k, False)
    key(code, False)
    key(code, True)
    for k in reversed(held):
        key(k, True)


def select_all():
    tap(HOME)
    tap(END, SHIFT)


def undo():
    time.sleep(0.6)
    tap(ord("Z"), CTRL)
    return wait_for(lambda t: t == SOURCE, 2) == SOURCE


def drag(held=None):
    """Select the line with the mouse"""
    rect, mouse = W.RECT(), W.POINT()
    user32.GetWindowRect(user32.GetForegroundWindow(), C.byref(rect))
    scale = user32.GetDpiForSystem() / 96
    tap(END)
    user32.GetCursorPos(C.byref(mouse))
    y = int(rect.top + 46 * scale)
    if held:
        key(held, False)
    user32.SetCursorPos(int(rect.left + 10 * scale), y)
    time.sleep(0.06)
    user32.mouse_event(2, 0, 0, 0, 0)
    for x in range(20, 300, 35):
        user32.SetCursorPos(int(rect.left + x * scale), y)
        time.sleep(0.02)
    user32.mouse_event(4, 0, 0, 0, 0)
    time.sleep(0.06)
    if held:
        key(held, True)
    user32.SetCursorPos(mouse.x, mouse.y)


def open_box(folder):
    # Not under the name powershell.exe: in a terminal we never paste
    program = folder / "testbox.exe"
    if not program.exists():
        shutil.copy(r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe", program)
    options = ["-NoProfile", "-STA", "-ExecutionPolicy", "Bypass", "-File", str(HERE / "box.ps1")]
    box = subprocess.Popen([str(program), *options])
    started = time.time()
    while not user32.FindWindowW(None, "CRYSTEST|" + SOURCE) and time.time() - started < 15:
        time.sleep(0.1)
    if wait_for(bool, 2) is None:
        # Windows did not let it come to the front by itself, so click it
        window, rect, mouse = user32.FindWindowW(None, "CRYSTEST|" + SOURCE), W.RECT(), W.POINT()
        user32.GetWindowRect(W.HWND(window), C.byref(rect))
        point = W.POINT((rect.left + rect.right) // 2, rect.bottom - 40)
        if window and user32.GetAncestor(W.HWND(user32.WindowFromPoint(point)), 2) == window:
            user32.GetCursorPos(C.byref(mouse))
            user32.SetCursorPos(point.x, point.y)
            user32.mouse_event(2, 0, 0, 0, 0)
            user32.mouse_event(4, 0, 0, 0, 0)
            time.sleep(0.3)
            user32.SetCursorPos(mouse.x, mouse.y)
    if wait_for(bool, 3) is None:
        box.kill()
        raise Stop("the text box did not come to the front")
    time.sleep(0.5)
    return box


def open_box_patiently(folder):
    for _ in range(2):
        try:
            return open_box(folder)
        except Stop:
            wait_until_idle(8, int(os.environ.get("CRYSTAL_E2E_WAIT", "60")))
    return open_box(folder)


def close(box):
    subprocess.run(["taskkill", "/T", "/F", "/PID", str(box.pid)], capture_output=True)


# ---- our program

def stop_program():
    powershell("Get-Process crystal-translate -EA SilentlyContinue | Stop-Process -Force")
    time.sleep(1)


def start_program(**extra):
    env = {**os.environ, "CRYSTAL_TEST_INPUT": "1", **extra}
    subprocess.Popen([str(EXE), "--minimized"], env=env, stderr=open(LOG, "a", encoding="utf-8"))
    time.sleep(3)


def settings(change):
    path = DATA / "config.json"
    config = json.loads(path.read_text(encoding="utf-8"))
    change(config)
    path.write_text(json.dumps(config, ensure_ascii=False, indent=2), encoding="utf-8")
    time.sleep(2.8)  # the program looks every 2 seconds


def second_key(name, target="zh-TW"):
    settings(lambda c: c["trigger"].update(holdKey="alt", secondaryHoldKey=name, secondaryTarget=target))


def log():
    return LOG.read_text(encoding="utf-8", errors="replace") if LOG.exists() else ""


def memory():
    return powershell(
        "$r=(Get-Process crystal-translate).Id;$a=Get-CimInstance Win32_Process;"
        "$i=@($r)+@($a|?{$_.ParentProcessId -eq $r}|%{$_.ProcessId});"
        "$x=Get-Process -Id $i -EA SilentlyContinue;"
        "'{0} processes, {1:N0} MB' -f @($x).Count,(($x|measure PrivateMemorySize64 -Sum).Sum/1MB)"
    )


def chinese(t):
    return any("\u4e00" <= c <= "\u9fff" for c in t)


def japanese(t):
    return any("\u3040" <= c <= "\u30ff" for c in t)


def press(name, action, want, select=True):
    """Run an action on the source text, check the outcome, and undo it"""
    if text() != SOURCE:
        raise Stop(f"the box holds {text()!r}")
    if select:
        select_all()
    action()
    # A paste empties the box for a moment
    after = wait_for(lambda t: t and t != SOURCE, 1.5 if want is None else 6) or text()
    good = after == SOURCE if want is None else after != SOURCE and want(after)
    back = after == SOURCE or undo()
    say(good and back, name, f"-> {after}" + ("" if back else " (undo failed)"))


def translate(seconds=6):
    before = text()
    select_all()
    tap(ALT)
    after = wait_for(lambda t: t and t != before, seconds)
    time.sleep(0.65)
    return after


is_english = lambda t: not chinese(t)
is_traditional = lambda t: t == TRADITIONAL


# ---- groups of tests

def keys():
    caps = lambda: powershell("[Console]::CapsLock")
    second_key("right_ctrl")
    press("no key: dragging does nothing", drag, None, select=False)
    press("Alt", lambda: tap(ALT), is_english)
    press("right Ctrl", lambda: tap(RIGHT_CTRL), is_traditional)
    press("left Ctrl does nothing", lambda: tap(CTRL), None)
    press("right Ctrl + C only copies", lambda: tap(ord("C"), RIGHT_CTRL), None)
    press("drag, then right Ctrl", lambda: (drag(), tap(RIGHT_CTRL)), is_traditional, select=False)
    press("hold right Ctrl and drag", lambda: drag(RIGHT_CTRL), is_traditional, select=False)
    press("hold Alt and drag", lambda: drag(ALT), is_english, select=False)
    second_key("right_alt")
    press("right Alt", lambda: tap(RIGHT_ALT), is_traditional)
    press("left Alt", lambda: tap(ALT), is_english)
    second_key("caps_lock")
    before = caps()
    press("hold CapsLock and drag", lambda: drag(CAPS), is_traditional, select=False)
    say(caps() == before, "CapsLock did not switch")
    tap(CAPS)
    time.sleep(0.2)
    switched = caps() != before
    tap(CAPS)
    time.sleep(0.2)
    say(switched and caps() == before, "a plain press of CapsLock still switches")
    second_key("none")
    press("no key: dragging still does nothing", drag, None, select=False)

    settings(lambda c: c["routing"].update(simplifiedTarget="ja"))
    after = translate()
    say(after and japanese(after), "Chinese to Japanese", after)
    after = translate()
    say(after and chinese(after) and not japanese(after), "the same key leads back to Chinese", after)
    settings(lambda c: c["routing"].update(simplifiedTarget="en"))


def light_windows():
    found = []

    def look(window, _):
        name = C.create_unicode_buffer(64)
        user32.GetClassNameW(W.HWND(window), name, 64)
        if name.value == "CrystalLight" and user32.IsWindowVisible(W.HWND(window)):
            found.append(window)
        return True

    user32.EnumWindows(C.WINFUNCTYPE(W.BOOL, W.HWND, W.LPARAM)(look), 0)
    return found


def light():
    second_key("right_alt")
    print("      memory at first:", memory())
    select_all()
    front, started, seen, kept, through = user32.GetForegroundWindow(), time.time(), None, True, None
    tap(RIGHT_ALT)
    while time.time() - started < 5:
        windows = light_windows()
        kept &= user32.GetForegroundWindow() == front
        if windows and seen is None:
            seen, rect = time.time() - started, W.RECT()
            user32.GetWindowRect(W.HWND(windows[0]), C.byref(rect))
            middle = W.POINT((rect.left + rect.right) // 2, (rect.top + rect.bottom) // 2)
            through = user32.GetAncestor(W.HWND(user32.WindowFromPoint(middle)), 2) == front
        if seen and not windows:
            break
        time.sleep(0.03)
    say(seen and time.time() - started < 5, "the light comes and goes", f"{time.time() - started:.1f} s")
    say(kept and through, "it takes neither the focus nor clicks")
    undo()
    for _ in range(4):
        select_all()
        tap(RIGHT_ALT)
        undo()
    time.sleep(2)
    say(not light_windows(), "no light is left over")
    print("      memory after five lights:", memory())
    settings(lambda c: c["appearance"].update(waitingLight=False))
    select_all()
    tap(RIGHT_ALT)
    time.sleep(0.3)
    say(not light_windows(), "switched off in the settings, there is no light")
    undo()


class FakeModel(http.server.BaseHTTPRequestHandler):
    """An AI service that thinks aloud and sends its answer in pieces of 7 bytes"""

    protocol_version = "HTTP/1.1"
    mode = "ok"

    def log_message(self, *_):
        pass

    def do_POST(self):
        asked = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        refused = {"wrong key": 401, "no temperature": 400 if "temperature" in asked else 0}.get(FakeModel.mode)
        if refused:
            self.send_response(refused)
            self.send_header("Content-Length", "15")
            self.end_headers()
            self.wfile.write(b"bad key: secret")
            return
        if FakeModel.mode == "slow":
            time.sleep(1.5)
            answer = {"choices": [{"message": {"content": "A sentence"}, "finish_reason": "stop"}]}
            raw = json.dumps(answer).encode()
            self.send_response(200)
            self.send_header("Content-Length", str(len(raw)))
            self.end_headers()
            self.wfile.write(raw)
            return
        self.send_response(200)
        self.send_header("Transfer-Encoding", "chunked")
        self.end_headers()
        words = ["<think>想一想", "</think>", "我不在", "辦公室", "。Done"]
        if FakeModel.mode == "two lines":
            words = ["one\n", "two"]
        events = [{"choices": [{"delta": {"content": w}}]} for w in words]
        reason = "length" if FakeModel.mode == "cut off" else "stop"
        if FakeModel.mode == "error halfway":
            events.append({"error": {"message": "overloaded"}})
        elif FakeModel.mode != "ends halfway":
            events.append({"choices": [{"delta": {}, "finish_reason": reason}]})
        raw = "".join(f"data: {json.dumps(e, ensure_ascii=False)}\n\n" for e in events).encode()
        for i in range(0, len(raw), 7):
            piece = raw[i : i + 7]
            self.wfile.write(b"%x\r\n" % len(piece) + piece + b"\r\n")
        self.wfile.write(b"0\r\n\r\n")


def serve_model():
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), FakeModel)
    server.handle_error = lambda *_: None
    threading.Thread(target=server.serve_forever, daemon=True).start()
    return f"http://127.0.0.1:{server.server_port}/v1"


def is_free(modifiers, code):
    free = user32.RegisterHotKey(None, 77, modifiers, code)
    if free:
        user32.UnregisterHotKey(None, 77)
    return bool(free)


def faults():
    switch = lambda on: settings(lambda c: c["trigger"].update(enabled=on))
    say(not is_free(1, ord("Q")), "Alt+Q is ours")
    switch(False)
    say(is_free(1, ord("Q")), "while paused, other programs can use Alt+Q")
    user32.RegisterHotKey(None, 78, 1, ord("Q"))
    switch(True)
    say("[shortcut] used by another program: Alt+Q" in log(), "a taken shortcut is noticed")
    user32.UnregisterHotKey(None, 78)

    address = serve_model()

    def use_model(mode):
        FakeModel.mode = mode
        model = {"baseUrl": address, "apiKey": "secret-key", "model": mode, "stream": True}
        settings(lambda c: (c["engines"].update(primaryEngine="openai"), c["engines"]["openai"].update(model)))

    use_model("ok")
    after = translate()
    say(after == "我不在辦公室。Done", "an AI answer has no broken characters and no thinking", after)
    undo()
    use_model("no temperature")
    say(translate() == "我不在辦公室。Done", "a model that refuses a temperature works too")
    undo()
    use_model("two lines")
    after = translate()
    say(after == "one\r\ntwo", "a classic text box keeps the lines apart", repr(after))
    undo()
    for mode in ("cut off", "error halfway", "ends halfway", "wrong key"):
        use_model(mode)
        say(translate(2) is None and text() == SOURCE, f"{mode}: the text stays")
    say("secret" not in log() and "办公室" not in log(), "the log holds neither the key nor the text")

    settings(lambda c: c["engines"].update(primaryEngine="auto_hybrid"))
    stop_program()
    database = sqlite3.connect(DATA / "crystal.db")
    database.execute("INSERT INTO glossary VALUES ('e2e', '办公室', 'HQ Tower', 'all', '', 0)")
    database.commit()
    database.close()
    start_program(CRYSTAL_TEST_LOSE_HOOK="1")
    started = time.time()
    while "[hook] dropped" not in log() and time.time() - started < 10:
        time.sleep(0.2)
    say(translate(1.5) is None, "Windows dropped our hook, so keys do nothing")
    started = time.time()
    while "[hook] installed again: true" not in log() and time.time() - started < 15:
        tap(0x91)  # Scroll Lock, twice, so it ends as it was
        tap(0x91)
        time.sleep(1)
    after = translate()
    say(after and "HQ Tower" in after, "the hook came back by itself, and the glossary is used", after)
    undo()
    tap(END)
    before = text()
    tap(ord("1"))
    tap(ord("2"))
    tap(LEFT, SHIFT)
    tap(ALT)
    time.sleep(1)
    say(text() == before + "12" and "没有要翻译的文字" in log(), "digits are not translated")
    tap(0x08)
    tap(0x08)


def card_text():
    return powershell(
        "Add-Type -AssemblyName UIAutomationClient,UIAutomationTypes;$a=[Windows.Automation.AutomationElement];"
        "$n=New-Object Windows.Automation.PropertyCondition $a::NameProperty,'CrystalTranslate Popup';"
        "$c=New-Object Windows.Automation.PropertyCondition $a::ControlTypeProperty,"
        "([Windows.Automation.ControlType]::Text);$w=$a::RootElement.FindFirst('Children',$n);"
        "if($w){($w.FindAll('Descendants',$c)|%{$_.Current.Name}) -join '|'}"
    )


def card():
    select_all()
    tap(ord("Q"), ALT)
    time.sleep(3.5)
    shown = card_text()
    # "office" may be a term of the glossary by now
    say("tomorrow" in shown and text() == SOURCE, "the card shows the translation and leaves the text alone", shown)
    print("      memory with the card:", memory())
    tap(ESC)
    time.sleep(0.6)
    say(not card_text(), "Esc closes it")


def pages():
    FakeModel.mode = "slow"
    address = serve_model()
    model = {"baseUrl": address, "apiKey": "key", "model": "m", "stream": False}
    settings(lambda c: (c["engines"].update(primaryEngine="openai"), c["engines"]["openai"].update(model)))
    stop_program()
    database = sqlite3.connect(DATA / "crystal.db")
    row = "INSERT INTO history VALUES (?, '原文', 'text', 'zh-Hans', 'en', 'e2e', '', 0, ?)"
    database.executemany(row, [(f"e2e-{i}", i) for i in range(300)])
    database.commit()
    database.close()
    start_program(WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS="--remote-debugging-port=9333")
    subprocess.run([str(EXE)])  # a second start opens the window of the first
    command = ["node", str(HERE / "pages.mjs"), "9333", str(DATA)]
    done = subprocess.run(command, capture_output=True, text=True, encoding="utf-8", timeout=70)
    for line in done.stdout.splitlines():
        say(line.startswith("ok"), line[6:])
    if done.returncode:
        say(False, "the pages", done.stderr[-400:])


def model():
    settings(lambda c: c["engines"].update(primaryEngine="ollama"))
    for _ in range(2):
        started = time.time()
        after = translate(50)
        say(after and not chinese(after), "local model", f"{time.time() - started:.1f} s {after}")
        undo()


def wait_until_idle(seconds, give_up):
    class LastInput(C.Structure):
        _fields_ = [("size", W.UINT), ("time", W.DWORD)]

    end = time.time() + give_up
    while True:
        last = LastInput(8, 0)
        user32.GetLastInputInfo(C.byref(last))
        if (C.windll.kernel32.GetTickCount() - last.time) & 0xFFFFFFFF > seconds * 1000:
            return
        if time.time() > end:
            raise Stop("the computer is in use, nothing was sent")
        time.sleep(0.3)


def main():
    sys.stdout.reconfigure(encoding="utf-8")
    groups = {"keys": keys, "light": light, "faults": faults, "card": card, "pages": pages, "model": model}
    chosen = sys.argv[1:] or ["keys", "light", "faults", "card", "pages"]
    if DATA.exists():
        raise SystemExit(f"{DATA} exists. Look what is in it before you remove it.")
    LOG.unlink(missing_ok=True)
    folder = pathlib.Path(tempfile.mkdtemp(prefix="crystal-e2e-"))
    was_running = bool(powershell("Get-Process crystal-translate -EA SilentlyContinue | % Id"))
    box = None
    try:
        wait_until_idle(5, int(os.environ.get("CRYSTAL_E2E_WAIT", "60")))
        stop_program()
        DATA.mkdir()
        start_program()
        settings(lambda c: c["general"].update(onboarded=True))
        for name in chosen:
            print(f"---- {name}", flush=True)
            box = open_box_patiently(folder)  # a fresh one, so that no group depends on another
            groups[name]()
            close(box)
    except Stop as reason:
        say(False, f"stopped: {reason}")
    finally:
        if box:
            close(box)
        stop_program()
        time.sleep(0.5)
        shutil.rmtree(DATA, ignore_errors=True)
        shutil.rmtree(folder, ignore_errors=True)
        if was_running and DAILY.exists():
            subprocess.Popen([str(DAILY), "--minimized"])
    print(f"{results.count(True)} of {len(results)} passed. Log: {LOG}")
    sys.exit(0 if all(results) else 1)


main()
