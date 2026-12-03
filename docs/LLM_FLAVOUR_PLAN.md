# LLM and flavour text plan

Status: started (Phase 1 + first part of Phase 2). This is a non-authoritative layer: flavour text may use the LLM or predefined persona lines, but it must never change diplomacy, economy, military, or lockstep state.

## Progress

- [x] `voice.M.say` tries the LLM first when enabled and idle, with predefined fallback after 30 s.
- [x] `tools/personas.py` exports the event-driven situations from all 12 personalities.
- [x] `personas.lua` has generic fallback lines for the new situations.
- [x] `flavour.lua` says `under_attack`, `building_lost`, `epoch_up`, `enemy_defeated`, and `ally_defeated` from events.
- [x] `flavour.lua` says `enemy_ahead`, `winning`, `losing`, and `desperate` from the enemy memory.
- [x] `army.lua` says `push` when the force sets out.
- [x] `navy.lua` says `landing` when a landing gets ashore.
- [x] `diplo.lua` says `peace_refuse`, `block_refuse`, `ask_lord`, `betray`, `betrayal`, `offer_accepted`, `offer_withdrawn`, `capitulate_accepted`, and `capitulate_refused`.
- [x] `voice.lua` has situation-specific LLM prompts for the common situations, with a generic fallback.
- [x] LLM chat replies now retain the last `llm_memory` exchanges when `llm_memory_mode` is `pair`.
- [x] The transport now sends `llm_max_tokens`, `llm_temperature`, and `llm_extra`.
- [x] `tribute_thanks` / `tribute_small`: the next-engine events now carry a `tribute` event (sender and amount).
- [x] `help_land`: up to three unheld soldiers move to an ally's seen building on `defend_player`, then home after a minute; else `help_none`.
- [x] Dynamic `.eeai` titles: the epoch- and conquest-based title expressions are generated into `personas_data.lua` and applied through `ai.name`, with the `title` line said on a change.
- [x] HTTPS: the LLM transport now accepts `https://` through `native-tls`.
- [x] LLM chat history honors `llm_memory_mode` (`pair` / `all`); transport tests cover the request body and URLs.
- [ ] Dedicated Lua-level tests for voice, personas, flavour, help, tribute, and titles.
- [x] Optional LLM trading (`llm_trade`): buy one 100-lot when a resource is under its reserve, sell one when gold is low.
- [x] LLM decisions keep the last `llm_memory` question/answer pairs as context.
- [x] LLM flavour keeps the last `llm_memory` lines as context.
- [x] `llm_fallback = pause` (and none/off/silent) suppresses the predefined fallback.
- [x] A troop-request protocol: `ai.request_help(player, n)` sends a `help_request` event; `flavour.lua` answers it with `help_land`/`help_none`.
- [x] `llm_constrained`, `llm_fallback`, `llm_chat`, `llm_ai_talk_gap`, `llm_ai_talk_show`, `llm_ai_talk_turns`, and the new-gate half of `llm_ai_decide` are wired.
- [x] `llm_equal` is wired into the system prompt.
- [x] `llm_think`: when false the request sends `reasoning_effort: none`; a 400/422 naming reasoning retries without it.
- [x] The alliance/betrayal/capitulation gates now take the AI-to-AI switch too.
- [x] The model can hold back a push through `llm_decide` (`attack_<player>`).

## Current state

- `data/ai/ageofai/voice.lua` already supports:
  - optional LLM voice lines (`step`, `llm_lines`);
  - replies to the human's chat (`llm_ai_talk`);
  - constrained yes/no gates (`M.decide`: `ally_*`, `betray_*`, `capitulate`);
  - predefined persona lines (`M.say`, via `ageofai.personas`).
- `tools/personas.py` generates `data/ai/ageofai/personas_data.lua` from the 12 `.eeai` personalities.
- The generated file is currently current (`personas: ... is current`).

## Goals

1. Add more predefined flavour situations beyond the original nine.
2. Let the LLM produce short in-character lines for the same situations, with predefined fallback.
3. Keep every flavour call optional, asynchronous, and safe for lockstep.
4. Audit all 12 personalities and the template for coverage.

## Phases

### Phase 1: LLM flavour for existing situations (this change)

- Refactor `voice.M.say` into:
  - `say_predefined(memory, situation)` for the existing behaviour;
  - `M.say(memory, situation)` that first tries an LLM request when enabled and idle, otherwise falls back.
- Store the pending LLM flavour request in a module-level `PENDING` table keyed by the AI's memory (not saved with it).
- Poll it in `voice.step`; on answer or timeout, say the LLM line or the predefined fallback.
- Count LLM failures and back off as the existing voice code does.

### Phase 2: More predefined situations

Candidate situations with existing `.eeai` sources:

- `tribute_thanks`, `tribute_small`
- `under_attack`, `building_lost`
- `attack` / `attack_threat` (already partly mapped to `push`)
- `epoch_up`, `enemy_ahead`, `winning`, `losing`, `desperate`
- `enemy_defeated`, `ally_defeated`, `defeated`, `surrender`

Work:

- extend `SITUATIONS` in `tools/personas.py`;
- regenerate `personas_data.lua`;
- add fallback lines in `personas.lua` where useful;
- add call sites in `diplo.lua`, `news.lua`, `army.lua`, and economy code.

### Phase 3: LLM prompts per situation

- Add situation-specific prompts instead of the generic prompt.
- Respect `llm_max_tokens`, `llm_temperature`, and `llm_log`.
- Keep `llm_decide` and `llm_lines` as separate gates.

### Phase 4: Personality audit

- Run `tools/personas.py -v`.
- Check all 12 personalities load.
- Report missing situations per personality.
- Update `_template.eeai` documentation if new situations are added.

## Safety rules

- Flavour text must not call game-changing verbs except `ai.say`.
- LLM answers are never parsed as orders.
- Predefined fallback is always available.
- No flavour call may block the simulation step.
- LLM flavour must not run while another LLM request is pending.

## Validation

- `python -I tools/personas.py --check`
- targeted AI harness runs with `llm_enabled = false` and `llm_enabled = true`
- compare deterministic traces with LLM disabled
