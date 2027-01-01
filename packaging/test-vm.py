#!/usr/bin/env python3
"""Boot an image in QEMU and save screenshots. Runs in the vm container.

Steps, separated by spaces: a number waits that many seconds, shot=NAME saves the
screen, key=ctrl-alt-f2 presses keys together, type=TEXT types (use _ for space),
move=X,Y moves a relative mouse in small steps and click= presses its button.
--debug adds kernel messages and a root shell on the serial port, then run=COMMAND
executes there. The output is in serial.log. --keep runs steps added later, one per
line, to steps.txt in the output folder until it receives quit.
"""
import argparse
import json
import os
from pathlib import Path
import shutil
import socket
import subprocess
import threading
import time

from PIL import Image

NAMES = {" ": "spc", "\n": "ret", "-": "minus", "/": "slash", ".": "dot", ",": "comma", "=": "equal",
         ";": "semicolon", "'": "apostrophe", "\\": "backslash"}
SHIFTED = {"_": "minus", "|": "backslash", ":": "semicolon", ">": "dot", "<": "comma", "&": "7", "*": "8",
           "$": "4", '"': "apostrophe", "(": "9", ")": "0", "?": "slash", "+": "equal", "~": "grave_accent"}
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--iso")
parser.add_argument("--kernel-from", help="image with the kernel for --debug, if not --iso")
parser.add_argument("--disk")
parser.add_argument("--size", default="1280x800")
parser.add_argument("--memory", default="3G")
parser.add_argument("--out", default="/shots")
parser.add_argument("--debug", action="store_true")
parser.add_argument("--append", default="", help="extra kernel options for --debug")
parser.add_argument("--writable", action="store_true", help="let the guest write to the image")
parser.add_argument("--qemu", default="", help="extra QEMU arguments, separated by spaces")
parser.add_argument("--keep", action="store_true")
parser.add_argument("steps", nargs="*")
args = parser.parse_args()
width, height = map(int, args.size.split("x"))
out = Path(args.out)
out.mkdir(parents=True, exist_ok=True)
variables = Path(args.disk + ".vars" if args.disk else "/tmp/vars.fd")
if not variables.exists():
    shutil.copy("/usr/share/OVMF/OVMF_VARS_4M.fd", variables)
command = ["qemu-system-x86_64", "-machine", "q35", "-accel", "tcg,thread=multi", "-cpu", "max", "-smp", "4",
           "-m", args.memory, "-display", "none", "-vga", "none",
           "-device", f"virtio-vga,xres={width},yres={height}", "-device", "virtio-mouse-pci",
           "-device", "virtio-keyboard-pci", "-nic", "user,model=virtio-net-pci",
           "-drive", "if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd",
           "-drive", f"if=pflash,format=raw,file={variables}",
           "-chardev", f"socket,id=serial,path=/tmp/serial,server=on,wait=off,logfile={out}/serial.log",
           "-serial", "chardev:serial", "-qmp", "unix:/tmp/qmp,server=on,wait=off"]
if args.iso:
    # As a USB stick, the way the real machine sees it.
    command += ["-drive", f"if=none,id=usb,format=raw,readonly={'off' if args.writable else 'on'},file={args.iso}",
                "-device", "qemu-xhci", "-device", "usb-storage,drive=usb,bootindex=1"]
if args.debug:
    subprocess.run(["xorriso", "-osirrox", "on", "-indev", args.kernel_from or args.iso, "-extract", "/casper/vmlinuz", "/tmp/vmlinuz",
                    "-extract", "/casper/initrd", "/tmp/initrd"], check=True, stderr=subprocess.DEVNULL)
    command += ["-kernel", "/tmp/vmlinuz", "-initrd", "/tmp/initrd", "-append",
                "boot=casper ignore_uuid console=tty0 console=ttyS0 systemd.debug_shell=ttyS0 systemd.mask=serial-getty@ttyS0.service " + args.append]
if args.disk:
    command += ["-drive", f"if=virtio,format=qcow2,file={args.disk}"]
vm = subprocess.Popen(command + args.qemu.split())
link = socket.socket(socket.AF_UNIX)
for _ in range(50):
    try:
        link.connect("/tmp/qmp")
        break
    except OSError:
        time.sleep(0.2)
stream = link.makefile("rw")
stream.readline()


def call(name, **arguments):
    stream.write(json.dumps({"execute": name, "arguments": arguments}) + "\n")
    stream.flush()
    while True:
        answer = json.loads(stream.readline())
        if "return" in answer or "error" in answer:
            return answer


def press(*keys):
    call("send-key", keys=[{"type": "qcode", "data": k} for k in keys])
    time.sleep(0.15)


serial = socket.socket(socket.AF_UNIX)
serial.connect("/tmp/serial")
threading.Thread(target=lambda: [None for _ in iter(lambda: serial.recv(4096), b"")], daemon=True).start()
call("qmp_capabilities")
start = time.monotonic()


def steps():
    yield from args.steps
    if args.keep:
        (out / "steps.txt").touch()
        with (out / "steps.txt").open() as queue:
            while vm.poll() is None:
                line = queue.readline().rstrip("\n")
                if line == "quit":
                    return
                if line:
                    yield line
                else:
                    time.sleep(0.3)


for step in steps():
    action, given, value = step.partition("=")
    if not given:
        time.sleep(float(action))
    elif action == "shot":
        raw = out / f"{value}.ppm"
        print(round(time.monotonic() - start), value, call("screendump", filename=str(raw)), flush=True)
        if raw.exists():
            Image.open(raw).save(raw.with_suffix(".png"))
            raw.unlink()
    elif action == "run":
        serial.sendall(value.encode() + b"\n")
    elif action == "key":
        press(*value.split("-"))
    elif action == "type":
        for char in value.replace("_", " ").replace("\\n", "\n"):
            if char in SHIFTED:
                press("shift", SHIFTED[char])
            elif char.isupper():
                press("shift", char.lower())
            else:
                press(NAMES.get(char, char))
    elif action == "move":
        # The compositor ignores absolute devices, and small steps avoid acceleration.
        x, y = map(int, value.split(","))
        count = max(abs(x), abs(y)) // 2 or 1
        for i in range(count):
            call("input-send-event", events=[
                {"type": "rel", "data": {"axis": axis, "value": v * (i + 1) // count - v * i // count}}
                for axis, v in (("x", x), ("y", y))])
            time.sleep(0.008)
    elif action == "click":
        for down in (True, False):
            time.sleep(0.1)
            call("input-send-event", events=[{"type": "btn", "data": {"down": down, "button": value}}])
if vm.poll() is None:
    call("quit")
vm.wait()
