-- EE-SIM fixture only. Use with the forage candidate, never as a skirmish player.
local R = require("classic_lua.resource")
local bush = require("classic_lua.tune").C.forage_bush
local M = {}

function M.step(view, memory)
    if memory.checked then return {} end
    local state = {
        t = {behavior = {mining_limit = 6, drop_off_distance = 8}, personality = {}},
        rm = {centres = {{u = {208, 207}}, {u = {209}}}}
    }
    local workers = {[208] = 6, [207] = 0, [209] = 0}
    local sites = {}
    for _, id in ipairs({208, 207, 209}) do
        sites[id] = {type = bush, kind = "food", id = id, amount = 2500, x = id, y = 0}
    end
    R.unit = function(id) return sites[id] end
    R.gatherers = function(id) return workers[id] end
    R.enemy_near = function() return false end
    local function find()
        return R.find_farm({}, state, false, false, nil)
    end
    assert(find() == sites[207], "a full first bush hid the second bush")
    workers[208] = 5
    assert(find() == sites[208], "lost first choice with room")
    sites[208].amount = 0
    assert(find() == sites[207], "selected depleted bush")
    R.enemy_near = function(x) return x == 207 end
    assert(find() == sites[209], "enemy-adjacent bush should be skipped")
    workers[209] = 6
    assert(find() == nil, "there are no eligible bushes")
    memory.checked = true
    print("forage regression passed")
    return {}
end

return M
