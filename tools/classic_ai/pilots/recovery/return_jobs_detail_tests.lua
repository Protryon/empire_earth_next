-- Run with a Lua 5.4 interpreter, the prepared econ.lua and the policy name.
package.path = "data/ai/?.lua;" .. package.path
local era = require("lib.era")
local R = require("classic_lua.resource")
local econ = dofile(assert(arg[1]))
local policy = assert(arg[2])
local function helper(fn, key)
    for i = 1, math.huge do
        local name, value = debug.getupvalue(fn, i)
        assert(name, key)
        if name == key then return value end
    end
end
local assign = helper(econ.update, "assign_gatherers")
local balance = helper(assign, "rebalance")
local record = helper(assign, "log_wood_order")
local function trial(kind, opts, keep)
    local stopped, t = 0, 5000 + (opts.age or 40000)
    local view = {time=t, era=opts.era or era.copper}
    local memory = {t={deathmatch=opts.deathmatch, personality={moves_per_cycle=1}}}
    local rm = R.state(memory)
    R.begin_step(view)
    rm.wanted.stone = 1
    rm.wanted[kind] = opts.want or 1
    rm.lists[kind] = {1,2,3}
    rm.withdrawn = {[3]=5000}
    rm.cutting = {[3]={tree=10, time=5000, repeated=not opts.once}}
    ai = {
        stop = function(ids)
            assert(ids[1] == 3)
            stopped = stopped + 1
        end,
        unit = function(id) return {id=id, kind=opts.target_kind or kind} end,
        keys = function() return {3} end
    }
    local u = {id=3, action=opts.action or "gather", target=opts.target or 10, waiting=opts.waiting}
    balance(view, memory, {[3]=u})
    assert(stopped == (keep and 0 or 1))
    assert(#rm.lists[kind] == 3 - stopped)
    if policy == "repeatwood" and opts.once then
        assert(u.previous_tree == 10)
        rm.cutting[3] = {tree=20, time=t}
        record(rm, u, {id=20}, "demand")
        assert(not rm.cutting[3].repeated)
        rm.cutting[3] = {tree=10, time=t}
        record(rm, u, {id=10}, "fallback")
        assert(rm.cutting[3].repeated)
    end
end
if policy == "repeatwood" then
    trial("wood", {age=119999}, true)
    trial("wood", {once=true}, false)
    trial("wood", {target=11}, false)
    trial("wood", {era=era.stone}, false)
    trial("wood", {deathmatch=true}, false)
    trial("iron", {}, false)
else
    assert(policy == "resumemine")
    trial("iron", {age=119999}, true)
    trial("gold", {}, true)
    trial("wood", {}, false)
    trial("food", {}, false)
    trial("iron", {target_kind="wood"}, false)
    trial("iron", {want=0}, false)
end
local kind = policy == "repeatwood" and "wood" or "iron"
trial(kind, {age=120000}, false)
trial(kind, {action="move"}, false)
trial(kind, {waiting=true}, false)
print(policy, "checks passed")
