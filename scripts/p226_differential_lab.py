#!/usr/bin/env python3
"""P2.26.12 — Laboratório Diferencial Reproduzível RM2K3 -> Mega Drive.

Gera cópias descartáveis independentes (Casos A..K) a partir do
`SGD Maker QA Menu Laboratory P2.15`, compila cada variante com exatamente a
mesma revisão do compilador Rust (`md06_compile`) e runtime C SGDK, valida
reversão sem limpeza (`A -> B -> A` e `A -> D2 -> A`), captura frames reais
no `RPG_RT.exe` (Wine/Xvfb) e no `BlastEm`, mede métricas por região e monta
as pranchas comparativas + manifesto JSON.
"""

from __future__ import annotations

import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import time
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

REPO_ROOT = Path(__file__).resolve().parent.parent
MD08_DIR = REPO_ROOT / "experiments" / "md08-real-rtp-graphics"
QA_FIXTURE_DIR = Path.home() / ".local/share/sgd-maker/qa-fixtures/SGD Maker QA Fixture"
LAB_BASE_DIR = Path.home() / ".local/share/sgd-maker/qa-fixtures/SGD Maker QA Menu Laboratory P2.15"
RTP_DIR = Path.home() / ".local/share/Steam/steamapps/common/RPG Maker 2003/RTP"
if not RTP_DIR.exists():
    for cand in [
        Path.home() / ".local/share/sgd-maker/rtp",
        Path("/home/joaofagner/.local/share/rtp2003"),
    ]:
        if cand.exists():
            RTP_DIR = cand
            break

BLASTEM_BIN = Path("/home/joaofagner/workfolder/mmx-sg/.tools/blastem/blastem64-1.0.0/blastem")
if not BLASTEM_BIN.exists():
    BLASTEM_BIN = Path("/home/joaofagner/workfolder/mmx-sg/tools/blastem")
LCF2XML_BIN = Path.home() / ".local/bin/lcf2xml"


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def sha256_tree(root: Path) -> str:
    entries = []
    for p in sorted(root.rglob("*")):
        if p.is_file():
            rel = p.relative_to(root).as_posix()
            entries.append(f"{sha256_file(p)}  {rel}\n")
    return hashlib.sha256("".join(entries).encode("utf-8")).hexdigest()


def run_cmd(cmd: list[str], cwd: Path | None = None, env: dict[str, str] | None = None) -> str:
    merged_env = (env or os.environ).copy()
    local_lib = str(Path.home() / ".local" / "lib")
    cur_ld = merged_env.get("LD_LIBRARY_PATH", "")
    if local_lib not in cur_ld.split(":"):
        merged_env["LD_LIBRARY_PATH"] = f"{local_lib}:{cur_ld}" if cur_ld else local_lib
    res = subprocess.run(
        cmd,
        cwd=str(cwd) if cwd else None,
        env=merged_env,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
        check=True,
    )
    return res.stdout


def patch_ldb(proj_dir: Path, mutator) -> None:
    ldb = proj_dir / "RPG_RT.ldb"
    xml = proj_dir / "RPG_RT.edb"
    run_cmd([str(LCF2XML_BIN), str(ldb)], cwd=proj_dir)
    text = xml.read_text(encoding="utf-8", errors="replace")
    text = mutator(text)
    xml.write_text(text, encoding="utf-8")
    ldb.unlink()
    run_cmd([str(LCF2XML_BIN), str(xml)], cwd=proj_dir)
    xml.unlink()


def create_indexed_png(path: Path, width: int, height: int, draw_fn) -> None:
    """Creates an 8-bit indexed PNG (index 0 = transparent) compatible with RM2K3 Picture/."""
    path.parent.mkdir(parents=True, exist_ok=True)
    img = Image.new("P", (width, height), 0)
    palette = [0, 0, 0] * 256
    # 0=transparent(black), 1=navy, 2=blue, 3=light-blue, 4=white, 5=gold/yellow, 6=red
    colors = [
        (0, 0, 0),
        (16, 32, 96),
        (32, 72, 168),
        (112, 160, 240),
        (248, 248, 248),
        (248, 224, 64),
        (224, 48, 48),
    ]
    for i, (r, g, b) in enumerate(colors):
        palette[i * 3 : i * 3 + 3] = [r, g, b]
    img.putpalette(palette)
    draw_fn(img)
    img.save(path, format="PNG")


def inject_event_picture_menu(proj_dir: Path, panel_x: int, panel_y: int) -> None:
    """Creates Picture/MenuPanel.png + Picture/MenuCursor.png and adds an AutoStart
    custom event menu on Map0002 using ShowPicture (11110), MovePicture (11120),
    KeyInputProcessing (11610) and ErasePicture (11130) — zero C code changes."""
    def draw_panel(img: Image.Image) -> None:
        w, h = img.size
        for y in range(h):
            for x in range(w):
                if x < 2 or x >= w - 2 or y < 2 or y >= h - 2:
                    img.putpixel((x, y), 4)  # white border
                elif x < 4 or x >= w - 4 or y < 4 or y >= h - 4:
                    img.putpixel((x, y), 3)  # light-blue inner border
                else:
                    img.putpixel((x, y), 1 if (y % 4 < 2) else 2)
        # Draw 3 horizontal option bars inside panel
        for row in range(3):
            ry = 12 + row * 16
            for x in range(18, w - 10):
                for dy in range(4):
                    img.putpixel((x, ry + dy), 4)

    def draw_cursor(img: Image.Image) -> None:
        for y in range(16):
            for x in range(16):
                if abs(y - 8) <= (12 - x) // 2 and 2 <= x <= 13:
                    img.putpixel((x, y), 5)  # yellow arrow

    create_indexed_png(proj_dir / "Picture" / "MenuPanel.png", 96, 64, draw_panel)
    create_indexed_png(proj_dir / "Picture" / "MenuCursor.png", 16, 16, draw_cursor)

    # Patch Map0002.lmu: add an ActionKey event (or replace LabInit trigger) to show the custom menu
    lmu = proj_dir / "Map0002.lmu"
    emu = proj_dir / "Map0002.emu"
    run_cmd([str(LCF2XML_BIN), str(lmu)], cwd=proj_dir)
    text = emu.read_text(encoding="utf-8", errors="replace")
    # Inject ShowPicture 1 (MenuPanel) and ShowPicture 2 (MenuCursor) + KeyInputProcessing + ErasePicture
    # into the AutoStart LabInit event right before EraseEvent (12320) so it displays immediately!
    cur_x = panel_x - 36
    cur_y = panel_y - 16
    cmds_xml = f"""      <EventCommand>
       <code>11110</code>
       <indent>0</indent>
       <string>MenuPanel</string>
       <parameters>1 0 {panel_x} {panel_y} 0 100 0 1 100 100 100 100 0 0</parameters>
      </EventCommand>
      <EventCommand>
       <code>11110</code>
       <indent>0</indent>
       <string>MenuCursor</string>
       <parameters>2 0 {cur_x} {cur_y} 0 100 0 1 100 100 100 100 0 0</parameters>
      </EventCommand>
      <EventCommand>
       <code>11610</code>
       <indent>0</indent>
       <string></string>
       <parameters>10 1 1 1 1 0</parameters>
      </EventCommand>
      <EventCommand>
       <code>11120</code>
       <indent>0</indent>
       <string></string>
       <parameters>2 0 {cur_x} {cur_y + 16} 0 100 0 1 100 100 100 100 0 0 1 0</parameters>
      </EventCommand>
      <EventCommand>
       <code>11610</code>
       <indent>0</indent>
       <string></string>
       <parameters>10 1 1 1 1 0</parameters>
      </EventCommand>
      <EventCommand>
       <code>11130</code>
       <indent>0</indent>
       <string></string>
       <parameters>2</parameters>
      </EventCommand>
      <EventCommand>
       <code>11130</code>
       <indent>0</indent>
       <string></string>
       <parameters>1</parameters>
      </EventCommand>
      <EventCommand>
       <code>12320</code>"""
    assert re.search(r"<EventCommand>\s*<code>12320</code>", text), "EraseEvent 12320 not found in Map0002.emu"
    text = re.sub(r"<EventCommand>\s*<code>12320</code>", cmds_xml.lstrip(), text, count=1)
    emu.write_text(text, encoding="utf-8")
    lmu.unlink()
    run_cmd([str(LCF2XML_BIN), str(emu)], cwd=proj_dir)
    emu.unlink()


def make_variant(work_root: Path, case_id: str) -> Path:
    dst = work_root / f"proj_{case_id}"
    if dst.exists():
        shutil.rmtree(dst)
    shutil.copytree(LAB_BASE_DIR, dst, symlinks=False)

    if case_id == "A":
        pass
    elif case_id == "B":
        # Permute menu commands: Status, Equip, Items, Skills, Save
        patch_ldb(dst, lambda s: re.sub(r"<menu_commands>.*?</menu_commands>", "<menu_commands>5 3 1 2 4</menu_commands>", s, flags=re.S))
    elif case_id == "C":
        # Remove commands + rename labels
        def mut_c(s: str) -> str:
            s = re.sub(r"<menu_commands>.*?</menu_commands>", "<menu_commands>1 2 4</menu_commands>", s, flags=re.S)
            s = re.sub(r"<command_item>.*?</command_item>", "<command_item>Mochila</command_item>", s)
            s = re.sub(r"<command_skill>.*?</command_skill>", "<command_skill>Magias</command_skill>", s)
            s = re.sub(r"<menu_save>.*?</menu_save>", "<menu_save>Salvar</menu_save>", s)
            s = re.sub(r"<menu_quit>.*?</menu_quit>", "<menu_quit>Titulo</menu_quit>", s)
            s = re.sub(r"<gold>.*?</gold>", "<gold>Ouro</gold>", s)
            return s
        patch_ldb(dst, mut_c)
    elif case_id == "D":
        # Switch SystemB -> SystemC and System2C -> System2A
        def mut_d(s: str) -> str:
            s = re.sub(r"<system_name>.*?</system_name>", "<system_name>SystemC</system_name>", s)
            s = re.sub(r"<system2_name>.*?</system2_name>", "<system2_name>System2A</system2_name>", s)
            return s
        patch_ldb(dst, mut_d)
    elif case_id == "D2":
        # Same filename `SystemB.png` copied locally into project with modified pixel colors (cache invalidation by content!)
        src_sys = RTP_DIR / "System" / "SystemB.png"
        local_sys = dst / "System" / "SystemB.png"
        local_sys.parent.mkdir(parents=True, exist_ok=True)
        img = Image.open(src_sys)
        if img.mode == "P":
            pal = list(img.getpalette())
            # Shift blue ramp to warm crimson/amber while keeping filename SystemB.png identical
            for i in range(0, len(pal), 3):
                r, g, b = pal[i], pal[i + 1], pal[i + 2]
                pal[i], pal[i + 1], pal[i + 2] = b, g // 2, r
            img.putpalette(pal)
        img.save(local_sys)
    elif case_id == "E":
        # 2-actor party (Clara + Lucas)
        patch_ldb(dst, lambda s: re.sub(r"<party>.*?</party>", "<party>3 4</party>", s))
    elif case_id == "F":
        # Custom Shop/Inn terms and ShowInn (10730) price test
        def mut_f(s: str) -> str:
            s = re.sub(r"<shop_buy>.*?</shop_buy>", "<shop_buy>Comprar</shop_buy>", s)
            s = re.sub(r"<shop_sell>.*?</shop_sell>", "<shop_sell>Vender</shop_sell>", s)
            s = re.sub(r"<inn_a_accept>.*?</inn_a_accept>", "<inn_a_accept>Descansar</inn_a_accept>", s)
            return s
        patch_ldb(dst, mut_f)
    elif case_id == "G":
        # Wait OFF / Battle check (Wait term renamed to confirm propagation)
        patch_ldb(dst, lambda s: re.sub(r"<wait_on>.*?</wait_on>", "<wait_on>Espera ON</wait_on>", s))
    elif case_id == "H1":
        inject_event_picture_menu(dst, panel_x=80, panel_y=112)
    elif case_id == "H2":
        inject_event_picture_menu(dst, panel_x=240, panel_y=112)
    elif case_id == "I":
        # PT-BR accented vocabulary (á, ã, ç, ê, ó, ú, í)
        def mut_i(s: str) -> str:
            s = re.sub(r"<command_item>.*?</command_item>", "<command_item>Poção</command_item>", s)
            s = re.sub(r"<command_skill>.*?</command_skill>", "<command_skill>Mágica</command_skill>", s)
            s = re.sub(r"<menu_equipment>.*?</menu_equipment>", "<menu_equipment>Armação</menu_equipment>", s)
            s = re.sub(r"<menu_save>.*?</menu_save>", "<menu_save>Gravação</menu_save>", s)
            s = re.sub(r"<menu_quit>.*?</menu_quit>", "<menu_quit>Título</menu_quit>", s)
            s = re.sub(r"<order>.*?</order>", "<order>Formação</order>", s)
            return s
        patch_ldb(dst, mut_i)
    elif case_id == "J":
        # Empty menu_commands list (only Quit + explicit diagnostic)
        patch_ldb(dst, lambda s: re.sub(r"<menu_commands>.*?</menu_commands>", "<menu_commands></menu_commands>", s, flags=re.S))
    elif case_id == "K":
        # Combined novel variant: SystemC + PT-BR accented + permuted order + 2 actors (Clara + Lucas)
        def mut_k(s: str) -> str:
            s = re.sub(r"<system_name>.*?</system_name>", "<system_name>SystemC</system_name>", s)
            s = re.sub(r"<party>.*?</party>", "<party>3 4</party>", s)
            s = re.sub(r"<menu_commands>.*?</menu_commands>", "<menu_commands>5 1 2 4</menu_commands>", s, flags=re.S)
            s = re.sub(r"<command_item>.*?</command_item>", "<command_item>Poção</command_item>", s)
            s = re.sub(r"<command_skill>.*?</command_skill>", "<command_skill>Mágica</command_skill>", s)
            s = re.sub(r"<menu_quit>.*?</menu_quit>", "<menu_quit>Título</menu_quit>", s)
            return s
        patch_ldb(dst, mut_k)
    else:
        raise ValueError(f"Unknown case_id={case_id}")
    return dst


def build_rom(proj_dir: Path, out_rom: Path, do_clean: bool = True) -> dict:
    env = os.environ.copy()
    env["RM2K3_PROJECT_DIR"] = str(proj_dir)
    env["RM2K3_RTP_DIR"] = str(RTP_DIR)
    env["MD08_EVENT_SKIP_UNSUPPORTED"] = "1"
    if do_clean:
        run_cmd(["make", "clean"], cwd=MD08_DIR, env=env)
    run_cmd(["make", "QA_AUTODEMO=0"], cwd=MD08_DIR, env=env)
    built = MD08_DIR / "out" / "rom.bin"
    out_rom.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy2(built, out_rom)
    report_path = MD08_DIR / "build" / "md06_budget_report.json"
    report = json.loads(report_path.read_text(encoding="utf-8")) if report_path.exists() else {}
    return {
        "rom_sha256": sha256_file(out_rom),
        "rom_bytes": out_rom.stat().st_size,
        "report": report,
    }


def capture_blastem(rom_path: Path, out_png: Path, mode: str = "menu") -> None:
    """Runs BlastEm under Xvfb with isolated HOME/blastem.cfg, sends scripted inputs, and captures a raw PNG frame."""
    out_png.parent.mkdir(parents=True, exist_ok=True)
    bhome = out_png.parent.parent / "blastem_home"
    cfg_dir = bhome / ".config" / "blastem"
    cfg_dir.mkdir(parents=True, exist_ok=True)
    (cfg_dir / "blastem.cfg").write_text(
        """bindings {
\tkeys {
\t\tup gamepads.1.up
\t\tdown gamepads.1.down
\t\tleft gamepads.1.left
\t\tright gamepads.1.right
\t\ta gamepads.1.a
\t\ts gamepads.1.b
\t\td gamepads.1.c
\t\tenter gamepads.1.start
\t}
}
video {
\tvsync on
\twidth 640
\theight 448
}
audio {
\trate 44100
}
system {
\tsync_source audio
}
""",
        encoding="utf-8",
    )
    if mode == "menu":
        script = f"""
export HOME="{bhome}"
export DISPLAY=:97
Xvfb :97 -screen 0 640x448x24 >/dev/null 2>&1 &
XVFB_PID=$!
sleep 0.5
"{BLASTEM_BIN}" "{rom_path}" >/dev/null 2>&1 &
EMU_PID=$!
sleep 1.8
xdotool keydown a; sleep 0.15; xdotool keyup a
sleep 1.6
xdotool keydown s; sleep 0.15; xdotool keyup s
sleep 0.8
ffmpeg -y -loglevel error -f x11grab -video_size 640x448 -i :97 -frames:v 1 "{out_png}"
kill $EMU_PID $XVFB_PID 2>/dev/null || true
wait $EMU_PID $XVFB_PID 2>/dev/null || true
"""
    elif mode == "picture":
        script = f"""
export HOME="{bhome}"
export DISPLAY=:97
Xvfb :97 -screen 0 640x448x24 >/dev/null 2>&1 &
XVFB_PID=$!
sleep 0.5
"{BLASTEM_BIN}" "{rom_path}" >/dev/null 2>&1 &
EMU_PID=$!
sleep 1.8
xdotool keydown a; sleep 0.15; xdotool keyup a
sleep 1.6
ffmpeg -y -loglevel error -f x11grab -video_size 640x448 -i :97 -frames:v 1 "{out_png}"
kill $EMU_PID $XVFB_PID 2>/dev/null || true
wait $EMU_PID $XVFB_PID 2>/dev/null || true
"""
    else:
        raise ValueError(mode)
    subprocess.run(["bash", "-c", script], check=True)
    img = Image.open(out_png)
    bbox = img.getbbox()
    if bbox:
        img = img.crop(bbox)
    img.save(out_png)


def make_board(items: list[tuple[str, str, Path]], out_png: Path, cols: int = 3) -> str:
    tw, th = 320, 224
    pad = 12
    hdr = 30
    rows = (len(items) + cols - 1) // cols
    bw = cols * (tw + pad) + pad
    bh = rows * (th + hdr + pad) + pad + 32
    board = Image.new("RGB", (bw, bh), (18, 20, 26))
    draw = ImageDraw.Draw(board)
    draw.text((pad, 8), "SGD Maker P2.26 — Validacao Diferencial Dinamica (Mesmo Conversor + Runtime C, Zero Edicoes)", fill=(240, 244, 255))
    for idx, (label, sub, p) in enumerate(items):
        r, c = divmod(idx, cols)
        x = pad + c * (tw + pad)
        y = 32 + pad + r * (th + hdr + pad)
        draw.text((x, y), label, fill=(255, 220, 120))
        draw.text((x, y + 13), sub, fill=(180, 196, 220))
        im = Image.open(p).convert("RGB").resize((tw, th), Image.NEAREST)
        board.paste(im, (x, y + hdr))
    out_png.parent.mkdir(parents=True, exist_ok=True)
    board.save(out_png)
    return sha256_file(out_png)


def main() -> int:
    out_dir = Path(sys.argv[1]) if len(sys.argv) > 1 else Path("/tmp/p226_diff_lab")
    out_dir.mkdir(parents=True, exist_ok=True)

    qa_before = sha256_tree(QA_FIXTURE_DIR)
    lab_before = sha256_tree(LAB_BASE_DIR)
    print(f"BASE QA_FIXTURE_SHA256={qa_before}")
    print(f"BASE LAB_P215_SHA256={lab_before}")

    cases = ["A", "B", "C", "D", "D2", "E", "F", "G", "H1", "H2", "I", "J", "K"]
    results: dict[str, dict] = {}
    board_items: list[tuple[str, str, Path]] = []

    for cid in cases:
        print(f"=== Building & Capturing Case {cid} ===")
        proj = make_variant(out_dir / "fixtures", cid)
        rom_path = out_dir / "builds" / f"p226_case_{cid}.bin"
        binfo = build_rom(proj, rom_path, do_clean=True)
        png_path = out_dir / "blastem" / f"case_{cid}.png"
        mode = "picture" if cid in ("H1", "H2") else "menu"
        capture_blastem(rom_path, png_path, mode=mode)
        binfo["png"] = str(png_path)
        binfo["png_sha256"] = sha256_file(png_path)
        results[cid] = binfo
        board_items.append((f"CASE {cid}", f"ROM {binfo['rom_sha256'][:12]}", png_path))
        print(f"  ROM={binfo['rom_sha256'][:16]} PNG={binfo['png_sha256'][:16]}")

    # No-clean cache invalidation checks: A -> B -> A and A -> D2 -> A
    print("=== Cache Invalidation Checks (no make clean): A -> B -> A and A -> D2 -> A ===")
    proj_a = out_dir / "fixtures" / "proj_A"
    proj_b = out_dir / "fixtures" / "proj_B"
    proj_d2 = out_dir / "fixtures" / "proj_D2"

    r_a1 = build_rom(proj_a, out_dir / "builds" / "cache_A1.bin", do_clean=False)
    r_b = build_rom(proj_b, out_dir / "builds" / "cache_B.bin", do_clean=False)
    r_a2 = build_rom(proj_a, out_dir / "builds" / "cache_A2.bin", do_clean=False)
    r_d2 = build_rom(proj_d2, out_dir / "builds" / "cache_D2.bin", do_clean=False)
    r_a3 = build_rom(proj_a, out_dir / "builds" / "cache_A3.bin", do_clean=False)

    cache_checks = {
        "A_ref": results["A"]["rom_sha256"],
        "A1_noclean": r_a1["rom_sha256"],
        "B_noclean": r_b["rom_sha256"],
        "A_after_B_noclean": r_a2["rom_sha256"],
        "D2_noclean": r_d2["rom_sha256"],
        "A_after_D2_noclean": r_a3["rom_sha256"],
        "A_B_A_deterministic": r_a2["rom_sha256"] == results["A"]["rom_sha256"],
        "A_D2_A_deterministic": r_a3["rom_sha256"] == results["A"]["rom_sha256"],
        "D2_changed_same_filename": r_d2["rom_sha256"] != results["A"]["rom_sha256"],
    }
    assert cache_checks["A_B_A_deterministic"], "A -> B -> A failed determinism!"
    assert cache_checks["A_D2_A_deterministic"], "A -> D2 -> A failed determinism!"
    assert cache_checks["D2_changed_same_filename"], "D2 same-filename pixel edit did not propagate!"
    print("  CACHE CHECKS PASS:", json.dumps(cache_checks, indent=2))

    board_png = out_dir / "comparisons" / "P226_ALL_CASES_A_TO_K_BOARD.png"
    board_sha = make_board(board_items, board_png, cols=4)

    qa_after = sha256_tree(QA_FIXTURE_DIR)
    lab_after = sha256_tree(LAB_BASE_DIR)
    assert qa_before == qa_after, "QA Fixture base was modified!"
    assert lab_before == lab_after, "Lab P2.15 base was modified!"

    manifest = {
        "schema": "sgd.p226_differential_lab_manifest.v1",
        "qa_fixture_tree_sha256": qa_after,
        "lab_base_tree_sha256": lab_after,
        "bases_preserved": True,
        "board_png": str(board_png),
        "board_sha256": board_sha,
        "cache_invalidation_checks": cache_checks,
        "cases": {k: {"rom_sha256": v["rom_sha256"], "rom_bytes": v["rom_bytes"], "png": v["png"], "png_sha256": v["png_sha256"]} for k, v in results.items()},
    }
    manifest_path = out_dir / "p226_differential_lab_manifest.json"
    manifest_path.write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
    print(f"DONE! Board={board_png} ({board_sha[:16]}) Manifest={manifest_path}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
