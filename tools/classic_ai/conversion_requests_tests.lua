-- A conversion can finish between two reads of the player's technology tree.
package.path = "data/ai/?.lua;" .. package.path
local U = require("classic_lua.units")
local P = require("classic_lua.purchasing")
local R = require("classic_lua.resource")
local ERA = require("lib.era")
local now = {time=4000, epoch=3, era=ERA.bronze, epoch_count=15, population=12, population_cap=500,
             army_count=0, threat_strength=0, army_strength=0, boats=0}
local memory = {t={epoch_count=15,personality={},deathmatch=true},cp={favorite_land="mace",favorite_sea="boat"}}
local settled, calls, reads, paid, building = false, 0, 0, {}, {id=7,built=true,queue=0}
local group = {mission=1, slots={{c="mace"}, {c="mace"}}}
local raid = {mission=2, slots={{c="mace"}}}
local classes = {
    mace={tech=3011,cost={iron=30}}, sword={tech=4023,cost={iron=40}},
    club={tech=1011}, boat={tech=2000}
}
local function records()
    local function unit(name, epoch, available, obsolete)
        return {id=classes[name].tech, makes=name, epoch=epoch, producers={"yard"}, cost={},
                available=available, obsolete=obsolete, producible=available}
    end
    return {
        unit("club",0,false,true), unit("mace",2,not settled,settled), unit("sword",3,settled,false),
        unit("boat",1,true,false),
        {id=3080,epoch=2,cost={},kind=7,researched=true,conversions={{from="club",to="mace"}}},
        {id=4081,epoch=3,cost={},kind=7,researched=settled,conversions={{from="mace",to="sword"}}},
        {id=5000,epoch=4,cost={},kind=7,researched=false,conversions={{from="boat",to="frigate"}}}
    }
end
ai = {
    get=dofile("tools/classic_ai/unit_columns.lua"),
    used=function() return 0 end,
    class=function(c) return classes[c] end,
    keys=function(t)
        local a = {}
        for k in pairs(t) do a[#a+1] = k end
        table.sort(a)
        return a
    end,
    units=function(q) return (q.category=="building" or q.type=="yard") and {7} or {} end,
    unit=function(id) assert(id==7) return building end,
    techs=function(query)
        if query.id then
            assert(query.id==3011, "do not poll unrelated or future upgrades")
            reads = reads + 1
            return {records()[2]}
        end
        calls = calls + 1
        local list, packed = records(), {}
        for _, t in ipairs(list) do
            local flags = (t.researched and 1 or 0) + (t.available and 2 or 0)
                + (t.obsolete and 4 or 0) + (t.producible and 8 or 0)
            packed[#packed+1] = table.concat({t.id,flags,14,0,0,0,0,0}, ",")
        end
        return list, table.concat(packed, ";"), false
    end,
    train=function(id, name, n)
        assert(id==7 and name=="sword" and n==1, "never pay for a retired class")
        paid[#paid+1] = name
        building.queue = building.queue+1
        building.queued = {4023}
        return "ok", "none", 1
    end
}
function P.can_afford() return true end
local function step()
    now.time = now.time + 1000
    R.begin_step(now)
    U.tree(now)
    P.prefer_line(now,memory)
    P.reconcile(now,memory,{group,raid},{},true)
end
U.bind_tree(memory)
step()
assert(U.successor("club")=="mace" and not U.successor("mace"))
assert(#paid==0 and memory.um.waiting.mace==2 and memory.rm.needs.iron==60)
assert(not U.retired(now,memory,"mace") and not U.retired(now,memory,"boat"))
assert(calls==1 and reads==1 and memory.tree and now.paused==1)
settled = true
local function reload()
    local fresh = dofile("data/ai/classic_lua/units.lua")
    fresh.bind_tree(memory)
    fresh.tree(now)
    return fresh
end
assert(not reload().successor("mace"), "a reload must respect the old snapshot")
P.train_units(now,memory)
assert(reads==2 and #paid==0 and memory.tree==nil)
assert(memory.um.waiting.mace==2 and memory.rm.needs.iron==60 and not U.successor("mace"))
assert(U.tree(now).byClass.mace.available, "the same decision keeps the old tree")
assert(reload().successor("mace")=="sword", "a save after the refusal must expire the old snapshot")
building.producing, building.queue = 4023, 1
step()
assert(memory.cp.favorite_land=="sword" and memory.cp.favorite_sea=="boat")
assert(U.successor("club")=="sword" and not U.successor("sword"))
assert(group.slots[1].c=="sword" and raid.slots[1].c=="sword" and not raid.slots[1].asked)
assert(memory.um.waiting.mace==0 and memory.um.waiting.sword==1 and memory.rm.needs.iron==40)
P.train_units(now,memory)
assert(#paid==1 and memory.um.waiting.sword==0 and reads==2)
step()
assert(not U.is_requested(memory,"sword") and calls==4)
-- On 59608 the siege escort waited for 45 elephants after their
-- final age. Paid training, live soldiers and other classes stay.
do
    local tree = U.tree(now)
    classes.elephant = {tech=4040, cost={food=120, gold=80}}
    local old = {id=4040, makes="elephant", epoch=2, obsolete_epoch=now.epoch,
        producers={"yard"}, available=true, cost={}, obsolete=false, producible=false}
    tree.byId[4040], tree.byClass.elephant = old, old
    local guard = {c="mace"}
    local g = {id=16, mission=2, units={99}, minimum=12, slots={{c="elephant"},guard,{c="elephant"}}}
    local m = {t=memory.t}
    P.reconcile(now,m,{g},{},false)
    assert(#g.slots==3 and guard.c=="sword" and m.um.waiting.elephant==2)
    assert(m.rm.needs.gold==160 and m.rm.needs.food==240)
    old.obsolete = true
    -- A conversion before age expiry and a known upgrade path must
    -- both keep the request for normal reconciliation.
    assert(not U.expired_slot(now, "elephant") and not U.expired_slot(now, "unknown"))
    old.obsolete_epoch = now.epoch-1
    tree.upgrade.elephant = "boat"
    assert(not U.expired_slot(now, "elephant"))
    tree.upgrade.elephant = nil
    assert(U.expired_slot(now, "elephant"))
    P.reconcile(now,m,{g},{},false)
    assert(#g.slots==1 and g.slots[1]==guard and g.units[1]==99 and g.minimum==12)
    assert(m.um.waiting.elephant==0 and m.rm.needs.gold==0 and m.rm.needs.food==0)
    assert(not U.is_requested(m,"sword") and U.production(now, "sword")==2)
    P.reconcile(now,m,{g},{},false)
    assert(m.rm.needs.gold==0 and m.rm.needs.food==0)
end
-- On a tower upgrade, resolve the active line in the first decision
-- that receives the events, even when many towers changed together.
local copper, bronze = "b_guard_tower_copper", "b_guard_tower_bronze"
local finished = false
ai.techs = function()
    calls = calls + 1
    return {{id=461,makes=copper,available=not finished,obsolete=finished},
            {id=462,makes=bronze,available=finished,obsolete=false}}, "packed", false
end
now.time = now.time + 30001
U.active_lines(now,memory.cp)
assert(calls==5 and now.guard_class==copper)
now.time,finished = now.time+1000,true
U.tower_changed(memory,"inf04_phalanx")
U.tower_changed(memory,copper)
U.active_lines(now,memory.cp)
assert(calls==5 and now.guard_class==copper and memory.tree)
for _=1,8 do U.tower_changed(memory,bronze) end
assert(not memory.tree)
U.active_lines(now,memory.cp)
assert(calls==6 and now.guard_class==bronze and memory.cp.guard_class==bronze and memory.tree)
U.tower_changed(memory,bronze)
U.active_lines(now,memory.cp)
assert(calls==6)
print("Classic conversion, reservation, reload and reinforcement checks passed")
