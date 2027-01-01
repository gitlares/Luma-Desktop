"""Compare original Luma 1080p HDMI captures. Ignore the live clock only."""
from pathlib import Path
import argparse
import subprocess


def compare(control, candidate):
    dimensions = subprocess.check_output([
        "magick", "identify", "-format", "%wx%h ", control, candidate
    ], text=True).split()
    if dimensions != ["1920x1080"] * 2:
        raise ValueError("Expected two 1920x1080 KMS frames")
    # Measure the largest RGB channel error at each pixel on the 8-bit scale.
    data = subprocess.check_output([
        "magick", control, candidate, "-alpha", "off", "-fill", "black",
        "-draw", "rectangle 1734,0 1919,35", "-compose", "difference",
        "-composite", "-channel", "RGB", "-separate", "+channel",
        "-evaluate-sequence", "Max", "-depth", "8", "gray:-",
    ])
    if len(data) != 1920 * 1080:
        raise ValueError("Unexpected comparison dimensions")
    changed = len(data) - data.count(0)
    return changed, changed - data.count(1), max(data)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("reference", type=Path)
    parser.add_argument("candidate", type=Path)
    parser.add_argument("--exact", action="store_true", help="fail on any difference")
    args = parser.parse_args()
    changed, above_one, peak = compare(args.reference, args.candidate)
    print(f"{changed} pixels changed, {above_one} beyond one level, maximum {peak}/255")
    if args.exact and changed:
        raise SystemExit(1)
