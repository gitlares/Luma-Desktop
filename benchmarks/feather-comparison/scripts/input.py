"""Ephemeral evdev devices, authorized by the active local seat only."""

from pathlib import Path
import os, fcntl, struct, time


class Seat:
    def __init__(self, check):
        self.check = check
        check()
        self.kbd = self.device(False)
        self.mouse = self.device(True)
        time.sleep(0.8)

    def device(self, mouse):
        fd = os.open("/dev/uinput", os.O_WRONLY | os.O_NONBLOCK)

        def bit(n, value):
            fcntl.ioctl(fd, 0x40045500 + n, value)

        bit(100, 1)
        if mouse:
            bit(100, 2)
            for n in (0, 1, 8):
                bit(102, n)
        for k in (272, 273, 274) if mouse else range(1, 127):
            bit(101, k)
        name = b"Luma lab pointer" if mouse else b"Luma lab keyboard"
        os.write(
            fd, struct.pack("80sHHHHI", name, 3, 0x1234, 0x8050 + int(mouse), 1, 0) + bytes(1024)
        )
        fcntl.ioctl(fd, 0x5501)
        return fd

    def send(self, fd, *events):
        self.check()
        os.write(fd, b"".join(struct.pack("llHHi", 0, 0, *event) for event in (*events, (0, 0, 0))))

    def key(self, *codes):
        for code in codes:
            self.send(self.kbd, (1, code, 1))
        time.sleep(0.025)
        for code in reversed(codes):
            self.send(self.kbd, (1, code, 0))

    def move(self, x, y):
        self.send(self.mouse, (2, 0, x), (2, 1, y))

    def click(self, button=272):
        self.send(self.mouse, (1, button, 1))
        time.sleep(0.06)
        self.send(self.mouse, (1, button, 0))

    def scroll(self, ticks):
        for i in range(ticks):
            self.send(self.mouse, (2, 8, 1 if i % 48 < 24 else -1))
            time.sleep(0.018)

    def close(self):
        for fd in self.kbd, self.mouse:
            fcntl.ioctl(fd, 0x5502)
            os.close(fd)
