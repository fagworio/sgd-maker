# MD05.01 — Auditoria das Regras de Batalha e ATB do RPG Maker 2003

- **Fontes auditadas:** `liblcf 0.8.1` (`/home/joaofagner/.local/include/lcf/rpg/{actor,class,skill,item,state,attribute,enemy,enemyaction,troop}.h`), schema read-only de `crates/project-core/src/inspect.rs` e comportamento canônico do `RPG_RT.exe` (RM2K3).

## 1. Fórmulas Nativas de Dano, Defesa, Variância, Acerto e Crítico

### 1.1 Ataque Físico Básico
- **Dano base:**
  $$\text{base} = \max\left(0, \left\lfloor \frac{\text{ATK}_{\text{atacante}}}{2} \right\rfloor - \left\lfloor \frac{\text{DEF}_{\text{alvo}}}{4} \right\rfloor\right)$$
- **Crítico (ataque básico):** quando o sorteio de crítico (`1..=100 <= crit_pct`) ocorre, o dano base é multiplicado por `3` no RM2K3.
- **Defesa (`Defend`):** se o alvo estiver em postura de defesa no turno, o dano final é dividido por `2` (ou `4` com `super_guard`).

### 1.2 Habilidades (`rpg::Skill`)
- **Dano / Cura base:**
  - Habilidade ofensiva (`scope = enemy | enemies`):
    $$\text{base} = \text{power} + \left\lfloor \frac{\text{ATK} \cdot \text{physical\_rate}}{20} \right\rfloor + \left\lfloor \frac{\text{SPI} \cdot \text{magical\_rate}}{40} \right\rfloor - (\text{ignore\_defense} ? 0 : \text{def\_term})$$
    onde $\text{def\_term} = \left\lfloor \frac{\text{DEF} \cdot \text{physical\_rate}}{40} \right\rfloor + \left\lfloor \frac{\text{SPI} \cdot \text{magical\_rate}}{80} \right\rfloor$.
  - Habilidade de cura (`scope = self | ally | party`):
    $$\text{heal} = \max\left(0, \text{power} + \left\lfloor \frac{\text{SPI} \cdot \text{magical\_rate}}{40} \right\rfloor\right)$$
- **Consumo de MP:** `sp_type = 0` (`cost` fixo `sp_cost`) ou `sp_type = 1` (`percent`: `max_sp * sp_percent / 100`). Bloqueado se `mp < cost`.

### 1.3 Multiplicadores de Atributos Elementais (`rpg::Attribute`)
- Taxas padrão do RM2K3: `A = 300%`, `B = 200%`, `C = 100%`, `D = 50%`, `E = 0%`.
- Aplicado como `damage = (damage * rate_pct) / 100`.

### 1.4 Variância e Acerto
- **Variância (`0..=10`):** amplitude $\Delta = \left\lfloor \frac{\text{base} \cdot (\text{variance} \cdot 5)}{100} \right\rfloor$, aplicada no intervalo $[-\Delta, +\Delta]$. Em modo QA determinístico (`-DQA_AUTOBEMO` / PRNG com semente fixa `xorshift32`), a sequência de variância é 100% reproduzível.
- **Acerto/Esquiva:** ataque básico usa taxa de acerto da arma/ator (padrão `90%`); habilidades usam `skill.hit` (`0..=100%`), moduladas por `state.reduce_hit_ratio` e `state.avoid_attacks`.

## 2. Mecânica ATB (Active Time Battle)

- **Gauge por combatente:** `0..=30000` (`ATB_MAX = 30000`, aritmética inteira 100% livre de ponto flutuante para M68000).
- **Incremento por frame (60 Hz):** proporcional à agilidade efetiva:
  $$\text{tick\_add} = (\text{AGI}_{\text{efetiva}} + 20) \cdot 4$$
  (ex.: `AGI = 25` -> `+180/frame` -> `~167` frames ≈ `2,78s` em 60 FPS; combatentes com maior `AGI` completam antes).
- **Desempate determinístico:** em empate no mesmo frame, menor índice de slot (heróis `0..3`, depois inimigos `0..3`) entra primeiro na fila de ação.

## 3. Estados em Batalha (`rpg::State`)

- **Estado `1` (`kDeathID = 1`, KO):** aplicado automaticamente quando `HP == 0`; zera `atb_gauge` e impede ação.
- **Restrições (`restriction`):** `0=normal`, `1=do_nothing`, `2=attack_enemy`, `3=attack_ally`.
- **Modificadores (`affect_type`):** `0=half` (`* 1 / 2`), `1=double` (`* 2`), `2=nothing` aplicados sobre `ATK`, `DEF`, `SPI`, `AGI`.
- **Duração/Remoção:** `hold_turn` (turnos mínimos) e `auto_release_prob` (`%` de remoção automática no tick de fim de turno do combatente).

## 4. Vitória, Derrota e Recompensas

- **Vitória (`BATTLE_VICTORY`):** todos os inimigos em estado `Death(1)` (`HP == 0`). Concede soma de `enemy.exp` e `enemy.gold` dos inimigos derrotados e retorna limpamente ao mapa (`BATTLE_EXIT`).
- **Derrota (`BATTLE_DEFEAT`):** todos os heróis do grupo em estado `Death(1)` (`HP == 0`).
