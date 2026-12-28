#ifndef MD08_AUDIO_MGR_H
#define MD08_AUDIO_MGR_H

#include "runtime_state.h"

/* Pure audio state machine helpers (host-testable). */
void audio_state_init(AudioState *audio);
u8 audio_transition_scene_bgm(AudioState *audio, AdvScene target_scene);
u8 audio_transition_victory_bgm(AudioState *audio);

#if !defined(MD08_RUNTIME_HOST_TEST)
void audio_init(AudioState *audio);
void audio_play_scene_bgm(AudioState *audio, AdvScene target_scene);
void audio_play_victory_bgm(AudioState *audio);
void audio_play_sfx(BattleSfxEvent ev);
void audio_play_save_sfx(void);
void audio_play_load_sfx(void);
#endif

#endif
