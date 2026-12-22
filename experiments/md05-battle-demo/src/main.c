#include <genesis.h>
#include "../build/md05_maps_assets.h"
#include "../build/md05_battle_assets.h"
#include "battle_fsm.h"

typedef enum {
    SCENE_FIELD = 0,
    SCENE_BATTLE = 1
} GameScene;

static GameScene scene = SCENE_FIELD;
static BattleContext battle;
static u16 hero_vram_tile;
static u16 goblin_vram_tile;
static u16 prev_joy = 0;
static u16 hero_x = 4;
static u16 hero_y = 7;

static void draw_field_scene(void) {
    const Md03MapAsset *m = &md03_maps[0];
    VDP_clearPlane(BG_B, TRUE);
    VDP_clearPlane(BG_A, TRUE);
    VDP_clearTextAreaBG(WINDOW, 0, 0, 40, 28);
    VDP_setWindowVPos(FALSE, 1);

    for (u16 py = 0; py < m->phys_h; py++) {
        for (u16 px = 0; px < m->phys_w; px++) {
            u16 off = py * m->phys_w + px;
            u16 wb = m->bg_b[off];
            if (wb != 0) {
                VDP_setTileMapXY(BG_B, wb + TILE_USER_INDEX, px, py);
            }
        }
    }

    VDP_setSpriteFull(
        0,
        (s16)(hero_x * 16),
        (s16)(hero_y * 16),
        SPRITE_SIZE(2, 2),
        TILE_ATTR_FULL(PAL1, 0, FALSE, FALSE, hero_vram_tile),
        0
    );
    VDP_updateSprites(1, DMA);
    VDP_drawTextBG(WINDOW, "FIELD: Press A/Start for Battle", 2, 0);
}

static void format_atb_bar(u16 gauge, char *out) {
    u8 filled = (u8)(((u32)gauge * 8u) / MD05_ATB_MAX);
    out[0] = '[';
    for (u8 i = 0; i < 8; i++) {
        out[1 + i] = (i < filled) ? '=' : ' ';
    }
    out[9] = ']';
    out[10] = '\0';
}

static void render_battle_ui(void) {
    if (!battle.ui_dirty) return;
    battle.ui_dirty = 0;

    // Enemy sprites (32x32 -> SPRITE_SIZE(4,4))
    u8 spr_idx = 0;
    const Md05TroopSpec *tr = &md05_troops[battle.troop_index];
    for (u8 i = 0; i < tr->member_count && i < MD05_MAX_ENEMIES; i++) {
        if (!battle.enemies[i].active || battle.enemies[i].dead) continue;
        VDP_setSpriteFull(
            spr_idx,
            (s16)tr->members[i].x,
            (s16)tr->members[i].y,
            SPRITE_SIZE(4, 4),
            TILE_ATTR_FULL(PAL1, 0, FALSE, FALSE, goblin_vram_tile),
            spr_idx + 1
        );
        spr_idx++;
    }
    // Hero sprite on left
    if (!battle.party[0].dead) {
        VDP_setSpriteFull(
            spr_idx,
            48,
            88,
            SPRITE_SIZE(2, 2),
            TILE_ATTR_FULL(PAL1, 0, FALSE, FALSE, hero_vram_tile),
            0
        );
        spr_idx++;
    }
    if (spr_idx > 0) {
        VDP_setSpriteLink(spr_idx - 1, 0);
    }
    VDP_updateSprites(spr_idx, DMA);

    char line[40];
    VDP_clearTextAreaBG(WINDOW, 0, 17, 40, 11);
    VDP_drawTextBG(WINDOW, "  +----------------------------------+", 0, 17);
    sprintf(line, "  %-34s", battle.log_line);
    VDP_drawTextBG(WINDOW, line, 0, 18);

    // Enemy status
    if (battle.enemies[0].active) {
        char ebar[12];
        format_atb_bar(battle.enemies[0].atb_gauge, ebar);
        sprintf(
            line,
            "  FOE:%-8s HP:%03d/%03u %s%s",
            battle.enemies[0].name,
            (int)battle.enemies[0].hp,
            (unsigned)battle.enemies[0].max_hp,
            ebar,
            battle.enemies[0].poison_turns ? " PSN" : ""
        );
        VDP_drawTextBG(WINDOW, line, 0, 19);
    }

    // Hero status
    char hbar[12];
    format_atb_bar(battle.party[0].atb_gauge, hbar);
    sprintf(
        line,
        "  %-6s HP:%03d/%03u MP:%02d %s",
        battle.party[0].name,
        (int)battle.party[0].hp,
        (unsigned)battle.party[0].max_hp,
        (int)battle.party[0].mp,
        hbar
    );
    VDP_drawTextBG(WINDOW, line, 0, 21);

    // Action Menu
    if (battle.state == BATTLE_PLAYER_MENU) {
        static const char *cmds[3] = { "ATTACK", "SKILL:PoisonStrike", "DEFEND" };
        for (u8 c = 0; c < 3; c++) {
            sprintf(line, "  %c %s", (battle.menu_cursor == c) ? '>' : ' ', cmds[c]);
            VDP_drawTextBG(WINDOW, line, 2, 23 + c);
        }
    } else if (battle.state == BATTLE_TARGET_SELECT) {
        VDP_drawTextBG(WINDOW, "  [A: CONFIRM TARGET]  [B: CANCEL]", 2, 24);
    } else if (battle.state == BATTLE_VICTORY) {
        sprintf(line, "  VICTORY! EXP:%lu GOLD:%lu",
            (unsigned long)battle.total_exp, (unsigned long)battle.total_gold);
        VDP_drawTextBG(WINDOW, line, 2, 24);
    }
    VDP_drawTextBG(WINDOW, "  +----------------------------------+", 0, 27);
}

static void enter_battle_scene(void) {
    scene = SCENE_BATTLE;
    VDP_clearPlane(BG_B, TRUE);
    VDP_clearPlane(BG_A, TRUE);
    VDP_clearTextAreaBG(WINDOW, 0, 0, 40, 28);
    VDP_setWindowVPos(TRUE, 17);
    VDP_drawTextBG(WINDOW, "  MD05 ATB BATTLE", 2, 0);
    battle_start(&battle, 0, 0x20260501u);
    render_battle_ui();
}

#ifdef QA_AUTODEMO
typedef struct {
    u16 duration;
    u16 buttons;
} QaStep;

// Deterministic scripted battle walkthrough for BlastEm parity verification:
// Wait on field -> Trigger Battle -> Wait ATB -> Choose Skill (PoisonStrike) -> Target -> Wait ATB -> Attack -> Victory -> Exit back to Field!
static const QaStep qa_battle_script[] = {
    {  25, 0 },           // Field frame
    {   4, BUTTON_A },    // Enter battle (frame ~25)
    { 210, 0 },           // 30f init + ~167f ATB fill -> BATTLE_PLAYER_MENU!
    {   4, BUTTON_DOWN }, // Select SKILL:PoisonStrike
    {  10, 0 },
    {   4, BUTTON_A },    // Confirm Skill -> TARGET_SELECT
    {  10, 0 },
    {   4, BUTTON_A },    // Execute PoisonStrike (MP 30->26, dmg ~24, +POISON!)
    { 240, 0 },           // 45f exec + Goblin turn + Poison tick + ATB fills again -> MENU
    {   4, BUTTON_A },    // Choose ATTACK
    {  10, 0 },
    {   4, BUTTON_A },    // Confirm target -> defeats Goblin -> BATTLE_VICTORY!
    { 130, 0 },           // Victory screen (45f + 75f) -> BATTLE_EXIT -> returns to Field!
};
#define QA_STEP_COUNT (sizeof(qa_battle_script) / sizeof(qa_battle_script[0]))
#endif

int main(bool hardReset) {
    (void)hardReset;

    VDP_setScreenWidth320();
    VDP_setPlaneSize(64, 32, TRUE);
    VDP_setScrollingMode(HSCROLL_PLANE, VSCROLL_PLANE);
    VDP_setTextPlane(WINDOW);

    PAL_setPalette(PAL0, md03_map_palette, DMA);
    PAL_setPalette(PAL1, md03_sprite_palette, DMA);

    VDP_loadTileData(md03_tiles_data, TILE_USER_INDEX, MD03_TILE_COUNT, DMA);
    hero_vram_tile = TILE_USER_INDEX + MD03_TILE_COUNT;
    VDP_loadTileData(md03_hero_sprite_tiles, hero_vram_tile, 4, DMA);
    goblin_vram_tile = hero_vram_tile + 4;
    VDP_loadTileData(md05_enemy_sprite_tiles, goblin_vram_tile, 16, DMA);

    draw_field_scene();

#ifdef QA_AUTODEMO
    u16 qa_idx = 0;
    u16 qa_rem = qa_battle_script[0].duration;
#endif

    while (1) {
        u16 joy = JOY_readJoypad(JOY_1);
#ifdef QA_AUTODEMO
        if (qa_idx < QA_STEP_COUNT && (joy & BUTTON_ALL) == 0) {
            joy = qa_battle_script[qa_idx].buttons;
            if (qa_rem > 0) qa_rem--;
            if (qa_rem == 0) {
                qa_idx++;
                if (qa_idx < QA_STEP_COUNT) qa_rem = qa_battle_script[qa_idx].duration;
            }
        }
#endif
        u16 edge = joy & ~prev_joy;

        if (scene == SCENE_FIELD) {
            if (edge & (BUTTON_A | BUTTON_C | BUTTON_START)) {
                enter_battle_scene();
            }
        } else {
            battle_step_frame(&battle, joy, prev_joy);
            if (battle.state == BATTLE_EXIT) {
                scene = SCENE_FIELD;
                draw_field_scene();
            } else {
                render_battle_ui();
            }
        }

        prev_joy = joy;
        SYS_doVBlankProcess();
    }
    return 0;
}
