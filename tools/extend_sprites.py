#!/usr/bin/env python3
"""Estende a sprite sheet gerada pelo Codex com mais quadros e animações novas, feitas por transformações
simples (deslocar, esticar/achatar, mexer os olhos), mantendo o traço original.

Entrada : tools/pet_base.png + tools/pet_base.json (a folha original, 6 colunas x 8 linhas de 64 px)
Saída   : assets/pet.png + assets/pet.json (até 12 colunas; linhas extras para as animações novas)

    python tools/extend_sprites.py
"""
import json
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
F = 64
COLS = 12
BODY = (0xD9, 0x77, 0x57, 255)


def load_base():
    sheet = Image.open(ROOT / "tools" / "pet_base.png").convert("RGBA")
    meta = json.loads((ROOT / "tools" / "pet_base.json").read_text())
    return sheet, meta["animations"]


def frame(sheet, row, col):
    return sheet.crop((col * F, row * F, col * F + F, row * F + F))


def ground_of(im):
    px = im.load()
    for y in range(F - 1, -1, -1):
        if any(px[x, y][3] > 200 for x in range(F)):
            return y + 1
    return F


def shift(im, dx=0, dy=0):
    out = Image.new("RGBA", (F, F), (0, 0, 0, 0))
    out.paste(im, (dx, dy))
    return out


def scale(im, sx=1.0, sy=1.0, gy=None, cx=F / 2):
    """Estica/achata em torno do chão (os pés ficam no lugar) e do centro horizontal."""
    gy = ground_of(im) if gy is None else gy
    return im.transform(
        (F, F), Image.AFFINE,
        (1 / sx, 0, cx - cx / sx, 0, 1 / sy, gy - gy / sy),
        resample=Image.NEAREST,
    )


def look(im, dx):
    """Move os olhos (pixels escuros do rosto) `dx` px para o lado, repintando o corpo onde estavam."""
    px = im.load()
    eyes = []
    for y in range(F):
        for x in range(F):
            r, g, b, a = px[x, y]
            if a > 200 and r < 90 and g < 90 and b < 90 and 16 <= y <= 44:
                eyes.append((x, y, px[x, y]))
    out = im.copy()
    op = out.load()
    for x, y, _ in eyes:
        op[x, y] = BODY
    for x, y, c in eyes:
        nx = x + dx
        if 0 <= nx < F and op[nx, y][3] > 200:
            op[nx, y] = c
    return out


def main():
    base, anims = load_base()
    base_frames = {
        name: [frame(base, a["row"], i) for i in range(a["frames"])] for name, a in anims.items()
    }
    out = {}  # nome -> (lista de quadros, fps)

    # --- quadros intermediários: o dobro de quadros, com um pulinho (andar) ou balanço (resto)
    walk = []
    for f in base_frames["walk"]:
        walk += [f, shift(f, 0, -2)]  # no meio do passo ele sobe um pouquinho
    out["walk"] = (walk, 20.0)

    idle = []
    for f in base_frames["idle"]:
        idle += [f, scale(f, 1.0, 1.05)]  # respirando
    out["idle"] = (idle, 5.0)

    def bob(name, fps, dy=-1):
        seq = []
        for f in base_frames[name]:
            seq += [f, shift(f, 0, dy)]
        out[name] = (seq, fps)

    bob("talk", 13.0)
    bob("think", 6.0)
    bob("wave", 13.0)
    out["held"] = ([x for f in base_frames["held"] for x in (f, shift(f, 0, 1))], 14.0)
    dizzy = []
    for i, f in enumerate(base_frames["dizzy"]):
        dizzy += [shift(f, -1, 0), shift(f, 1, 0)]
    out["dizzy"] = (dizzy, 18.0)
    sleep = []
    for f in base_frames["sleep"]:
        sleep += [f, scale(f, 1.02, 1.07)]
    out["sleep"] = (sleep, 2.4)

    # --- animações novas
    i0 = base_frames["idle"][0]
    out["look"] = ([i0, look(i0, -2), look(i0, -2), i0, look(i0, 2), look(i0, 2)], 6.0)
    out["hop"] = (
        [
            scale(i0, 1.08, 0.86),           # agacha
            scale(i0, 0.94, 1.12),           # estica
            shift(scale(i0, 0.96, 1.06), 0, -9),
            shift(i0, 0, -12),               # no ar
            shift(scale(i0, 0.96, 1.04), 0, -5),
            scale(i0, 1.1, 0.84),            # pousa achatado
        ],
        14.0,
    )
    out["land"] = ([scale(i0, 1.12, 0.8), scale(i0, 1.06, 0.9), scale(i0, 0.98, 1.03), i0], 14.0)
    out["wall"] = ([scale(i0, 0.82, 1.06), scale(i0, 0.9, 1.03), scale(i0, 1.02, 0.99), i0], 14.0)

    order = ["walk", "idle", "talk", "think", "wave", "held", "dizzy", "sleep", "look", "hop", "land", "wall"]
    rows = len(order)
    sheet = Image.new("RGBA", (COLS * F, rows * F), (0, 0, 0, 0))
    meta = {"frame_w": F, "frame_h": F, "animations": {}}
    for row, name in enumerate(order):
        frames, fps = out[name]
        assert len(frames) <= COLS, name
        for i, f in enumerate(frames):
            sheet.paste(f, (i * F, row * F))
        meta["animations"][name] = {"row": row, "frames": len(frames), "fps": fps}
    (ROOT / "assets").mkdir(exist_ok=True)
    sheet.save(ROOT / "assets" / "pet.png")
    (ROOT / "assets" / "pet.json").write_text(json.dumps(meta, indent=2) + "\n")
    print(f"assets/pet.png {sheet.size}, {rows} animações")


if __name__ == "__main__":
    main()
