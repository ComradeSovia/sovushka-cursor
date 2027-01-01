"""Prepare the runtime and editable rig asset from the approved original."""

from hashlib import sha256
from pathlib import Path
import sys
import subprocess
import numpy as np
from character import Character
from source import Original
from export import build, ASSETS
from render import png


# ImageIO can choose different JPEG decoders on the same host. Keep lossless
# working maps tied to this exact base color. A new artist texture always wins.
ALBEDO = "b9b8f0992a9fbfcb016abc7fac76a76eb4a0e6c4904271a6a3b75232bb277dda"
PIXELS = {
    1024: "d47b163e16ba5685c25c5a8606de3c4093a9c8f79c0eff7dec94fe10d863de31",
    2048: "19058c1c2667da23245d85dca4a1f6cc71a6900c6d89a7ae55f1302638ab45c0",
}


def materials(original, extract):
    source = Path("work/rig/color.jpg")
    source.write_bytes(original.image(0))
    approved = sha256(source.read_bytes()).hexdigest() == ALBEDO
    for size, name in [(1024, "down"), (2048, "map")]:
        raw = source.with_name(f"sample-{size}.raw" if extract else name + ".raw")
        dest = source.with_name(f"sample-{size}.jpg") if extract else (
            ASSETS / ("plumage.jpg" if size == 2048 else "small.jpg")
        )

        def resize(texture):
            subprocess.run(
                ["work/rig/images", texture, str(size), raw, dest], check=True
            )
            return sha256(raw.read_bytes()).hexdigest()

        digest = resize(source)
        if extract:
            rgb = np.fromfile(raw, dtype="u1").reshape(size, size, 4)[:, :, :3]
            png(source.with_name(f"albedo-{size}.png"), rgb)
            print(f"Extracted {size} sRGB, decoded SHA256 {digest}")
        elif approved and digest != PIXELS[size]:
            master = Path(f"art/rigged/albedo-{size}.png")
            print(f"Alternative JPEG decoding detected. Reading {master}.")
            if resize(master) != PIXELS[size]:
                raise ValueError(f"Unexpected color values in {master}")


def main():
    original = Original()
    ASSETS.mkdir(exist_ok=True, parents=True)
    extract = "--extract-albedo" in sys.argv
    materials(original, extract)
    if extract:
        return
    c = Character(original)
    frames, ranges = build(c)
    from personality import bake
    from mail import envelope
    bake()
    Path("art/runtime/assets/letter.bin").write_bytes(envelope())
    if "--runtime" not in sys.argv:
        from fallback import atlas
        from icon import make_icon
        from sheets import sheets

        make_icon(c)
        sheets(c)
        atlas(c, frames, ranges)


if __name__ == "__main__":
    main()
