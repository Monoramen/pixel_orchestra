"""Вызывается тестом ramon_blender_pilot из корня крейта."""
import hashlib
import os
from pathlib import Path
import shutil
import subprocess
import sys
import time

from PIL import Image

from pixels import FRAMES, sprite

HERE = Path(__file__).resolve().parent
OUT = Path("target/ramon-pilot").resolve()
RAW = OUT / "raw"
SPRITES = OUT / "sprites"


def render(seed, count, scale, *camera):
    blender = os.environ.get("BLENDER") or shutil.which("blender") or (
        r"C:\Program Files\Blender Foundation\Blender 5.0\blender.exe"
    )
    digest = hashlib.sha256()
    for file in ["studio.py", "geometry.py"]:
        digest.update((HERE / file).read_bytes())
    digest.update(str((Path(blender).stat().st_mtime_ns, scale, camera)).encode())
    pending = {}
    for kind in FRAMES:
        for i in range(count):
            name = f"{kind}-{i}"
            job = f"{name}:{seed+i}:{132 if kind == 'oak' else 52}"
            key = hashlib.sha256(digest.digest() + job.encode()).hexdigest()
            stamp = RAW / f"{name}.sha256"
            file = RAW / f"{name}.png"
            if stamp.exists() and file.exists() and stamp.read_text() == key:
                continue
            stamp.write_text("")
            pending[job] = (stamp, key)
    if pending:
        start = time.monotonic()
        subprocess.run([blender, "-b", "--factory-startup", "--python-exit-code", "1",
                        "-P", HERE / "studio.py", "--", RAW, str(scale), *map(str, camera),
                        *pending], check=True)
        for stamp, key in pending.values():
            stamp.write_text(key)
        print(f"Blender: {len(pending)} frames in {time.monotonic()-start:.1f}s")


def build(seed, count, scale, *camera):
    RAW.mkdir(parents=True, exist_ok=True)
    SPRITES.mkdir(exist_ok=True)
    render(seed, count, scale, *camera)
    palette = {line[0]: tuple(bytes.fromhex(line[1:])) + (255,)
               for line in (OUT / "palette.txt").read_text(encoding="utf8").splitlines()}
    sheet = Image.new("RGB", (280, 112*(count+1)), (144, 161, 111))
    comparison = Image.new("RGB", (280, 336), (144, 161, 111))
    x = 4
    for column, (kind, (side, floor, _, _)) in enumerate(FRAMES.items()):
        def place(canvas, frame, row):
            canvas.paste(frame, (x, 107-floor+112*row), frame)

        if column < 3:
            data = (OUT / f"ref{column}.rgba").read_bytes()
            place(sheet, Image.frombytes("RGBA", (side, side), data), 0)
        for i in range(count):
            name = f"{kind}-{i}.png"
            with Image.open(RAW / name) as raw:
                frame = sprite(raw, kind, palette, Image.Resampling.LANCZOS)
                frame.save(SPRITES / name)
                place(sheet, frame, i+1)
                if i == 0:
                    for j, method in enumerate([Image.Resampling.NEAREST, Image.Resampling.BOX,
                                                Image.Resampling.LANCZOS]):
                        place(comparison, sprite(raw, kind, palette, method), j)
        x += side + 4
    sheet.save(OUT / "contact.png")
    comparison.save(OUT / "filters.png")


if __name__ == "__main__":
    build(*map(int, sys.argv[1:]))
