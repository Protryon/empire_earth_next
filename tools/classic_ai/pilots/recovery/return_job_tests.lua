-- Run with a Lua 5.4 interpreter and the classic_lua folder prepared for resumejob.
package.path = "data/ai/?.lua;" .. package.path
local era = require("lib.era")
local R = require("classic_lua.resource")
local militia = dofile(assert(arg[1]) .. "/militia.lua")
local econ = dofile(arg[1] .. "/econ.lua")
local function helper(fn, key)
    for i = 1, math.huge do
        local name, value = debug.getupvalue(fn, i)
        assert(name, key)
        if name == key then return value end
    end
end
local retreat = helper(helper(militia.on_events, "militia"), "retreat")
local balance = helper(helper(econ.update, "assign_gatherers"), "rebalance")
local moved, stopped
ai = {
    move = function(ids, x, y, options)
        assert(ids[1] == 2 and options.forced)
        return moved
    end,
    keys = function(t)
        local keys = {}
        for k in pairs(t) do keys[#keys+1] = k end
        table.sort(keys)
        return keys
    end,
    stop = function(ids)
        assert(ids[1] == 2)
        stopped = stopped + 1
    end
}
local function setup(source, result, age, deathmatch)
    local memory = {cp={era=age or era.copper}, t={deathmatch=deathmatch, personality={moves_per_cycle=1}}}
    local rm = R.state(memory)
    moved, stopped = result or "ok", 0
    if source then
        retreat(memory, {2, 3}, 3, 4, 5000, source)
    end
    rm.lists.idle = {}
    rm.wanted.iron = 1
    rm.lists.wood = {1,2}
    return memory, rm
end
local function check(memory, elapsed, expected, action, category)
    local records = {[1]={action="gather"}, [2]={action=action or "gather", category=category or "citizen",
                                                   waiting=action == "waiting"}}
    if action == "waiting" then records[2].action = "gather" end
    balance({time=5000+elapsed, era=memory.cp.era}, memory, records)
    assert(stopped == expected)
    assert(#memory.rm.lists.wood == 2 - expected)
    assert(#memory.rm.lists.idle == expected)
end
local memory, rm = setup("militia")
assert(rm.withdrawn[2] == 5000 and rm.withdrawn[3] == 5000)
check(memory, 119999, 0)
assert(rm.withdrawn[3] == nil and rm.withdrawn[2] == 5000)
check(memory, 120000, 1)
assert(next(rm.withdrawn) == nil)
check(setup(), 10000, 1)
check(setup("militia", "failed"), 10000, 1)
check(setup("danger"), 10000, 1)
check(setup("militia", "ok", era.stone), 10000, 1)
check(setup("militia", "ok", era.bronze, true), 10000, 1)
check(setup("militia"), 10000, 1, "waiting")
check(setup("militia"), 10000, 1, "move")
check(setup("militia"), 120000, 0, "gather", "boat")
check(setup("militia"), 120000, 0, "build")
memory, rm = setup("militia", "ok", era.bronze)
retreat(memory, {2}, 3, 4, 99000, "militia")
rm.lists.idle, rm.lists.wood = {}, {1,2}
check(memory, 120000, 0)
assert(rm.withdrawn[2] == 99000)
print("Return job checks passed")
