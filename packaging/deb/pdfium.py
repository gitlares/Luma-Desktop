"""Stage the pinned Linux amd64 library and upstream notices. No Python runtime dependency."""
import hashlib
import io
import os
from pathlib import Path
import sys
import urllib.request
import zipfile

URL = ("https://files.pythonhosted.org/packages/b9/53/"
       "cd274fdf1992f05bfd748f9b59748857367bb7782f4105ad18d867464b0d/"
       "pypdfium2-5.16.1-py3-none-manylinux_2_17_x86_64.manylinux2014_x86_64.whl")
WHEEL = "d0267f03985910f8e43e7b59047a8e89a26c64d842c7f30e3328f560edcb2f98"
LIBRARY = "4c90e31276e9a7121ebe4c2a36b24d24cc18fea30ea1012e42e4e07ba138a2b0"


def verified(data, digest):
    if hashlib.sha256(data).hexdigest() != digest:
        raise ValueError("Unexpected PDFium artifact digest")
    return data


def stage(directory, notices):
    if path := os.environ.get("LUMA_PDFIUM_WHEEL"):
        archive = Path(path).read_bytes()
    else:
        with urllib.request.urlopen(URL, timeout=60) as source:
            archive = source.read(16 * 1024 * 1024)
    with zipfile.ZipFile(io.BytesIO(verified(archive, WHEEL))) as wheel:
        lib = verified(wheel.read("pypdfium2_raw/libpdfium.so"), LIBRARY)
        for entry in wheel.namelist():
            if "/licenses/BUILD_LICENSES/" in entry and not entry.endswith("/"):
                target = notices / entry.split("BUILD_LICENSES/", 1)[1]
                target.parent.mkdir(parents=True, exist_ok=True)
                target.write_bytes(wheel.read(entry))
        (directory / "libpdfium.so").write_bytes(lib)


if __name__ == "__main__":
    stage(Path(sys.argv[1]), Path(sys.argv[2]))
