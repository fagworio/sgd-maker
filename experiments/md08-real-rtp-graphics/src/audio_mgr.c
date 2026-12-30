#include "audio_mgr.h"
#if !defined(MD08_RUNTIME_HOST_TEST)
#include <snd/xgm2.h>
#include "../res/resources.h"
#include "../build/md09_sfx_map.h"
#include <string.h>
#endif

void audio_state_init(AudioState *audio) {
    audio->current_bgm = 255;
    audio->victory_bgm_started = 0;
}

u8 audio_transition_scene_bgm(AudioState *audio, AdvScene target_scene) {
    if (target_scene == SCENE_BATTLE) {
        audio->victory_bgm_started = 0;
        audio->current_bgm = (u8)SCENE_BATTLE;
        return 1;
    }
    if (audio->current_bgm != (u8)target_scene) {
        audio->current_bgm = (u8)target_scene;
        return 1;
    }
    return 0;
}

u8 audio_transition_victory_bgm(AudioState *audio) {
    if (!audio->victory_bgm_started) {
        audio->victory_bgm_started = 1;
        audio->current_bgm = 255;
        return 1;
    }
    return 0;
}

#if !defined(MD08_RUNTIME_HOST_TEST)
void audio_init(AudioState *audio) {
    audio_state_init(audio);
    XGM2_loadDriver(TRUE);
}

void audio_play_scene_bgm(AudioState *audio, AdvScene target_scene) {
    if (!audio_transition_scene_bgm(audio, target_scene)) return;
    if (target_scene == SCENE_BATTLE) {
        XGM2_play(bgm_battle);
    } else {
        XGM2_play(bgm_explore);
    }
}

void audio_play_victory_bgm(AudioState *audio) {
    if (audio_transition_victory_bgm(audio)) {
        XGM2_play(bgm_victory);
    }
}

void audio_play_sfx(BattleSfxEvent ev) {
    switch (ev) {
        case BSFX_CURSOR:  XGM2_playPCM(sfx_cursor, sizeof(sfx_cursor), SOUND_PCM_CH1); break;
        case BSFX_CONFIRM: XGM2_playPCM(sfx_confirm, sizeof(sfx_confirm), SOUND_PCM_CH1); break;
        case BSFX_CANCEL:  XGM2_playPCM(sfx_cancel, sizeof(sfx_cancel), SOUND_PCM_CH1); break;
        case BSFX_ATTACK:  XGM2_playPCM(sfx_attack, sizeof(sfx_attack), SOUND_PCM_CH2); break;
        case BSFX_SKILL:   XGM2_playPCM(sfx_skill, sizeof(sfx_skill), SOUND_PCM_CH2); break;
        case BSFX_HEAL:    XGM2_playPCM(sfx_heal, sizeof(sfx_heal), SOUND_PCM_CH2); break;
        case BSFX_ERROR:   XGM2_playPCM(sfx_error, sizeof(sfx_error), SOUND_PCM_CH3); break;
        default: break;
    }
}

u8 audio_play_md09_animation_se(const char *name, s16 volume, s16 tempo, s16 balance) {
    if (!name || balance != 50) return 0;
    for (u16 i = 0; i < MD09_SFX_COUNT; i++) {
        const Md09SfxSpec *spec = &md09_sfx_specs[i];
        if (spec->volume == volume && spec->tempo == tempo && spec->balance == balance
            && strcmp(spec->name, name) == 0) {
            XGM2_playPCM(spec->sample, spec->bytes, SOUND_PCM_CH2);
            return 1;
        }
    }
    return 0;
}

void audio_play_save_sfx(void) {
    XGM2_playPCM(sfx_save, sizeof(sfx_save), SOUND_PCM_CH1);
}

void audio_play_load_sfx(void) {
    XGM2_playPCM(sfx_load, sizeof(sfx_load), SOUND_PCM_CH1);
}
#endif
