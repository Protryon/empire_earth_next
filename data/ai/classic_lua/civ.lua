-- Civilization state used by the player strategy and purchasing plan.
local C = require("classic_lua.tune").C

local M = {}

function M.state(memory)
    local civ = memory.civ
    if civ == nil then
        civ = {first_done = false, schedule_advance = true, next_advance = 0, advancing = false,
               sol_requested = false, last_count_check = 0, counts_checked = false, next_repair = 0,
               next_garrison = 0, next_fortress = 0, next_morale = 0, enabled_advance = false, counts_enabled = false,
               morale_enabled = false, farm_type = C.farm}
        memory.civ = civ
    end
    return civ
end

function M.epoch_reached(view, memory)
    local civ = M.state(memory)
    civ.advancing = false
    civ.schedule_advance = true
end

return M
