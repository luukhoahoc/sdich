"""Speaks to KWin like a second keyboard and mouse, through org_kde_kwin_fake_input."""
import os, socket, struct, sys, time


def text(value):
    raw = value.encode() + b"\0"
    return struct.pack("<I", len(raw)) + raw + b"\0" * (-len(raw) % 4)


class Fake:
    def __init__(self):
        self.socket = socket.socket(socket.AF_UNIX)
        self.socket.connect(os.path.join(os.environ["XDG_RUNTIME_DIR"], os.environ["WAYLAND_DISPLAY"]))
        self.serial = 3
        self.send(1, 1, struct.pack("<I", 2))
        self.globals = {}
        self.sync()
        self.send(2, 0, struct.pack("<I", self.globals["org_kde_kwin_fake_input"]) + text("org_kde_kwin_fake_input") + struct.pack("<II", 4, self.serial))
        self.fake, self.serial = self.serial, self.serial + 1
        self.send(self.fake, 0, text("test") + text("test"))
        self.sync()

    def send(self, target, code, body=b""):
        self.socket.sendall(struct.pack("<IHH", target, code, 8 + len(body)) + body)

    def sync(self):
        wanted = self.serial
        self.serial += 1
        self.send(1, 0, struct.pack("<I", wanted))
        data = b""
        while True:
            data += self.socket.recv(65536)
            while len(data) >= 8:
                target, word = struct.unpack("<II", data[:8])
                size, code = word >> 16, word & 0xFFFF
                if len(data) < size:
                    break
                body, data = data[8:size], data[size:]
                if target == 1 and code == 0:
                    raise RuntimeError(body)
                if target == 2 and code == 0:
                    length = struct.unpack("<I", body[4:8])[0]
                    self.globals[body[8 : 7 + length].decode()] = struct.unpack("<I", body[:4])[0]
                if target == wanted:
                    return

    def move(self, x, y):
        self.send(self.fake, 9, struct.pack("<ii", int(x * 256), int(y * 256)))
        self.sync()

    def button(self, down, code=0x110):
        self.send(self.fake, 2, struct.pack("<II", code, int(down)))
        self.sync()

    def click(self, x, y, code=0x110):
        self.move(x, y)
        time.sleep(0.05)
        self.button(True, code)
        time.sleep(0.05)
        self.button(False, code)

    def key(self, code, down):
        self.send(self.fake, 10, struct.pack("<II", code, int(down)))
        self.sync()

    def keys(self, *codes):
        for code in codes:
            self.key(code, True)
        for code in reversed(codes):
            self.key(code, False)


if __name__ == "__main__":
    fake = Fake()
    command, *numbers = sys.argv[1:]
    getattr(fake, command)(*map(int, numbers))
