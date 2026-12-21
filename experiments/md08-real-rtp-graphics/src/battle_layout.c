#include "battle_layout.h"

static Md08U8 rects_overlap(const Md08BattleRect *a, const Md08BattleRect *b) {
    return (Md08U8)(a->x < b->x + (Md08S16)b->width
        && b->x < a->x + (Md08S16)a->width
        && a->y < b->y + (Md08S16)b->height
        && b->y < a->y + (Md08S16)a->height);
}

Md08U8 md08_layout_party(
    const Md08U16 *widths,
    const Md08U16 *heights,
    Md08U8 count,
    Md08U16 screen_width,
    Md08U16 field_height,
    Md08BattleRect *out
) {
    if (!widths || !heights || !out || count == 0 || count > MD08_LAYOUT_MAX_ENTITIES
        || screen_width < 32 || screen_width > 32767 || field_height == 0 || field_height > 32767) return 0;

    Md08U16 max_width = 0;
    Md08U16 max_height = 0;
    for (Md08U8 i = 0; i < count; i++) {
        if (widths[i] == 0 || heights[i] == 0) return 0;
        if (widths[i] > max_width) max_width = widths[i];
        if (heights[i] > max_height) max_height = heights[i];
    }

    const Md08U16 right_edge = (Md08U16)(screen_width - 8);
    const Md08U16 right_region_left = (Md08U16)(screen_width / 2 + 8);
    if (count == 4 && max_width <= (Md08U16)((right_edge - right_region_left) / 3)
        && max_height <= (Md08U16)(field_height / 2)) {
        for (Md08U8 i = 0; i < count; i++) {
            Md08U8 column = i < 3 ? i : 0;
            Md08U16 x = (Md08U16)(right_edge - widths[i] - column * max_width);
            Md08U16 y = i < 3 ? 0 : (Md08U16)(field_height - heights[i]);
            if (x < right_region_left || x + widths[i] > right_edge
                || y + heights[i] > field_height) return 0;
            out[i] = (Md08BattleRect){ (Md08S16)x, (Md08S16)y, widths[i], heights[i] };
        }
        return 1;
    }

    const Md08U16 gap = 8;
    Md08U8 columns = count == 2 ? 1 : (Md08U8)(((right_edge - right_region_left + gap) / (max_width + gap)) > 2
        ? 2 : ((right_edge - right_region_left + gap) / (max_width + gap)));
    if (columns == 0) return 0;

    Md08U8 rows = (Md08U8)((count + columns - 1) / columns);
    Md08U16 group_height = (Md08U16)(rows * max_height + (rows - 1) * gap);
    if (group_height > field_height) return 0;
    Md08U16 start_y = (Md08U16)((field_height - group_height) / 2);

    for (Md08U8 i = 0; i < count; i++) {
        Md08U8 column = (Md08U8)(i % columns);
        Md08U8 row = (Md08U8)(i / columns);
        Md08U16 x_offset = (Md08U16)(column * (max_width + gap));
        Md08U16 x = (Md08U16)(right_edge - widths[i] - x_offset);
        Md08U16 y = (Md08U16)(start_y + row * (max_height + gap));
        if (x < right_region_left || x + widths[i] > right_edge || y + heights[i] > field_height) return 0;
        out[i] = (Md08BattleRect){ (Md08S16)x, (Md08S16)y, widths[i], heights[i] };
    }

    for (Md08U8 i = 0; i < count; i++) {
        for (Md08U8 j = 0; j < i; j++) {
            if (rects_overlap(&out[i], &out[j])) return 0;
        }
    }
    return 1;
}

Md08U8 md08_layout_party_authored(
    const Md08S16 *actor_x,
    const Md08S16 *actor_y,
    const Md08U16 *widths,
    const Md08U16 *heights,
    Md08U8 count,
    Md08U16 screen_width,
    Md08U16 field_height,
    Md08BattleRect *out
) {
    if (!actor_x || !actor_y || !widths || !heights || !out || count == 0
        || count > MD08_LAYOUT_MAX_ENTITIES || screen_width < 32 || screen_width > 32767
        || field_height == 0 || field_height > 32767) return 0;

    const Md08S16 left_edge = (Md08S16)(screen_width / 2 + 8);
    const Md08S16 right_edge = (Md08S16)(screen_width - 8);
    for (Md08U8 i = 0; i < count; i++) {
        Md08S16 x;
        Md08S16 y;
        if (widths[i] == 0 || heights[i] == 0 || widths[i] > (Md08U16)(right_edge - left_edge)
            || heights[i] > field_height) return 0;
        /* RPG Maker stores battler coordinates at the sprite center. */
        x = (Md08S16)(actor_x[i] - (Md08S16)(widths[i] / 2));
        y = (Md08S16)(actor_y[i] - (Md08S16)(heights[i] / 2));
        if (x < left_edge) x = left_edge;
        if (x + (Md08S16)widths[i] > right_edge) x = (Md08S16)(right_edge - widths[i]);
        if (y < 0) y = 0;
        if (y + (Md08S16)heights[i] > field_height) y = (Md08S16)(field_height - heights[i]);
        out[i] = (Md08BattleRect){ x, y, widths[i], heights[i] };
        for (Md08U8 j = 0; j < i; j++) {
            if (rects_overlap(&out[i], &out[j])) return 0;
        }
    }
    return 1;
}

Md08U8 md08_layout_enemies(
    const Md08S16 *troop_center_x,
    const Md08S16 *troop_center_y,
    const Md08U16 *widths,
    const Md08U16 *heights,
    Md08U8 count,
    Md08U16 screen_width,
    Md08U16 field_height,
    Md08BattleRect *out
) {
    if (!troop_center_x || !troop_center_y || !widths || !heights || !out || count == 0
        || count > MD08_LAYOUT_MAX_ENTITIES || screen_width < 32 || screen_width > 32767
        || field_height == 0 || field_height > 32767) return 0;

    const Md08S16 left_edge = 8;
    const Md08S16 right_edge = (Md08S16)(screen_width / 2 + 8);
    for (Md08U8 i = 0; i < count; i++) {
        if (widths[i] == 0 || heights[i] == 0
            || widths[i] > (Md08U16)(right_edge - left_edge)
            || heights[i] > field_height) return 0;

        /* TroopMember x/y are center anchors. Keep authored overlap and order. */
        Md08S16 x = (Md08S16)(troop_center_x[i] - (Md08S16)(widths[i] / 2));
        Md08S16 y = (Md08S16)(troop_center_y[i] - (Md08S16)(heights[i] / 2));
        if (x < left_edge) x = left_edge;
        if (x + (Md08S16)widths[i] > right_edge) x = (Md08S16)(right_edge - widths[i]);
        if (y < 0) y = 0;
        if (y + (Md08S16)heights[i] > field_height) y = (Md08S16)(field_height - heights[i]);
        out[i] = (Md08BattleRect){ x, y, widths[i], heights[i] };
    }
    return 1;
}

Md08U8 md08_layout_enemies_auto(
    const Md08U16 *widths,
    const Md08U16 *heights,
    Md08U8 count,
    Md08U16 screen_width,
    Md08U16 field_height,
    Md08BattleRect *out
) {
    if (!widths || !heights || !out || count == 0 || count > MD08_LAYOUT_MAX_ENTITIES
        || screen_width < 32 || screen_width > 32767 || field_height == 0 || field_height > 32767) return 0;

    const Md08U8 left_count = (Md08U8)((count + 1) / 2);
    const Md08U8 right_count = (Md08U8)(count - left_count);
    Md08U16 column_width[2] = { 0, 0 };
    long group_height[2] = { 0, 0 };
    for (Md08U8 i = 0; i < count; i++) {
        const Md08U8 column = (Md08U8)(i < left_count ? 0 : 1);
        if (widths[i] == 0 || heights[i] == 0) return 0;
        if (widths[i] > column_width[column]) column_width[column] = widths[i];
        group_height[column] += heights[i];
    }

    const long region_left = 8;
    const long region_right = (long)(screen_width / 2) + 8;
    const long gap_x = 0;
    const long gap_y = 0;
    const long combined_width = (long)column_width[0]
        + (right_count ? gap_x + (long)column_width[1] : 0);
    if (combined_width > region_right - region_left) return 0;

    const long start_x = region_left + ((region_right - region_left) - combined_width) / 2;
    if (group_height[0] > field_height || group_height[1] > field_height) return 0;
    const long start_y[2] = {
        ((long)field_height - group_height[0]) / 2,
        right_count ? ((long)field_height - group_height[1]) / 2 : 0
    };

    long row_offset[2] = { 0, 0 };
    for (Md08U8 i = 0; i < count; i++) {
        const Md08U8 column = (Md08U8)(i < left_count ? 0 : 1);
        const long x = start_x + (column ? (long)column_width[0] + gap_x : 0);
        const long y = start_y[column] + row_offset[column];
        if (x < region_left || x + widths[i] > region_right
            || y < 0 || y + heights[i] > field_height) return 0;
        out[i] = (Md08BattleRect){ (Md08S16)x, (Md08S16)y, widths[i], heights[i] };
        row_offset[column] += heights[i] + gap_y;
    }

    for (Md08U8 i = 0; i < count; i++) {
        for (Md08U8 j = 0; j < i; j++) {
            if (rects_overlap(&out[i], &out[j])) return 0;
        }
    }
    return 1;
}

Md08S16 md08_battle_attack_lunge_x(
    const Md08BattleRect *attacker,
    const Md08BattleRect *target,
    Md08U16 max_lunge_px
) {
    if (!attacker || !target || attacker->width == 0 || target->width == 0
        || max_lunge_px == 0 || max_lunge_px > 32767) return 0;

    const long attacker_center = (long)attacker->x + (long)attacker->width / 2;
    const long target_center = (long)target->x + (long)target->width / 2;
    long gap;
    Md08S16 direction;

    if (target_center > attacker_center) {
        gap = (long)target->x - ((long)attacker->x + attacker->width);
        direction = 1;
    } else if (target_center < attacker_center) {
        gap = (long)attacker->x - ((long)target->x + target->width);
        direction = -1;
    } else {
        return 0;
    }

    if (gap <= 0) return 0;
    if (gap > (long)max_lunge_px) gap = max_lunge_px;
    return (Md08S16)(direction * (Md08S16)gap);
}
