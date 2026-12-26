-- The Age of AI crossing planner uses the family percentage if available.
package.path = "data/ai/?.lua;" .. package.path
package.loaded["ageofai.fleet"] = {
    cls = function() return {range = 600, attack = 20, speed = 300} end,
    kind = function() return "ship" end,
    role = function(t) return t == "warship" and 1 or 0 end,
    factor = function() return 50 end,
    dps = function() return 40000 end
}

ai = {
    units = function() return {} end,
    seen = function() return {1, 2, 3} end,
    get = function()
        return {x = {1, 2, 3}, y = {4, 5, 6}, type = {"battery", "warship", "plane"},
                category = {"building", "ship", "air"}}
    end,
    memory = function(q)
        if q.buildings then return {{x = 4, y = 6, type = "battery", seen = 1000}} end
        return {{x = 7, y = 5, type = "warship", seen = 1000}}
    end,
    can_hurt = function() return true end
}

local function scan(module, transport, time)
    local memory = {}
    module.scan({time = time}, memory, transport)
    return memory.cx_scan
end

local function new_module() return dofile("data/ai/ageofai/crossing.lua") end
local fallback = scan(new_module(), "boat", 5000)
assert(fallback.n == 5 and fallback.dps[1] == 40000 and fallback.dps[2] == 20000)
assert(fallback.dps[3] == 40000 and fallback.dps[4] == 40000 and fallback.dps[5] == 10000)

local calls = 0
function ai.damage(attacker, transport)
    calls = calls + 1
    if transport == "barge" then return 100 end
    assert(transport == "boat")
    return ({battery = 25, warship = 150, plane = 0})[attacker]
end
local module = new_module()
local list = scan(module, "boat", 5000)
assert(calls == 3 and list.n == 4)
assert(list.dps[1] == 10000 and list.dps[2] == 60000)
assert(list.dps[3] == 10000 and list.dps[4] == 30000 and list.old[4])
assert(scan(module, "boat", 8000).n == 4 and calls == 3)
assert(scan(module, "barge", 8000).n == 5 and calls == 6)
print("Transport threats use family damage with an older-engine fallback")
