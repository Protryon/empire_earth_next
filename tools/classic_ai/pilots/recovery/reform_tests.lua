-- Focus on one intact Copper return and one set of open requests.
package.path = "data/ai/?.lua;" .. package.path
local ERA, U = require("lib.era"), require("classic_lua.units")
local G = require("lib.groups")
local A = dofile(assert(arg[1]))
local function get(fn, key, replacement)
    for i = 1, math.huge do
        local name, value = debug.getupvalue(fn, i)
        assert(name, key)
        if name == key then
            if replacement then debug.setupvalue(fn, i, replacement) end
            return value
        end
    end
end
local raid, fill = get(A.step,"raid_step"), get(A.step,"fill_requests")
local a, g, view, mem, offered, claim, attached
get(fill,"free_pool",function() return {}, offered end)
G.role = function(_,role) if role == "raid" then return g end end
G.disband = function(_,party,retreat) assert(g == party and retreat) g = nil end
G.all = function() return {claim} end
G.add = function(_,group,ids)
    assert(group == claim)
    for _,id in ipairs(ids) do attached[#attached+1] = id end
end
U.request = function() error("no new unit requests") end
ai = {seen=function() return {} end}
local function reset(n)
    local now = 3600000
    a = {spots_t=now, next_raid=now+48000}
    g = {id=2, raid_n=n, units={}, task="retreat", raid_sent=now-95000, escape_t=now-12000}
    offered, attached = {}, {}
    claim = {id=5, phase="wait",mission=2,role="army",units={},slots={},deadline=now+300000,phase_t=now}
    for i=1,n do
        g.units[i] = i
        offered[i] = {id=i,type="spear"}
        claim.slots[i] = {c="spear",asked=true}
    end
    view = {time=now, era=ERA.copper, town_x=10, town_y=5, threat_strength=0}
    mem = {army=a, t={personality={demand_split=true}}}
end
local function back()
    raid(view, mem)
    assert(not g)
end
local function assigned(n)
    fill(view, mem)
    assert(#attached == n)
end
reset(21)
back()
assigned(5)
assert(attached[1] == 17 and attached[5] == 21 and #claim.slots == 16)
-- A home threat ends the hold immediately.
view.threat_strength = 1
assigned(21)
assert(not a.reform and #claim.slots == 0)
reset(16)
back()
claim.mission = 1
assigned(16)
reset(16)
back()
assigned(0)
view.time = a.next_raid
a.spots_t = view.time
raid(view,mem)
assigned(16)
reset(16)
back()
view.time = view.time + 60000
assigned(16)
reset(15)
back()
assigned(15)
reset(21)
g.raid_n = 22
back()
assigned(21)
reset(21)
view.threat_strength = 1
back()
assigned(21)
reset(21)
a.push_hold = true
back()
assigned(21)
reset(21)
mem.t.deathmatch = true
back()
assigned(21)
for _,era in ipairs({ERA.stone,ERA.bronze,ERA.dark}) do
    reset(16)
    view.era = era
    back()
    assigned(era == ERA.bronze and 0 or 16)
end
print("raid return checks passed")
