"""Compare xmake's public enums and internal metadata against generate.py."""

import re
import subprocess
import sys
import tempfile
from decimal import Decimal
from itertools import zip_longest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
HEADERS = ("mypaint-brush-settings-gen.h", "brushsettings-gen.h")
TOKENS = re.compile(r'"(?:\\.|[^"\\])*"|/\*.*?\*/|\d+(?:\.\d+)?(?:[eE][+-]?\d+)?|\w+|\S', re.S)


def tokens(path):
    # Skip the generator banner. Preserve strings and translator comments verbatim.
    contents = path.read_text(encoding="utf-8").split("\n", 1)[1]
    return (Decimal(t) if t[0].isdigit() else t for t in TOKENS.findall(contents))


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit("usage: check-brushsettings.py XMAKE_GENERATED_INCLUDE_DIR")
    for option, source in (
        ("--rust-indices", "rust/src/brush/indices.rs"),
        ("--rust-metadata", "rust/src/ffi/brush_settings/data.rs"),
    ):
        generated = subprocess.check_output(
            [sys.executable, ROOT / "generate.py", option], encoding="utf-8"
        )
        if generated != (ROOT / source).read_text(encoding="utf-8"):
            sys.exit(f"regenerate {source} with generate.py {option}")
    with tempfile.TemporaryDirectory() as baseline:
        subprocess.run([sys.executable, ROOT / "generate.py", *HEADERS], cwd=baseline, check=True)
        for name in HEADERS:
            pair = tokens(Path(baseline) / name), tokens(Path(sys.argv[1]) / name)
            for index, (old, new) in enumerate(zip_longest(*pair), 1):
                if old != new:
                    sys.exit(f"{name} token {index}: generate.py produced {old!r}, xmake produced {new!r}")
