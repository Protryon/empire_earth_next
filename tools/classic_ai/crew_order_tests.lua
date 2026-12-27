-- A citizen sent to work on a building no longer reports danger at
-- the tree they used to visit. Refused orders leave the trip alone.
package.path = "data/ai/?.lua;" .. package.path
local R = require("classic_lua.resource")
local C = require("classic_lua.civ")
local U = require("classic_lua.units")
local P = require("classic_lua.purchasing")
local militia = require("classic_lua.militia")
local function helper(fn, key)
    for i = 1, math.huge do
        local name, value = debug.getupvalue(fn, i)
        assert(name, key)
        if name == key then return value end
    end
end
local repair = helper(P.upkeep, "repair_buildings")
local view = {time=50000}
local memory = {t={}}
local rm = R.state(memory)
local worker = {id=21, x=20, y=30, action="idle"}
local site = {id=10, type="b_barracks", x=22, y=30, hp=300, hp_max=900, built=true}
local tree = {id=72, kind="wood"}
local accepted, attempts = true, 0
ai = {
    gatherers=function() return {} end,
    gather=function(ids, target)
        assert(#ids==1 and target==tree.id)
        return "ok", "none", 1
    end,
    units=function(q)
        if q.category=="citizen" then return {worker.id} end
        if q.category=="building" then return {site.id} end
        return {}
    end,
    unit=function(id)
        if id==worker.id then return worker end
        if id==site.id then return site end
    end,
    reach=function() return true end,
    repair=function(ids, target)
        assert(#ids==1 and ids[1]==worker.id and target==site.id)
        attempts = attempts+1
        if accepted then return "ok", "none", 1 end
        return "refused", "no_target", 0
    end,
    keys=function(t)
        local out={}
        for key in pairs(t) do out[#out+1]=key end
        table.sort(out)
        return out
    end,
}
local settle = helper(require("classic_lua.main").step, "nomad_bootstrap")
R.begin_step(view)
local function dispatch(id)
    assert(R.send_to_gather(memory, id, tree))
    assert(rm.cutting[id].tree == tree.id and rm.cutting[id].time == view.time)
end

dispatch(20)
dispatch(21)
R.cutter_lost(rm, 20, 5, 51000)
local first = rm.tree_losses[tree.id]
assert(first.last==51000 and first.avoid==0)
accepted = false
repair(view, memory)
assert(attempts==1 and rm.cutting[21])
accepted = true
repair(view, memory)
assert(attempts==2 and not rm.cutting[21])
R.cutter_lost(rm, 21, 5, 52000)
assert(rm.tree_losses[tree.id]==first and first.avoid==0)
-- A worker who received no replacement order can still confirm the warning.
dispatch(22)
R.cutter_lost(rm, 22, 5, 53000)
assert(rm.tree_losses[tree.id].avoid==173000)

for _, id in ipairs({31, 32, 33}) do dispatch(id) end
local function order(ids, kind, x, y, n)
    assert(#ids==2 and ids[1]==31 and ids[2]==32 and kind=="tower" and x==18 and y==22)
    return "ok", "none", n, 1234
end
local status, why, n, id = P.send_crew(nil, memory, {31,32}, order, "tower", 18, 22, 1)
assert(status=="ok" and why=="none" and n==1 and id==1234)
assert(rm.cutting[31] and rm.cutting[32] and rm.cutting[33])
status, why, n, id = P.send_crew(nil, memory, {31,32}, order, "tower", 18, 22, 2)
assert(status=="ok" and why=="none" and n==2 and id==1234)
assert(not rm.cutting[31] and not rm.cutting[32] and rm.cutting[33])
assert(P.send_crew(nil, {}, {31,32}, order, "tower", 18, 22, 2)=="ok")

-- A worker hit while travelling may be ordered to repair the wall a
-- moment later. Separate the same attack from a later fight.
memory.t.personality = {}
local function hit(id, at, damage)
    militia.on_events(memory, {{kind="attacked", unit=id, attacker=5, damage=damage}}, at)
end
local function finish(ids, target)
    assert(target == site.id)
    return "ok", "none", #ids
end
local function change_job(id, damage, job)
    dispatch(id)
    hit(id, 52000, damage)
    P.send_crew(nil, memory, {id}, job or finish, site.id)
end
change_job(41, 12)
assert(rm.cutting[41].reassigned)
hit(41, 82000, 4)
R.cutter_lost(rm, 41, 5, 112000)
assert(rm.tree_losses[tree.id].last==112000)
change_job(42, 12)
hit(42, 82001, 4)
assert(not rm.cutting[42])
change_job(43, 12)
R.cutter_lost(rm, 43, 5, 82001)
assert(rm.tree_losses[tree.id].last==112000)
change_job(44, 0)
hit(44, 53000, 12)
assert(not rm.cutting[44])
change_job(45, 12)
hit(45, 81000, 12)
hit(45, 110000, 12)
hit(45, 139000, 12)
R.cutter_lost(rm, 45, 5, 140001)
assert(rm.tree_losses[tree.id].last==112000)
function ai.garrison(ids, target) return finish(ids, target) end
change_job(46, 12, ai.garrison)
assert(not rm.cutting[46])
dispatch(48)
militia.on_events(memory, {{kind="attacked", unit=48, damage=12}}, 52000)
P.send_crew(nil, memory, {48}, finish, site.id)
assert(rm.cutting[48].reassigned and rm.cutting[48].hit==52000)
dispatch(47)
hit(47, 52000, 12)
view.time = 55000
R.begin_step(view)
dispatch(47)
assert(rm.cutting[47].hit==52000)
P.send_crew(nil, memory, {47}, finish, site.id)
assert(rm.cutting[47].reassigned)
dispatch(47)
assert(not rm.cutting[47].hit)
hit(47, 56000, 12)
view.time = 58000
R.begin_step(view)
tree.id = 75
dispatch(47)
assert(not rm.cutting[47].hit)

-- Nomad openings issue a build before the usual economy pass.
function U.drop_class() return "b_settlement" end
function ai.find_site(class, x, y)
    assert(class=="b_settlement" and x==worker.x and y==worker.y)
    return 21, 32
end
function ai.build(ids, class, x, y)
    assert(#ids==1 and ids[1]==21 and class=="b_settlement" and x==21 and y==32)
    return "ok", "none", 1, 42
end
dispatch(21)
settle(view, memory)
assert(not rm.cutting[21] and rm.cutting[33])
print("Classic crew reassignment tests passed")
