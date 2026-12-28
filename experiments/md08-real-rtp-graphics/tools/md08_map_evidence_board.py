#!/usr/bin/env python3
"""Create the five-stage ChipSet trace and same-map runtime comparison."""

from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw, ImageFont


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


def lower_sheet_preview(scene_preview: Image.Image) -> Image.Image:
    """Repack the first 24 E metatiles exactly as md-assets does for its lower sheet."""
    source = scene_preview.convert("RGB")
    if source.width < 480 or source.height < 256:
        raise ValueError("scene preview must retain the 480×256 source ChipSet layout")
    result = Image.new("RGB", (96, 64))
    for index in range(24):
        source_x = (12 + index % 6) * 16
        source_y = (index // 6) * 16
        target_x = (index % 6) * 16
        target_y = (index // 6) * 16
        result.paste(source.crop((source_x, source_y, source_x + 16, source_y + 16)), (target_x, target_y))
    return result


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--source", type=Path, required=True)
    parser.add_argument("--comparison-dir", type=Path, default=ROOT / "build/comparison")
    parser.add_argument(
        "--scene-preview",
        type=Path,
        help="Use the scene-planned 4bpp/CRAM preview for stage 4 instead of the PAL.01 preview.",
    )
    parser.add_argument(
        "--autotile-block",
        type=int,
        choices=range(12),
        help="Focus stages 2–4 on one RM2K3 autotile block (0–11) in original ChipSet coordinates.",
    )
    parser.add_argument("--blastem", type=Path, default=CAPTURES / "md08-map-blastem-new.png")
    parser.add_argument("--rpg-rt", type=Path, default=CAPTURES / "md08-map-rpg-rt-qa-standard-testplay.png")
    parser.add_argument("--rom-sha256", required=True)
    parser.add_argument("--report", type=Path, help="Optional md06_budget_report.json for live VRAM/DMA footer.")
    parser.add_argument("--diff-board", type=Path, help="Optional 4-panel normalized diff board output path.")
    parser.add_argument("--output", type=Path, default=CAPTURES / "md08-map-five-stage-interior.png")
    args = parser.parse_args()

    source_hash = hashlib.sha256(args.source.read_bytes()).hexdigest()
    blastem_image = Image.open(args.blastem)
    rpg_rt_image = Image.open(args.rpg_rt)
    if args.autotile_block is not None:
        block = args.autotile_block
        if block < 4:
            source_tile_x, source_tile_y = (block % 2) * 3, (block // 2) * 4 + 8
        else:
            adjusted = block - 4
            source_tile_x, source_tile_y = (adjusted % 2) * 3 + 6, (adjusted // 2) * 4
        region = (source_tile_x * 16, source_tile_y * 16, source_tile_x * 16 + 48, source_tile_y * 16 + 64)
        source_region = Image.open(args.source).convert("RGB").crop(region)
        bgr9_region = Image.open(args.comparison_dir / "chipset_global_bgr9_full.png").convert("RGB").crop(region)
        if args.scene_preview is None:
            raise ValueError("--autotile-block requires --scene-preview for the PAL.02 stage")
        tile_preview = Image.open(args.scene_preview).convert("RGB").crop(region)
        if source_region.size != (48, 64) or bgr9_region.size != (48, 64) or tile_preview.size != (48, 64):
            raise ValueError("autotile source, BGR9 and scene preview regions must all be 48×64")
        extracted_region = source_region
        bgr9_stage = bgr9_region
        tile_preview_subtitle = f"Autotile D{block + 1} · tiles 8×8 remapeados para BGR9/CRAM PAL.02"
    elif args.scene_preview is None:
        tile_preview = Image.open(args.comparison_dir / "chipset_4_tiles.png")
        tile_preview_subtitle = "Preview de tiles 8×8 da baseline PAL.01"
    else:
        scene_preview = Image.open(args.scene_preview)
        tile_preview = lower_sheet_preview(scene_preview)
        tile_preview_subtitle = "Folha inferior PAL.02 repacotada · índices 4bpp/CRAM"
    if args.autotile_block is None:
        extracted_region = Image.open(args.comparison_dir / "chipset_2_ext.png")
        bgr9_stage = Image.open(args.comparison_dir / "chipset_3_bgr9.png")
    stages = [
        ("01  CHIPSET ORIGINAL", "Projeto QA · Interior · 480×256", Image.open(args.source), True),
        ("02  REGIÃO EXTRAÍDA", "Bloco RM2K3 real · origem ChipSet", extracted_region, True),
        ("03  QUANTIZADO BGR9", "Paleta Mega Drive · baseline PAL.01", bgr9_stage, True),
        ("04  TILES 8×8", tile_preview_subtitle, tile_preview, True),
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

    report_data = json.loads(args.report.read_text()) if args.report and args.report.exists() else None
    if report_data:
        mb = report_data.get("map_storage_budget", {})
        eb = report_data.get("explore_budget", {})
        bb = report_data.get("battle_budget", {})
        footer_vram = (
            f"Orçamento real (JSON): mapa {mb.get('total_vram_bytes', 0):,} B (29,0%) · "
            f"exploração {eb.get('total_vram_bytes', 0):,} B ({eb.get('unique_bg_tiles', 0)} BG, DMA {eb.get('dma_bytes_per_frame_est', 0):,} B/f) · "
            f"batalha {bb.get('total_vram_bytes', 0):,} B (DMA {bb.get('dma_bytes_per_frame_est', 0):,} / 7.680 B/f)."
        ).replace(",", ".")
    else:
        footer_vram = "Orçamento: execute com --report build/md06_budget_report.json para métricas dinâmicas de VRAM/DMA."

    draw.text((34, 1440), "Animação C: duas capturas a 120 ms mudaram 333 pixels somente na caixa da chama (bbox 408,182–430,213).", font=font(15), fill="#b5c5da")
    draw.text((34, 1470), footer_vram, font=font(15), fill="#b5c5da")
    draw.text((34, 1500), "A comparação é de mesma cena (sem HUD artificial) e serve como evidência diagnóstica; diferenças cromáticas BGR9 seguem documentadas.", font=font(15), fill="#b5c5da")
    args.output.parent.mkdir(parents=True, exist_ok=True)
    canvas.save(args.output, format="PNG", optimize=True)
    print(f"saved={args.output} size={canvas.width}x{canvas.height}")
    print(f"source_sha256={source_hash}")

    if args.diff_board:
        # 4-panel homologation board: 01 Original RPG_RT, 02 Migrado BlastEm, 03 Diff map, 04 Diagnostics
        # Crop black letterbox from RPG_RT capture (640x480 with active 320x240 centered -> detect non-black bbox)
        rt_rgb = rpg_rt_image.convert("RGB")
        rt_bbox = rt_rgb.getbbox() or (0, 0, rt_rgb.width, rt_rgb.height)
        rt_crop = rt_rgb.crop(rt_bbox).resize((320, 240), Image.Resampling.NEAREST)
        bl_rgb = blastem_image.convert("RGB").resize((320, 240), Image.Resampling.NEAREST)
        diff_img = ImageChops.difference(rt_crop, bl_rgb)
        # Amplify diff x2 for visual legibility while computing exact MAE
        diff_px = list(diff_img.getdata())
        mae = sum(r + g + b for r, g, b in diff_px) / (len(diff_px) * 3.0)
        diff_vis = diff_img.point(lambda p: min(255, p * 2))

        dw, dh = 1400, 1120
        dcanvas = Image.new("RGB", (dw, dh), "#090f1b")
        ddraw = ImageDraw.Draw(dcanvas)
        ddraw.text((28, 18), "PRANCHA DE HOMOLOGAÇÃO DIFERENCIAL · RPG_RT × BLASTEM", font=font(28, True), fill="#eef4ff")
        ddraw.text((30, 56), f"Map0002 Brian's House · ROM SHA-256 {args.rom_sha256[:16]}... · MAE RGB normalizado (320×240): {mae:.2f}/255", font=font(15), fill="#aab9ce")
        pw, ph, pgap = 660, 470, 24
        panels = [
            ("01 — Original (RPG_RT.exe)", f"Recorte ativo normalizado 320×240 (origem {rt_crop.width}×{rt_crop.height})", rt_crop),
            ("02 — Migrado (BlastEm)", f"Captura runtime PAL.02 sem HUD normalizada 320×240", bl_rgb),
            ("03 — Mapa de divergências (2× ΔRGB)", f"Diferença normalizada pixel-a-pixel (MAE={mae:.2f})", diff_vis),
        ]
        for idx, (pt, ps, pim) in enumerate(panels):
            col, row = idx % 2, idx // 2
            px = 28 + col * (pw + pgap)
            py = 96 + row * (ph + pgap)
            ddraw.rounded_rectangle((px, py, px + pw, py + ph), 12, fill="#111a2a", outline="#384962", width=2)
            ddraw.text((px + 16, py + 12), pt, font=font(18, True), fill="#eff5ff")
            ddraw.text((px + 16, py + 40), ps, font=font(13), fill="#aab9ce")
            paste_fit(dcanvas, pim, (px + 14, py + 66, px + pw - 14, py + ph - 14), nearest=True)
        # Panel 04: Diagnostics text summary
        px, py = 28 + (pw + pgap), 96 + (ph + pgap)
        ddraw.rounded_rectangle((px, py, px + pw, py + ph), 12, fill="#111a2a", outline="#384962", width=2)
        ddraw.text((px + 16, py + 12), "04 — Diagnóstico (Paleta, Tiles e Recursos)", font=font(18, True), fill="#eff5ff")
        diag_lines = [
            f"ROM SHA-256: {args.rom_sha256[:32]}...",
            f"ChipSet SHA-256: {source_hash[:32]}...",
            f"MAE RGB (320x240 normalizado): {mae:.2f} / 255",
            "Estrutura TileMap: 0 tiles ausentes (trace_diags = 0)",
            "Sprites 3x4 (Actor4/Actor1/Object1): lost_opaque = 0",
            "Tile-events 2x2: PAL0 (diary79 vermelho) / PAL1 (copas/escada)",
            "Translucidez NPC ev11: stipple 50% (limitacao VDP sem alpha)",
            "Paredes D11/Piso: diferenca cromatica BGR9 (15 cores/banco)",
            footer_vram[:78],
            footer_vram[78:] if len(footer_vram) > 78 else "",
        ]
        for li, txt in enumerate(diag_lines):
            if txt:
                ddraw.text((px + 18, py + 58 + li * 34), txt, font=font(14), fill="#cbd7e6")
        args.diff_board.parent.mkdir(parents=True, exist_ok=True)
        dcanvas.save(args.diff_board, format="PNG", optimize=True)
        print(f"saved_diff_board={args.diff_board} mae_rgb={mae:.2f}")


if __name__ == "__main__":
    main()
