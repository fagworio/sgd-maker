#!/usr/bin/env python3
"""Build a five-stage MD08 asset trace board from local QA evidence."""

from __future__ import annotations

import argparse
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont


ROOT = Path(__file__).resolve().parents[1]
DEFAULT_RTP = Path.home() / ".local/share/Steam/steamapps/common/RPG Maker 2003/RTP"
CAPTURES = ROOT / "out/captures"


def font(size: int, bold: bool = False) -> ImageFont.FreeTypeFont:
    face = "DejaVuSans-Bold.ttf" if bold else "DejaVuSans.ttf"
    return ImageFont.truetype(f"/usr/share/fonts/truetype/dejavu/{face}", size)


def fit(image: Image.Image, box: tuple[int, int], nearest: bool = False) -> Image.Image:
    image = image.copy()
    if nearest:
        scale = min(box[0] // image.width, box[1] // image.height)
        if scale > 1:
            image = image.resize((image.width * scale, image.height * scale), Image.Resampling.NEAREST)
    else:
        image.thumbnail(box, Image.Resampling.LANCZOS)
    return image


def draw_image(
    canvas: Image.Image,
    image: Image.Image,
    bounds: tuple[int, int, int, int],
    nearest: bool = False,
) -> None:
    x0, y0, x1, y1 = bounds
    image = fit(image, (x1 - x0, y1 - y0), nearest)
    x = x0 + (x1 - x0 - image.width) // 2
    y = y0 + (y1 - y0 - image.height) // 2
    if image.mode == "RGBA":
        canvas.paste(image, (x, y), image)
    else:
        canvas.paste(image, (x, y))


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--rtp", type=Path, default=DEFAULT_RTP)
    parser.add_argument("--battle-capture", type=Path, default=CAPTURES / "md08-current-build-battle.png")
    parser.add_argument("--rpg-rt-capture", type=Path, default=CAPTURES / "md08-rpg-rt-battle-test-group2.png")
    parser.add_argument("--output", type=Path, default=CAPTURES / "sgd-maker-md08-graphics-fix-comparison.png")
    parser.add_argument("--comparison-dir", type=Path, default=ROOT / "build/comparison")
    parser.add_argument("--rom-sha256", required=True)
    args = parser.parse_args()

    source_path = args.rtp / "BattleCharSet" / "Man2 B.png"
    original = Image.open(source_path).convert("RGBA")
    region = Image.open(args.comparison_dir / "battlechar_2_ext.png").convert("RGB")
    bgr9 = Image.open(args.comparison_dir / "battlechar_3_bgr9.png").convert("RGB")
    reconstructed = Image.open(args.comparison_dir / "battlechar_4_tiles.png").convert("RGB")

    width, height = 2400, 1536
    canvas = Image.new("RGB", (width, height), "#090f1b")
    draw = ImageDraw.Draw(canvas)
    draw.text((32, 22), "MD08 · REAL ASSET TRACE · CURRENT BUILD", font=font(34, True), fill="#eef4ff")
    draw.text(
        (34, 66),
        f"BattleCharSet/Man2 B.png · source SHA-256 {__import__('hashlib').sha256(source_path.read_bytes()).hexdigest()}",
        font=font(17),
        fill="#bbc9dc",
    )
    draw.text((34, 94), f"Current ROM SHA-256 {args.rom_sha256} · QA LDB SHA-256 f5a4d9cc77b3476f396aa700e16f161eeac29cc2b0df5ef32352f74b30885cde", font=font(15), fill="#8fa2bd")

    cards = [
        ("01  ASSET ORIGINAL", "RTP / 144 × 384 px · source PNG", original, True),
        ("02  REGIÃO EXTRAÍDA", "Idle pose row 0 · saída real do exporter", region, True),
        ("03  QUANTIZADO BGR9", "Paleta de cena · saída real do exporter", bgr9, True),
        ("04  PREVIEW DE TILES 8×8", "36 tiles reconstruídos · 48 × 48 px", reconstructed, True),
        ("05  CAPTURA NO BLASTEM", "ROM atual · evento NPC → batalha", Image.open(args.battle_capture).convert("RGB"), False),
    ]
    card_x, card_y, card_w, card_h, gap = 32, 132, 448, 564, 20
    for index, (title, subtitle, image, nearest) in enumerate(cards):
        x = card_x + index * (card_w + gap)
        draw.rounded_rectangle((x, card_y, x + card_w, card_y + card_h), 14, fill="#111a2a", outline="#384962", width=2)
        draw.text((x + 18, card_y + 16), title, font=font(19, True), fill="#eff5ff")
        draw.text((x + 18, card_y + 48), subtitle, font=font(13), fill="#aab9ce")
        box = (x + 18, card_y + 82, x + card_w - 18, card_y + card_h - 18)
        draw.rounded_rectangle(box, 8, fill="#050a13", outline="#26364c", width=1)
        draw_image(canvas, image, (box[0] + 8, box[1] + 8, box[2] - 8, box[3] - 8), nearest)
        if index == 3:
            overlay = ImageDraw.Draw(canvas)
            image_x = box[0] + (box[2] - box[0] - 384) // 2
            image_y = box[1] + (box[3] - box[1] - 384) // 2
            for pos in range(8, 48, 8):
                sx = image_x + pos * 8
                sy = image_y + pos * 8
                overlay.line((sx, image_y, sx, image_y + 384), fill="#ffffff55", width=1)
                overlay.line((image_x, sy, image_x + 384, sy), fill="#ffffff55", width=1)

    comparison_y = 722
    draw.text((32, comparison_y), "CENA EQUIVALENTE · 1 HERÓI × 3 INIMIGOS", font=font(26, True), fill="#eef4ff")
    draw.text((34, comparison_y + 35), "Mesmo LDB QA, ator, tropa 0002 (Horse + 2 Mantis) e terreno Grassland · RPG_RT BattleTest vs. BlastEm da ROM acima", font=font(15), fill="#aab9ce")

    pair_y, pair_h, pair_w, pair_gap = comparison_y + 72, 660, 1152, 32
    for index, (title, subtitle, path) in enumerate([
        ("RPG Maker 2003 · RPG_RT.exe", "BattleTest nativo · mesma fixture e tropa", args.rpg_rt_capture),
        ("Mega Drive · BlastEm", "Captura ao vivo · mensagem do Event VM e UI de batalha", args.battle_capture),
    ]):
        x = 32 + index * (pair_w + pair_gap)
        draw.rounded_rectangle((x, pair_y, x + pair_w, pair_y + pair_h), 14, fill="#111a2a", outline="#384962", width=2)
        draw.text((x + 20, pair_y + 17), title, font=font(21, True), fill="#eef4ff")
        draw.text((x + 22, pair_y + 49), subtitle, font=font(14), fill="#aab9ce")
        screenshot = Image.open(path).convert("RGB")
        draw_image(canvas, screenshot, (x + 24, pair_y + 84, x + pair_w - 24, pair_y + pair_h - 24))

    draw.text((34, 1470), "Orientação conferida: inimigos à esquerda, herói à direita. Diferenças de fundo, escala e UI permanecem; não se alega paridade pixel a pixel.", font=font(15), fill="#aab9ce")
    args.output.parent.mkdir(parents=True, exist_ok=True)
    canvas.save(args.output, format="PNG", optimize=True)
    print(f"saved {args.output} ({canvas.width}x{canvas.height})")
    print(f"asset_sha256={__import__('hashlib').sha256(source_path.read_bytes()).hexdigest()}")
    print(f"exporter_palette_colors={len(bgr9.getcolors(bgr9.width * bgr9.height) or [])}")


if __name__ == "__main__":
    main()
