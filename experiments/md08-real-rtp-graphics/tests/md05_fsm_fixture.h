#ifndef MD08_MD05_FSM_FIXTURE_H
#define MD08_MD05_FSM_FIXTURE_H

#define MD05_MAX_PARTY 4
#define MD05_MAX_ENEMIES 4
#define MD05_MAX_ACTOR_SKILLS 8
#define MD05_MAX_ACTOR_COMMANDS 6
#define MD05_ATB_MAX 30000
#define MD05_ACTOR_COUNT 5
#define MD05_SKILL_COUNT 7
#define MD05_STATE_COUNT 2
#define MD05_ENEMY_COUNT 1
#define MD05_TROOP_COUNT 1

typedef struct {
    const char *name;
    u16 max_hp;
    u16 max_mp;
    u16 atk;
    u16 def;
    u16 spi;
    u16 agi;
    u8 hit_rate;
    u8 crit_rate;
    u8 super_guard;
    u8 skill_count;
    u16 skill_indices[MD05_MAX_ACTOR_SKILLS];
    u8 cmd_count;
    u16 cmd_ids[MD05_MAX_ACTOR_COMMANDS];
    u8 cmd_kinds[MD05_MAX_ACTOR_COMMANDS];
    u8 cmd_is_subskill[MD05_MAX_ACTOR_COMMANDS];
    const char *cmd_labels[MD05_MAX_ACTOR_COMMANDS];
} Md05ActorSpec;

typedef struct {
    const char *name;
    u16 command_id;
    u8 scope;
    u16 mp_cost;
    s16 power;
    u8 hit;
    u8 is_heal;
    u8 physical_rate;
    u8 magical_rate;
    u8 variance;
    u16 state_id;
    u16 animation_id;
    u8 has_animation_id;
} Md05SkillSpec;

typedef struct {
    u16 state_id;
    const char *name;
    u8 restriction;
    u8 hold_turn;
    u8 auto_release_prob;
    u8 affect_type;
    u8 affect_atk;
    u8 affect_def;
    u8 affect_spi;
    u8 affect_agi;
} Md05StateSpec;

typedef struct {
    const char *name;
    u16 max_hp;
    u16 max_mp;
    u16 atk;
    u16 def;
    u16 spi;
    u16 agi;
    u16 exp;
    u16 gold;
} Md05EnemySpec;

typedef struct {
    u16 enemy_index;
    u16 x;
    u16 y;
} Md05TroopMemberSpec;

typedef struct {
    u16 ldb_id;
    const char *name;
    u8 member_count;
    Md05TroopMemberSpec members[MD05_MAX_ENEMIES];
} Md05TroopSpec;

static const Md05ActorSpec md05_actors[MD05_ACTOR_COUNT] = {
    { "TestHero1", 100, 30, 20, 15, 18, 20, 95, 5, 0, 5, { 0, 1, 2, 3, 4 }, 4, { 1, 2, 4, 3, 0, 0 }, { 0, 1, 2, 3, 0, 0 }, { 0, 0, 0, 0, 0, 0 }, { "Attack", "Skill", "Item", "Defend", "", "" } },
    { "TestHero2", 110, 35, 21, 16, 19, 21, 95, 5, 0, 5, { 0, 1, 2, 3, 4 }, 4, { 1, 2, 4, 3, 0, 0 }, { 0, 1, 2, 3, 0, 0 }, { 0, 0, 0, 0, 0, 0 }, { "Attack", "Skill", "Item", "Defend", "", "" } },
    { "TestHero3", 120, 40, 22, 17, 20, 22, 95, 5, 0, 5, { 0, 1, 2, 3, 4 }, 4, { 1, 2, 4, 3, 0, 0 }, { 0, 1, 2, 3, 0, 0 }, { 0, 0, 0, 0, 0, 0 }, { "Attack", "Skill", "Item", "Defend", "", "" } },
    { "TestHero4", 130, 45, 23, 18, 21, 23, 95, 5, 0, 5, { 0, 1, 2, 3, 4 }, 3, { 10, 30, 40, 0, 0, 0 }, { 0, 3, 2, 0, 0, 0 }, { 0, 0, 0, 0, 0, 0 }, { "Slash", "Guard", "Bag", "", "", "" } },
    { "TestMage",  100, 50, 15, 14, 28, 20, 95, 5, 0, 3, { 0, 5, 6 }, 4, { 1, 20, 25, 3, 0, 0 }, { 0, 1, 1, 3, 0, 0 }, { 0, 1, 1, 0, 0, 0 }, { "Attack", "WhiteMag", "BlackMag", "Defend", "", "" } }
};

static const Md05SkillSpec md05_skills[MD05_SKILL_COUNT] = {
    { "Test Enemy",  0, 0, 4, 20, 100, 0, 3, 4, 2, 0, 7, 1 },
    { "Test Enemies",0, 1, 4, 20, 100, 0, 3, 4, 2, 0, 8, 1 },
    { "Test Self",   0, 2, 4, 20, 100, 1, 0, 4, 2, 0, 9, 1 },
    { "Test Ally",   0, 3, 4, 20, 100, 1, 0, 4, 2, 0, 10, 1 },
    { "Test Party",  0, 4, 4, 20, 100, 1, 0, 4, 2, 0, 11, 1 },
    { "WhiteCure",  20, 3, 4, 30, 100, 1, 0, 4, 2, 0, 10, 1 },
    { "BlackFire",  25, 0, 6, 35, 100, 0, 0, 4, 2, 0, 7, 1 }
};

static const Md05StateSpec md05_states[MD05_STATE_COUNT] = {
    { 1, "Death", 1, 0, 0, 2, 0, 0, 0, 0 },
    { 2, "Poison", 0, 3, 30, 0, 0, 1, 0, 0 }
};

static const Md05EnemySpec md05_enemies[MD05_ENEMY_COUNT] = {
    { "TestEnemy", 50, 5, 12, 8, 6, 10, 20, 10 }
};

static const Md05TroopSpec md05_troops[MD05_TROOP_COUNT] = {
    { 1, "TestTroop", 1, { { 0, 72, 64 } } }
};

#endif
