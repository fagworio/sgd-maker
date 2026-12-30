use crate::compiler::{
    ATB_MAX, CompiledBattleSet, MAX_ACTOR_COMMANDS, MAX_ACTOR_SKILLS, MAX_PARTY_MEMBERS,
    MAX_TROOP_ENEMIES,
};
use std::fmt::Write as _;

/// Generates deterministic SGDK C header tables for battle actors, skills, states, enemies, and troops.
pub fn emit_sgdk_battle_header(compiled: &CompiledBattleSet) -> String {
    let mut out = String::new();
    out.push_str("#ifndef MD05_BATTLE_ASSETS_H\n");
    out.push_str("#define MD05_BATTLE_ASSETS_H\n\n");
    out.push_str("#include <genesis.h>\n\n");

    let _ = writeln!(out, "#define MD05_MAX_PARTY {MAX_PARTY_MEMBERS}");
    let _ = writeln!(out, "#define MD05_MAX_ENEMIES {MAX_TROOP_ENEMIES}");
    let _ = writeln!(out, "#define MD05_MAX_ACTOR_SKILLS {MAX_ACTOR_SKILLS}");
    let _ = writeln!(out, "#define MD05_MAX_ACTOR_COMMANDS {MAX_ACTOR_COMMANDS}");
    let _ = writeln!(out, "#define MD05_ATB_MAX {ATB_MAX}");
    let _ = writeln!(out, "#define MD05_ACTOR_COUNT {}", compiled.actors.len());
    let _ = writeln!(out, "#define MD05_SKILL_COUNT {}", compiled.skills.len());
    let _ = writeln!(out, "#define MD05_STATE_COUNT {}", compiled.states.len());
    let _ = writeln!(out, "#define MD05_ENEMY_COUNT {}", compiled.enemies.len());
    let _ = writeln!(out, "#define MD05_TROOP_COUNT {}\n", compiled.troops.len());

    out.push_str("typedef struct {\n");
    out.push_str("    const char *name;\n");
    out.push_str("    u16 max_hp;\n");
    out.push_str("    u16 max_mp;\n");
    out.push_str("    u16 atk;\n");
    out.push_str("    u16 def;\n");
    out.push_str("    u16 spi;\n");
    out.push_str("    u16 agi;\n");
    out.push_str("    u8 hit_rate;\n");
    out.push_str("    u8 crit_rate;\n");
    out.push_str("    u8 super_guard;\n");
    out.push_str("    u8 skill_count;\n");
    out.push_str("    u16 skill_indices[MD05_MAX_ACTOR_SKILLS];\n");
    out.push_str("    u8 cmd_count;\n");
    out.push_str("    u16 cmd_ids[MD05_MAX_ACTOR_COMMANDS];\n");
    out.push_str("    u8 cmd_kinds[MD05_MAX_ACTOR_COMMANDS];\n");
    out.push_str("    u8 cmd_is_subskill[MD05_MAX_ACTOR_COMMANDS];\n");
    out.push_str("    const char *cmd_labels[MD05_MAX_ACTOR_COMMANDS];\n");
    out.push_str("} Md05ActorSpec;\n\n");

    out.push_str("typedef struct {\n");
    out.push_str("    const char *name;\n");
    out.push_str("    u16 command_id;\n");
    out.push_str("    u8 scope;\n");
    out.push_str("    u16 mp_cost;\n");
    out.push_str("    s16 power;\n");
    out.push_str("    u8 hit;\n");
    out.push_str("    u8 is_heal;\n");
    out.push_str("    u8 physical_rate;\n");
    out.push_str("    u8 magical_rate;\n");
    out.push_str("    u8 variance;\n");
    out.push_str("    u16 state_id;\n");
    out.push_str("    u16 animation_id;\n");
    out.push_str("    u8 has_animation_id;\n");
    out.push_str("} Md05SkillSpec;\n\n");

    out.push_str("typedef struct {\n");
    out.push_str("    u16 state_id;\n");
    out.push_str("    const char *name;\n");
    out.push_str("    u8 restriction;\n");
    out.push_str("    u8 hold_turn;\n");
    out.push_str("    u8 auto_release_prob;\n");
    out.push_str("    u8 affect_type;\n");
    out.push_str("    u8 affect_atk;\n");
    out.push_str("    u8 affect_def;\n");
    out.push_str("    u8 affect_spi;\n");
    out.push_str("    u8 affect_agi;\n");
    out.push_str("} Md05StateSpec;\n\n");

    out.push_str("typedef struct {\n");
    out.push_str("    const char *name;\n");
    out.push_str("    u16 max_hp;\n");
    out.push_str("    u16 max_mp;\n");
    out.push_str("    u16 atk;\n");
    out.push_str("    u16 def;\n");
    out.push_str("    u16 spi;\n");
    out.push_str("    u16 agi;\n");
    out.push_str("    u16 exp;\n");
    out.push_str("    u16 gold;\n");
    out.push_str("} Md05EnemySpec;\n\n");

    out.push_str("typedef struct {\n");
    out.push_str("    u16 enemy_index;\n");
    out.push_str("    u16 x;\n");
    out.push_str("    u16 y;\n");
    out.push_str("} Md05TroopMemberSpec;\n\n");

    out.push_str("typedef struct {\n");
    out.push_str("    u16 ldb_id;\n");
    out.push_str("    const char *name;\n");
    out.push_str("    u8 auto_alignment;\n");
    out.push_str("    u8 member_count;\n");
    out.push_str("    Md05TroopMemberSpec members[MD05_MAX_ENEMIES];\n");
    out.push_str("} Md05TroopSpec;\n\n");

    let _ = writeln!(
        out,
        "static const Md05ActorSpec md05_actors[{}] = {{",
        compiled.actors.len().max(1)
    );
    for a in &compiled.actors {
        let mut sk_arr = [0u16; MAX_ACTOR_SKILLS];
        for (i, &idx) in a.skill_indices.iter().take(MAX_ACTOR_SKILLS).enumerate() {
            sk_arr[i] = idx;
        }
        let mut cmd_id_arr = [0u16; MAX_ACTOR_COMMANDS];
        for (i, &cid) in a.cmd_ids.iter().take(MAX_ACTOR_COMMANDS).enumerate() {
            cmd_id_arr[i] = cid;
        }
        let mut cmd_arr = [0u8; MAX_ACTOR_COMMANDS];
        for (i, &k) in a.cmd_kinds.iter().take(MAX_ACTOR_COMMANDS).enumerate() {
            cmd_arr[i] = k;
        }
        let mut cmd_sub_arr = [0u8; MAX_ACTOR_COMMANDS];
        for (i, &sub) in a.cmd_is_subskill.iter().take(MAX_ACTOR_COMMANDS).enumerate() {
            cmd_sub_arr[i] = sub;
        }
        let mut lbl_arr = [""; MAX_ACTOR_COMMANDS];
        for (i, l) in a.cmd_labels.iter().take(MAX_ACTOR_COMMANDS).enumerate() {
            lbl_arr[i] = l.as_str();
        }
        let _ = writeln!(
            out,
            "    {{ \"{}\", {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {{ {}, {}, {}, {}, {}, {}, {}, {} }}, {}, {{ {}, {}, {}, {}, {}, {} }}, {{ {}, {}, {}, {}, {}, {} }}, {{ {}, {}, {}, {}, {}, {} }}, {{ \"{}\", \"{}\", \"{}\", \"{}\", \"{}\", \"{}\" }} }},",
            a.name,
            a.max_hp,
            a.max_mp,
            a.atk,
            a.def,
            a.spi,
            a.agi,
            a.hit_rate,
            a.crit_rate,
            u8::from(a.super_guard),
            a.skill_indices.len(),
            sk_arr[0],
            sk_arr[1],
            sk_arr[2],
            sk_arr[3],
            sk_arr[4],
            sk_arr[5],
            sk_arr[6],
            sk_arr[7],
            a.cmd_kinds.len().min(MAX_ACTOR_COMMANDS),
            cmd_id_arr[0],
            cmd_id_arr[1],
            cmd_id_arr[2],
            cmd_id_arr[3],
            cmd_id_arr[4],
            cmd_id_arr[5],
            cmd_arr[0],
            cmd_arr[1],
            cmd_arr[2],
            cmd_arr[3],
            cmd_arr[4],
            cmd_arr[5],
            cmd_sub_arr[0],
            cmd_sub_arr[1],
            cmd_sub_arr[2],
            cmd_sub_arr[3],
            cmd_sub_arr[4],
            cmd_sub_arr[5],
            lbl_arr[0],
            lbl_arr[1],
            lbl_arr[2],
            lbl_arr[3],
            lbl_arr[4],
            lbl_arr[5]
        );
    }
    out.push_str("};\n\n");

    let _ = writeln!(
        out,
        "static const Md05SkillSpec md05_skills[{}] = {{",
        compiled.skills.len().max(1)
    );
    if compiled.skills.is_empty() {
        out.push_str("    { \"None\", 0, 0, 0, 0, 100, 0, 0, 0, 0, 0, 0, 0 }\n");
    } else {
        for s in &compiled.skills {
            let _ = writeln!(
                out,
                "    {{ \"{}\", {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {} }},",
                s.name,
                s.command_id,
                s.scope,
                s.mp_cost,
                s.power,
                s.hit,
                u8::from(s.is_heal),
                s.physical_rate,
                s.magical_rate,
                s.variance,
                s.state_id,
                s.animation_id.unwrap_or(0),
                u8::from(s.animation_id.is_some())
            );
        }
    }
    out.push_str("};\n\n");

    let _ = writeln!(
        out,
        "static const Md05StateSpec md05_states[{}] = {{",
        compiled.states.len().max(1)
    );
    if compiled.states.is_empty() {
        out.push_str("    { 1, \"Death\", 1, 0, 0, 2, 0, 0, 0, 0 }\n");
    } else {
        for st in &compiled.states {
            let _ = writeln!(
                out,
                "    {{ {}, \"{}\", {}, {}, {}, {}, {}, {}, {}, {} }},",
                st.state_id,
                st.name,
                st.restriction,
                st.hold_turn,
                st.auto_release_prob,
                st.affect_type,
                u8::from(st.affect_attack),
                u8::from(st.affect_defense),
                u8::from(st.affect_spirit),
                u8::from(st.affect_agility)
            );
        }
    }
    out.push_str("};\n\n");

    let _ = writeln!(
        out,
        "static const Md05EnemySpec md05_enemies[{}] = {{",
        compiled.enemies.len().max(1)
    );
    for e in &compiled.enemies {
        let _ = writeln!(
            out,
            "    {{ \"{}\", {}, {}, {}, {}, {}, {}, {}, {} }},",
            e.name, e.max_hp, e.max_mp, e.atk, e.def, e.spi, e.agi, e.exp, e.gold
        );
    }
    out.push_str("};\n\n");

    let _ = writeln!(
        out,
        "static const Md05TroopSpec md05_troops[{}] = {{",
        compiled.troops.len().max(1)
    );
    for t in &compiled.troops {
        let mut ms = [(0u16, 0u16, 0u16); MAX_TROOP_ENEMIES];
        for (i, m) in t.members.iter().take(MAX_TROOP_ENEMIES).enumerate() {
            ms[i] = (m.enemy_index, m.x, m.y);
        }
        let _ = writeln!(
            out,
            "    {{ {}, \"{}\", {}, {}, {{ {{ {}, {}, {} }}, {{ {}, {}, {} }}, {{ {}, {}, {} }}, {{ {}, {}, {} }} }} }},",
            t.troop_id,
            t.name,
            u8::from(t.auto_alignment),
            t.members.len(),
            ms[0].0,
            ms[0].1,
            ms[0].2,
            ms[1].0,
            ms[1].1,
            ms[1].2,
            ms[2].0,
            ms[2].1,
            ms[2].2,
            ms[3].0,
            ms[3].1,
            ms[3].2
        );
    }
    out.push_str("};\n\n#endif\n");
    out
}
