-- The classic computer player in Lua: a port of the original's managers (src/Empire Earth/AI Thread/EEComputerPlayer
-- and the EECP* managers) on the per-unit interface (docs/Ai/AI_LUA_UNITS.md). ORIGIN in this folder maps every C++ file
-- to its module here (PORTED / PARTLY / ENGINE / NOT STARTED) and lists the deviations. require("classic_lua.main").
--
-- The personality and the difficulty come from the rules data, as for the C++ classic: ai.tuning() (aipersonalities
-- .yaml with EE_AI_PERSONALITY, gameoptions.yaml's ai_cheats with EE_AI_CHEATS, the dbcpbehavior values). The cheats
-- that change the engine (cost, reveal, extra, popband, epochs' payment, retire) act on this seat in C++ as on a
-- classic seat; the decisions they change (the epoch timer's catch-up, the free epoch's affordability) are here.
--
-- The simulator calls these hooks. Strategy owns one decision per player step.
local T = require("classic_lua.tune")
local R = require("classic_lua.resource")
local U = require("classic_lua.units")
local MIL = require("classic_lua.militia")
local TAC = require("lib.tactics")
local Strategy = require("classic_lua.strategy")
-- The script holds free land troops in a shared defensive pool.
TAC.configure({pool = true})
local M = {step=Strategy.step}

function M.init(view, memory)
    T.load(memory)
    memory.cp = {started = false, combat_state = 0, next_enable = 0, next_attack = 0, next_expansion = 0,
                 attack_started = false, epoch = view.epoch, era = view.era}
    -- Keep naval flight for units still on the engine's roster.
    -- The script handles its own militia, danger zones and fishing boats.
    if ai.reflex ~= nil then
        ai.reflex{militia = false, danger = false}
    end
    print(string.format("classic_lua init personality=%s difficulty=%d cheats=%s%s%s%s%s%s%s",
        memory.t.personality.id, memory.t.difficulty,
        T.cheat(memory, "cost") and "cost," or "", T.cheat(memory, "reveal") and "reveal," or "",
        T.cheat(memory, "epochs") and "epochs," or "", T.cheat(memory, "extra") and "extra," or "",
        T.cheat(memory, "popband") and "popband," or "", T.cheat(memory, "catchup") and "catchup," or "",
        T.cheat(memory, "retire") and "retire" or ""))
    local b = memory.t.behavior
    print(string.format("classic_lua tuning drop=%d mining=%d citizen_k=%d epoch_freq=%d-%d mod_k=%d research=%d max_mgr=%d enable_k=%d expansion=%d attack=%d-%d",
        b.drop_off_distance, b.mining_limit, b.citizen_percentage_k, b.epoch_frequency_min, b.epoch_frequency_max,
        T.epoch_frequency_modifier_k(memory), b.research_frequency, b.max_enabled_managers, b.enable_interval_k,
        T.expansion_timer(memory), b.initial_attack_delay_min, b.initial_attack_delay_max))
    return {}
end

-- every 250 game ms: hits on citizens and boats answered at once (the classic answers in DamageTaken); the events are
-- kept for the step
function M.micro(info, memory)
    if memory.t == nil then
        return nil
    end
    R.bind_classes(memory)
    U.bind_tree(memory)
    R.begin_step(info)   -- (not the last step's records: a loaded game has none)
    memory.hits = memory.hits or {}
    local list = ai.events()
    local now = ai.time()
    for _, e in ipairs(list) do
        memory.hits[#memory.hits + 1] = e
    end
    MIL.on_events(memory, list, now)
    TAC.counterfire(memory, list, now)   -- (lib.tactics COUNTERFIRE: off unless configured)
    return nil
end

-- a variant's switches (a script of its own in ai/ais.json: return require("classic_lua.main").configure{...}):
-- tactics = lib.tactics' options (Age of AI's combat tactics, all off by default; AI_RESEARCH §8.86)
function M.configure(opts)
    opts = opts or {}
    if opts.tactics ~= nil then
        TAC.configure(opts.tactics)
    end
    return M
end

return M
