#ifndef MD08_BATTLE_LAYOUT_H
#define MD08_BATTLE_LAYOUT_H

#define MD08_LAYOUT_MAX_ENTITIES 4

typedef unsigned char Md08U8;
typedef signed short Md08S16;
typedef unsigned short Md08U16;

typedef struct {
    Md08S16 x;
    Md08S16 y;
    Md08U16 width;
    Md08U16 height;
} Md08BattleRect;

Md08U8 md08_layout_party(
    const Md08U16 *widths,
    const Md08U16 *heights,
    Md08U8 count,
    Md08U16 screen_width,
    Md08U16 field_height,
    Md08BattleRect *out
);

Md08U8 md08_layout_party_authored(
    const Md08S16 *actor_center_x,
    const Md08S16 *actor_center_y,
    const Md08U16 *widths,
    const Md08U16 *heights,
    Md08U8 count,
    Md08U16 screen_width,
    Md08U16 field_height,
    Md08BattleRect *out
);

Md08U8 md08_layout_enemies(
    const Md08S16 *troop_center_x,
    const Md08S16 *troop_center_y,
    const Md08U16 *widths,
    const Md08U16 *heights,
    Md08U8 count,
    Md08U16 screen_width,
    Md08U16 field_height,
    Md08BattleRect *out
);

Md08U8 md08_layout_enemies_auto(
    const Md08U16 *widths,
    const Md08U16 *heights,
    Md08U8 count,
    Md08U16 screen_width,
    Md08U16 field_height,
    Md08BattleRect *out
);

Md08S16 md08_battle_attack_lunge_x(
    const Md08BattleRect *attacker,
    const Md08BattleRect *target,
    Md08U16 max_lunge_px
);

#endif
