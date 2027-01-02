"""Check a light floating window against a dark, uniform Luma preview in raw RGBA."""
import argparse
from pathlib import Path


def check(frame, stride, x, y, width, height, radius):
    if stride < 1 or len(frame) % (4 * stride):
        raise ValueError("Invalid RGBA frame width")
    if (min(x, y) < 0 or x + width > stride or y + height > len(frame) // (4 * stride)
            or radius < 4 or 2 * radius >= min(width, height)):
        raise ValueError("Invalid physical window bounds or radius")

    profiles = []
    for dx, dy in [(1, 1), (-1, 1), (1, -1), (-1, -1)]:
        a = x if dx > 0 else x + width - 1
        b = y if dy > 0 else y + height - 1
        # Count background pixels in each row, mirrored toward the interior.
        profile = []
        for j in range(radius):
            start = ((b + j * dy) * stride + a) * 4
            profile.append(sum(frame[start + i * dx * 4 + 1] < 128 for i in range(radius)))
        if not radius // 3 <= profile[0] < radius or profile[-1] > 1:
            raise SystemExit(f"Expected a rounded corner at ({a}, {b}), got {profile}")
        profiles.append(profile)
    if any(max(row) - min(row) > 2 for row in zip(*profiles)):
        raise SystemExit(f"Asymmetric corner profiles {profiles}")
    print("PASS four rounded corners", profiles)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("frame", type=Path)
    parser.add_argument("stride", type=int, help="frame width in physical pixels")
    parser.add_argument("bounds", type=int, nargs=4, metavar=("X", "Y", "WIDTH", "HEIGHT"))
    parser.add_argument("radius", type=int, help="corner radius in physical pixels")
    args = parser.parse_args()
    check(args.frame.read_bytes(), args.stride, *args.bounds, args.radius)
