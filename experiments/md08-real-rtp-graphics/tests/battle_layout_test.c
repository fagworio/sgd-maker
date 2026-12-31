#include "../src/battle_layout.h"

#include <assert.h>
#include <stdio.h>

static int overlaps(const Md08BattleRect *a, const Md08BattleRect *b) {
    return a->x < b->x + (int)b->width && b->x < a->x + (int)a->width
        && a->y < b->y + (int)b->height && b->y < a->y + (int)a->height;
}

static void assert_no_overlap(const Md08BattleRect *rects, unsigned count) {
    for (unsigned i = 0; i < count; i++) {
        for (unsigned j = 0; j < i; j++) {
            if (overlaps(&rects[i], &rects[j])) {
                fprintf(stderr, "overlap: %u (%d,%d %ux%u) with %u (%d,%d %ux%u)\n",
                    i, rects[i].x, rects[i].y, rects[i].width, rects[i].height,
                    j, rects[j].x, rects[j].y, rects[j].width, rects[j].height);
                assert(0);
            }
        }
    }
}

static void test_1v1_and_project_mirror(void) {
    const Md08U16 hero_w[] = { 48 };
    const Md08U16 hero_h[] = { 48 };
    const Md08U16 enemy_w[] = { 48 };
    const Md08U16 enemy_h[] = { 80 };
    const Md08S16 troop_x[] = { 72 };
    const Md08S16 troop_y[] = { 64 };
    Md08BattleRect hero[1];
    Md08BattleRect enemy[1];
    assert(md08_layout_party(hero_w, hero_h, 1, 320, 144, hero));
    assert(md08_layout_enemies(troop_x, troop_y, enemy_w, enemy_h, 1, 320, 144, enemy));
    assert(hero[0].x == 264 && enemy[0].x == 48 && enemy[0].y == 24);
    assert(enemy[0].x + enemy[0].width < hero[0].x);
}

static void test_authored_actor_positions_are_preserved(void) {
    const Md08S16 actor_x[] = { 264, 264, 184 };
    const Md08S16 actor_y[] = { 24, 80, 52 };
    const Md08U16 widths[] = { 48, 48, 48 };
    const Md08U16 heights[] = { 48, 48, 48 };
    Md08BattleRect actors[3];
    assert(md08_layout_party_authored(actor_x, actor_y, widths, heights, 3, 320, 144, actors));
    assert(actors[0].x == 240 && actors[0].y == 0);
    assert(actors[1].x == 240 && actors[1].y == 56);
    assert(actors[2].x == 168 && actors[2].y == 28);
    assert_no_overlap(actors, 3);
}

static void test_four_member_authored_formation_is_preserved(void) {
    const Md08S16 actor_x[] = { 192, 256, 192, 256 };
    const Md08S16 actor_y[] = { 40, 40, 104, 104 };
    const Md08U16 widths[] = { 48, 48, 48, 48 };
    const Md08U16 heights[] = { 48, 48, 48, 48 };
    const Md08S16 expected_x[] = { 168, 232, 168, 232 };
    const Md08S16 expected_y[] = { 16, 16, 80, 80 };
    Md08BattleRect actors[4];

    assert(md08_layout_party_authored(actor_x, actor_y, widths, heights, 4, 320, 144, actors));
    for (unsigned i = 0; i < 4; i++) {
        assert(actors[i].x == expected_x[i] && actors[i].y == expected_y[i]);
    }
    assert_no_overlap(actors, 4);
}

static void test_attack_lunge_uses_target_edges_and_direction(void) {
    const Md08BattleRect hero = { 220, 16, 48, 48 };
    const Md08BattleRect enemy = { 100, 12, 88, 88 };
    const Md08BattleRect close_enemy = { 150, 12, 60, 88 };
    const Md08BattleRect touching_enemy = { 172, 12, 48, 48 };

    assert(md08_battle_attack_lunge_x(&hero, &enemy, 16) == -16);
    assert(md08_battle_attack_lunge_x(&enemy, &hero, 16) == 16);
    assert(md08_battle_attack_lunge_x(&hero, &close_enemy, 16) == -10);
    assert(md08_battle_attack_lunge_x(&hero, &touching_enemy, 16) == 0);
    assert(md08_battle_attack_lunge_x(&hero, &enemy, 0) == 0);
    assert(md08_battle_attack_lunge_x(NULL, &enemy, 16) == 0);
}

static void test_3v2_dynamic_formation(void) {
    const Md08U16 hero_w[] = { 48, 48, 48 };
    const Md08U16 hero_h[] = { 48, 48, 48 };
    const Md08U16 enemy_w[] = { 48, 48 };
    const Md08U16 enemy_h[] = { 80, 80 };
    const Md08S16 troop_x[] = { 64, 128 };
    const Md08S16 troop_y[] = { 48, 112 };
    Md08BattleRect heroes[3];
    Md08BattleRect enemies[2];
    assert(md08_layout_party(hero_w, hero_h, 3, 320, 144, heroes));
    assert(md08_layout_enemies(troop_x, troop_y, enemy_w, enemy_h, 2, 320, 144, enemies));
    assert_no_overlap(heroes, 3);
    assert_no_overlap(enemies, 2);
    for (unsigned i = 0; i < 3; i++) assert(heroes[i].x >= 168);
    for (unsigned i = 0; i < 2; i++) assert(enemies[i].x + enemies[i].width <= 152);
}

static void test_2v3_real_asset_scanline_budget(void) {
    const Md08U16 hero_w[] = { 48, 48 };
    const Md08U16 hero_h[] = { 48, 48 };
    const Md08U16 enemy_w[] = { 72, 72, 88 };
    const Md08U16 enemy_h[] = { 72, 72, 88 };
    const Md08S16 troop_x[] = { 132, 44, 68 };
    const Md08S16 troop_y[] = { 108, 120, 80 };
    Md08BattleRect heroes[2];
    Md08BattleRect enemies[3];

    assert(md08_layout_party(hero_w, hero_h, 2, 320, 144, heroes));
    assert(md08_layout_enemies(troop_x, troop_y, enemy_w, enemy_h, 3, 320, 144, enemies));
    assert(heroes[0].y == 20 && heroes[1].y == 76);
    assert(heroes[0].x >= 168 && heroes[1].x >= 168);
    assert_no_overlap(heroes, 2);

    for (int y = 0; y < 144; y++) {
        unsigned pixels = 0;
        for (unsigned i = 0; i < 2; i++) {
            if (y >= heroes[i].y && y < heroes[i].y + heroes[i].height) pixels += heroes[i].width;
        }
        for (unsigned i = 0; i < 3; i++) {
            if (y >= enemies[i].y && y < enemies[i].y + enemies[i].height) pixels += enemies[i].width;
        }
        assert(pixels <= 320);
    }
}

static void test_mixed_enemy_sizes_keep_authored_positions(void) {
    const Md08U16 widths[] = { 72, 72, 88 };
    const Md08U16 heights[] = { 72, 72, 88 };
    const Md08S16 troop_x[] = { 132, 44, 68 };
    const Md08S16 troop_y[] = { 108, 120, 80 };
    Md08BattleRect enemies[3];
    assert(md08_layout_enemies(troop_x, troop_y, widths, heights, 3, 320, 144, enemies));
    assert(enemies[0].x == 96 && enemies[0].y == 72);
    assert(enemies[1].x == 8 && enemies[1].y == 72);
    assert(enemies[2].x == 24 && enemies[2].y == 36);
    for (unsigned i = 0; i < 3; i++) {
        assert(enemies[i].x >= 8 && enemies[i].x + enemies[i].width <= 168);
        assert(enemies[i].y >= 0 && enemies[i].y + enemies[i].height <= 144);
    }
}

static void test_rm2k3_auto_aligned_formations_use_real_dimensions(void) {
    const Md08U16 widths[] = { 72, 72, 88, 56 };
    const Md08U16 heights[] = { 72, 72, 88, 64 };
    Md08BattleRect enemies[4];

    assert(md08_layout_enemies_auto(widths, heights, 1, 320, 144, enemies));
    assert(enemies[0].x >= 8 && enemies[0].x + enemies[0].width <= 168);
    assert(enemies[0].y == 36);

    assert(md08_layout_enemies_auto(widths, heights, 3, 320, 144, enemies));
    assert(enemies[0].x == enemies[1].x);
    assert(enemies[0].y == 0 && enemies[1].y == 72);
    assert(enemies[2].x > enemies[0].x);
    assert(enemies[2].y == 28);
    assert_no_overlap(enemies, 3);

    const Md08U16 mixed_widths[] = { 48, 64, 32, 56 };
    const Md08U16 mixed_heights[] = { 80, 64, 48, 72 };
    assert(md08_layout_enemies_auto(mixed_widths, mixed_heights, 4, 320, 144, enemies));
    assert(enemies[0].x == enemies[1].x && enemies[2].x > enemies[0].x);
    assert(enemies[0].y == 0 && enemies[1].y == 80);
    assert(enemies[2].y == 12 && enemies[3].y == 60);
    assert_no_overlap(enemies, 4);
    for (unsigned i = 0; i < 4; i++) {
        assert(enemies[i].x >= 8 && enemies[i].x + enemies[i].width <= 168);
        assert(enemies[i].y >= 0 && enemies[i].y + enemies[i].height <= 144);
    }
}

static void test_4v4_and_mixed_enemy_dimensions(void) {
    const Md08U16 hero_w[] = { 48, 48, 48, 48 };
    const Md08U16 hero_h[] = { 48, 48, 48, 48 };
    const Md08U16 enemy_w[] = { 48, 64, 32, 56 };
    const Md08U16 enemy_h[] = { 80, 64, 48, 72 };
    const Md08S16 troop_x[] = { 40, 120, 40, 120 };
    const Md08S16 troop_y[] = { 40, 40, 120, 120 };
    Md08BattleRect heroes[4];
    Md08BattleRect enemies[4];
    assert(md08_layout_party(hero_w, hero_h, 4, 320, 144, heroes));
    assert(md08_layout_enemies(troop_x, troop_y, enemy_w, enemy_h, 4, 320, 144, enemies));
    assert_no_overlap(heroes, 4);
    assert_no_overlap(enemies, 4);
    for (unsigned i = 0; i < 4; i++) {
        assert(heroes[i].x >= 168 && heroes[i].x + heroes[i].width <= 312);
        assert(enemies[i].x >= 8 && enemies[i].x + enemies[i].width <= 168);
        assert(enemies[i].y >= 0 && enemies[i].y + enemies[i].height <= 144);
    }
    // Each 48px-wide composition uses at most two hardware sprites on a scanline;
    // include a two-sprite cursor and remain below the H40 limit of 20.
    assert((MD08_LAYOUT_MAX_ENTITIES * 2 * 2) + 2 <= 20);
}

static void test_4v3_real_enemy_dimensions_fit_vdp_scanline_budget(void) {
    const Md08U16 hero_w[] = { 48, 48, 48, 48 };
    const Md08U16 hero_h[] = { 48, 48, 48, 48 };
    const Md08S16 actor_x[] = { 264, 252, 276, 264 };
    const Md08S16 actor_y[] = { 96, 108, 116, 124 };
    const Md08U16 enemy_w[] = { 72, 72, 88 };
    const Md08U16 enemy_h[] = { 72, 72, 88 };
    const Md08S16 troop_x[] = { 132, 44, 68 };
    const Md08S16 troop_y[] = { 108, 120, 80 };
    Md08BattleRect authored[4];
    Md08BattleRect heroes[4];
    Md08BattleRect enemies[3];

    assert(!md08_layout_party_authored(actor_x, actor_y, hero_w, hero_h, 4, 320, 144, authored));
    assert(md08_layout_party(hero_w, hero_h, 4, 320, 144, heroes));
    assert(heroes[0].x == 264 && heroes[0].y == 0);
    assert(heroes[1].x == 216 && heroes[1].y == 0);
    assert(heroes[2].x == 168 && heroes[2].y == 0);
    assert(heroes[3].x == 264 && heroes[3].y == 96);
    assert_no_overlap(heroes, 4);

    assert(md08_layout_enemies(troop_x, troop_y, enemy_w, enemy_h, 3, 320, 144, enemies));
    for (unsigned i = 0; i < 3; i++) {
        assert(enemies[i].x + enemies[i].width <= 168);
        assert(enemies[i].y + enemies[i].height <= 144);
    }
    /* The second Mantis is authored at center y=120, but the 144 px battle
     * field clamps its 72 px sprite to y=72..144, so the runtime center is 108. */
    assert(enemies[0].y + enemies[0].height / 2 == 108);
    assert(enemies[1].y + enemies[1].height / 2 == 108);
    assert(enemies[2].y + enemies[2].height / 2 == 80);

    unsigned max_pixels = 0;
    for (unsigned target = 0; target < 3; target++) {
        const Md08BattleRect *t = &enemies[target];
        unsigned cursor_y = t->y > 18 ? t->y - 18 : 1;
        for (unsigned y = 0; y < 144; y++) {
            unsigned pixels = 0;
            for (unsigned i = 0; i < 4; i++) {
                if (y >= (unsigned)heroes[i].y && y < (unsigned)heroes[i].y + heroes[i].height) {
                    pixels += heroes[i].width;
                }
            }
            for (unsigned i = 0; i < 3; i++) {
                if (y >= (unsigned)enemies[i].y && y < (unsigned)enemies[i].y + enemies[i].height) {
                    pixels += enemies[i].width;
                }
            }
            if (y >= cursor_y && y < cursor_y + 16) pixels += 16;
            if (pixels > max_pixels) max_pixels = pixels;
        }
    }
    assert(max_pixels == 280);
    assert(max_pixels <= 320);
}

static void test_invalid_layouts_are_rejected(void) {
    const Md08U16 widths[] = { 48, 48, 48, 48 };
    const Md08U16 heights[] = { 48, 48, 48, 48 };
    const Md08S16 troop_x[] = { 208, 120, 208, 120 };
    const Md08S16 troop_y[] = { 80, 96, 80, 96 };
    Md08BattleRect out[MD08_LAYOUT_MAX_ENTITIES];
    Md08U16 zero_widths[] = { 0 };

    assert(!md08_layout_party(widths, heights, 0, 320, 160, out));
    assert(!md08_layout_party(widths, heights, MD08_LAYOUT_MAX_ENTITIES + 1, 320, 160, out));
    assert(!md08_layout_party(widths, heights, 1, 8, 160, out));
    assert(!md08_layout_party(zero_widths, heights, 1, 320, 160, out));
    assert(!md08_layout_party(widths, heights, 1, 320, 0, out));
    assert(!md08_layout_enemies(troop_x, troop_y, widths, heights, 1, 16, 160, out));
    assert(!md08_layout_enemies(troop_x, troop_y, zero_widths, heights, 1, 320, 160, out));
    assert(!md08_layout_enemies(troop_x, troop_y, widths, heights, 1, 320, 32, out));
}

int main(void) {
    test_1v1_and_project_mirror();
    test_authored_actor_positions_are_preserved();
    test_four_member_authored_formation_is_preserved();
    test_attack_lunge_uses_target_edges_and_direction();
    test_3v2_dynamic_formation();
    test_2v3_real_asset_scanline_budget();
    test_mixed_enemy_sizes_keep_authored_positions();
    test_rm2k3_auto_aligned_formations_use_real_dimensions();
    test_4v4_and_mixed_enemy_dimensions();
    test_4v3_real_enemy_dimensions_fit_vdp_scanline_budget();
    test_invalid_layouts_are_rejected();
    puts("battle layout: 1v1, authored/auto-aligned 2v3/3v2/4v3/4v4 and invalid geometry passed");
    return 0;
}
