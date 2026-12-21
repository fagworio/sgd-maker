#!/usr/bin/env python3
"""Create the five-stage ChipSet trace and same-map runtime comparison."""

from __future__ import annotations

import argparse
import hashlib
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont


ROOT = Path(__file__).resolve().parents[1]
CAPTURES = ROOT / "out/captures"


def font(size: int, bold: bool = False) -> ImageFont.FreeTypeFont:
    face = "DejaVuSans-Bold.ttf" if bold else "DejaVuSans.ttf"
    return ImageFont.truetype(f"/usr/share/fonts/truetype/dejavu/{face}", size)


def fit(image: Image.Image, box: tuple[int, int], nearest: bool = False) -> Image.Image:
    image = image.copy()
    if nearest:
        scale = min(box[0] / image.width, box[1] / image.height)
        image = image.resize(
            (max(1, round(image.width * scale)), max(1, round(image.height * scale))),
            Image.Resampling.NEAREST,
        )
    else:
        image.thumbnail(box, Image.Resampling.LANCZOS)
    return image


def paste_fit(canvas: Image.Image, image: Image.Image, bounds: tuple[int, int, int, int], nearest=False) -> None:
    x0, y0, x1, y1 = bounds
    image = fit(image.convert("RGB"), (x1 - x0, y1 - y0), nearest)
    canvas.paste(image, (x0 + (x1 - x0 - image.width) // 2, y0 + (y1 - y0 - image.height) // 2))


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--source", type=Path, required=True)
    parser.add_argument("--comparison-dir", type=Path, default=ROOT / "build/comparison")
    parser.add_argument("--blastem", type=Path, default=CAPTURES / "md08-map-blastem-new.png")
    parser.add_argument("--rpg-rt", type=Path, default=CAPTURES / "md08-map-rpg-rt-qa-standard-testplay.png")
    parser.add_argument("--rom-sha256", required=True)
    parser.add_argument("--output", type=Path, default=CAPTURES / "md08-map-five-stage-interior.png")
    args = parser.parse_args()

    source_hash = hashlib.sha256(args.source.read_bytes()).hexdigest()
    blastem_image = Image.open(args.blastem)
    rpg_rt_image = Image.open(args.rpg_rt)
    stages = [
        ("01  CHIPSET ORIGINAL", "Projeto QA · Interior · 480×256", Image.open(args.source), True),
        ("02  REGIÃO EXTRAÍDA", "Folha inferior real · saída md-assets", Image.open(args.comparison_dir / "chipset_2_ext.png"), True),
        ("03  QUANTIZADO BGR9", "Paleta Mega Drive · saída md-assets", Image.open(args.comparison_dir / "chipset_3_bgr9.png"), True),
        ("04  TILES 8×8", "Preview reconstruído da folha compilada", Image.open(args.comparison_dir / "chipset_4_tiles.png"), True),
        ("05  CAPTURA BLASTEM", f"ROM candidata · Map0002 · {blastem_image.width}×{blastem_image.height}", blastem_image, False),
    ]

    width, height = 2000, 1670
    canvas = Image.new("RGB", (width, height), "#090f1b")
    draw = ImageDraw.Draw(canvas)
    draw.text((32, 20), "MD08.01 · RASTREIO DO CHIPSET REAL", font=font(34, True), fill="#eef4ff")
    draw.text((34, 62), f"Map0002 Brian's House · 20×15 · ChipSet Interior · source SHA-256 {source_hash}", font=font(16), fill="#bbc9dc")
    draw.text((34, 88), f"ROM SHA-256 {args.rom_sha256} · QA fixture · runtime ROM não contém assets RTP proprietários", font=font(15), fill="#8fa2bd")

    card_x, card_y, card_w, card_h, gap = 32, 126, 376, 470, 20
    for index, (title, subtitle, image, nearest) in enumerate(stages):
        x = card_x + index * (card_w + gap)
        draw.rounded_rectangle((x, card_y, x + card_w, card_y + card_h), 14, fill="#111a2a", outline="#384962", width=2)
        draw.text((x + 16, card_y + 14), title, font=font(17, True), fill="#eff5ff")
        draw.text((x + 16, card_y + 43), subtitle, font=font(12), fill="#aab9ce")
        bounds = (x + 14, card_y + 72, x + card_w - 14, card_y + card_h - 14)
        draw.rounded_rectangle(bounds, 8, fill="#050a13", outline="#26364c", width=1)
        paste_fit(canvas, image, (bounds[0] + 8, bounds[1] + 8, bounds[2] - 8, bounds[3] - 8), nearest)

    comparison_y = 630
    draw.text((32, comparison_y), "CENA EQUIVALENTE · RPG_RT.exe × BLASTEM", font=font(26, True), fill="#eef4ff")
    draw.text((34, comparison_y + 36), "Mesma fixture QA, Map0002 e ponto inicial; diferenças de composição permanecem registradas, sem alegar paridade.", font=font(15), fill="#aab9ce")
    pair_y, pair_h, pair_w, pair_gap = comparison_y + 74, 700, 950, 36
    for index, (title, subtitle) in enumerate([
        ("RPG Maker 2003 · RPG_RT.exe", f"Test Play da cópia QA · {rpg_rt_image.width}×{rpg_rt_image.height}"),
        ("Mega Drive · BlastEm", f"Captura do runtime · {blastem_image.width}×{blastem_image.height}"),
    ]):
        x = 32 + index * (pair_w + pair_gap)
        draw.rounded_rectangle((x, pair_y, x + pair_w, pair_y + pair_h), 14, fill="#111a2a", outline="#384962", width=2)
        draw.text((x + 18, pair_y + 14), title, font=font(20, True), fill="#eef4ff")
        draw.text((x + 20, pair_y + 44), subtitle, font=font(14), fill="#aab9ce")
        image = rpg_rt_image if index == 0 else blastem_image
        paste_fit(canvas, image, (x + 16, pair_y + 74, x + pair_w - 16, pair_y + pair_h - 16))

    draw.text((34, 1440), "Animação C: duas capturas a 120 ms mudaram 333 pixels somente na caixa da chama (bbox 408,182–430,213).", font=font(15), fill="#b5c5da")
    draw.text((34, 1470), "Orçamento exploração: 278 tiles BG reservados (12 para C), VRAM 32.096 B, DMA máximo estimado 1.152 B/frame.", font=font(15), fill="#b5c5da")
    draw.text((34, 1500), "A comparação é de mesma cena e serve como evidência diagnóstica; sprites, HUD e detalhes ainda diferem.", font=font(15), fill="#b5c5da")
    args.output.parent.mkdir(parents=True, exist_ok=True)
    canvas.save(args.output, format="PNG", optimize=True)
    print(f"saved={args.output} size={canvas.width}x{canvas.height}")
    print(f"source_sha256={source_hash}")


if __name__ == "__main__":
    main()
