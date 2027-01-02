"""Compare paired physical Terminal captures, excluding other clients and the clock."""
from argparse import ArgumentParser
from pathlib import Path
from subprocess import check_output


def capture(path, rect):
    x, y, w, h = rect
    if min(x, y) < 0 or min(w, h) <= 0:
        raise ValueError("Invalid client bounds")
    data = check_output([
        "magick", path, "-crop", f"{w}x{h}+{x}+{y}", "+repage", "-depth", "8", "rgb:-"
    ])
    if len(data) != w * h * 3 or data == data[:3] * (w * h):
        raise ValueError("Empty or clipped capture")
    return data


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("before", type=Path)
    parser.add_argument("after", type=Path)
    parser.add_argument("--rect", nargs=4, type=int, required=True, metavar=("X", "Y", "WIDTH", "HEIGHT"))
    args = parser.parse_args()
    diff = capture(args.before, args.rect) != capture(args.after, args.rect)
    if diff:
        raise SystemExit(f"RGB difference in {args.after.name}")
    print(f"Exact RGB match for {args.after.name}")
