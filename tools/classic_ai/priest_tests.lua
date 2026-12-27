-- Run from the repo root. Follow defence requests through the real
-- production queue and the personnel pass that sees the unit arrive.
package.path = "data/ai/?.lua;" .. package.path
local Army = require("classic_lua.army")
local R, U = require("classic_lua.resource"), require("classic_lua.units")
local P = require("classic_lua.purchasing")
local function up(fn, key)
    for i = 1, math.huge do
        local name, value = debug.getupvalue(fn, i)
        assert(name, key)
        if name == key then return value end
    end
end
local create = up(up(Army.step, "attack"), "create_group")
local allocate = up(up(create, "select_units"), "special_slots")
local fill = up(Army.step, "fill_requests")
local b = {priest_chance_k=1000, priest_pop_percentage_k=20, priest_max_per_group=3,
           prophet_chance_k=1000, prophet_pop_percentage_k=200, prophet_max_per_group=1}
local view = {time=0, player=1, epoch=2, era=2, epoch_count=15, population=15, population_cap=400,
              town_x=5, town_y=6, army_strength=200, threat_strength=0, boats=0,
              stock={food=500, gold=500, wood=0, stone=0, iron=0}}
local temple = {id=1, type="b_temple", built=true, queue=0}
local barracks = {id=2, type="b_barracks", built=true, queue=0}
local tech = {}
for id, name in ipairs({"priest", "emissary", "prophet", "spear"}) do
    tech[name] = {id=1000+id, makes=name, epoch=0, producers={id == 4 and barracks.type or temple.type},
                  affordable=true, producible=true}
end
local memory, live, orders, food
local function reset()
    memory = {army={groups={}}, cp={}, t={behavior=b, personality={}, cheats={}, epoch_count=15}}
    temple.producing, temple.queued, temple.queue, temple.built = nil, {}, 0, true
    barracks.queued, barracks.producing, barracks.queue = {}, nil, 0
    orders, live, food = {}, nil, 500
    R.begin_step(view)
end
ai = {
    keys=function(t)
        local keys = {}
        for k in pairs(t) do keys[#keys+1] = k end
        table.sort(keys)
        return keys
    end,
    time=function() return view.time end,
    stock=function() return {food=food, wood=0, stone=0, gold=view.stock.gold, iron=0} end,
    me=function() return 1 end,
    random=function(_, hi) return hi end,
    class=function(name)
        return {domain="land", attack_unit=true, defense_unit=true, ai_kind=name == "spear" and 2 or 3,
                cost=name == "spear" and {food=40} or name == "emissary" and {food=40, gold=100}
                    or {food=50, gold=125}}
    end,
    units=function(f)
        if f.category == "building" then return {1,2} end
        if f.type == temple.type then return {1} end
        if f.type == barracks.type then return {2} end
        if live and f.type == live.type and (not f.held or live.held == f.held)
                and (not f.idle or live.action == "idle") then return {live.id} end
        return {}
    end,
    unit=function(id) return id == 1 and temple or id == 2 and barracks or live end,
    get=function() return {producing={temple.producing}, queue={temple.queue}} end,
    train=function(id, name)
        if id == 1 then
            assert(temple.queue == 0 and name ~= "prophet")
            temple.producing, temple.queue = tech[name].id, 1
        else
            assert(id == 2 and name == "spear")
            -- Record accepted training, including units behind the first one.
            if barracks.producing then
                table.insert(barracks.queued, tech[name].id)
            else
                barracks.producing = tech[name].id
            end
            barracks.queue = barracks.queue + 1
        end
        orders[#orders+1] = name
        return "ok"
    end,
    take=function(ids)
        assert(#ids == 1 and ids[1] == live.id)
        live.held = "script"
    end,
    move=function() return "ok" end,
}
function U.class_tech(_, name) return tech[name] end
local function plan(name, kind, size)
    P.forecast(view, memory)
    local n = size or 6
    local slots, left = allocate(view, memory, kind or 1, n, n, {}, {}, {}, {[3]={name, "prophet"}})
    assert(left + #slots == n and #slots <= 1)
    return slots[1]
end
local function group(name)
    local slots = {"spear"}
    if name then table.insert(slots, 1, name) end
    return create(view, memory, 1, 1, 2, "defend", nil, nil,
        {count=#slots, held={}, slots=slots, strength=100, sea_k=0})
end
local function reconcile()
    fill(view, memory)
    P.reconcile(view, memory, require("lib.groups").all(memory.army), {}, false)
end
local function step()
    view.time = view.time + 1000
    R.begin_step(view)
    P.train_units(view, memory)
    reconcile()
end

for _, name in ipairs({"priest", "emissary"}) do
    reset()
    local other = name == "priest" and "emissary" or "priest"
    assert(not plan(name, 0) and not plan(name, 1, 1))
    view.threat_strength = 300
    assert(not plan(name))
    view.threat_strength = 0
    temple.built = false
    assert(not plan(name))
    temple.built = true
    tech[name].affordable = false
    assert(not plan(name))
    tech[name].affordable = true
    b.priest_pop_percentage_k = 0
    assert(not plan(name))
    b.priest_pop_percentage_k = 20
    assert(plan(name) == name)
    local first = group(plan(name))
    assert(not plan(other), "two groups reserved a converter in one step")
    reconcile()
    assert(U.is_requested(memory, name))
    step()
    assert(table.concat(orders, ",") == name .. ",spear")
    -- Ordinary training continues while the temple is occupied.
    group(plan(other))
    step()
    step()
    assert(table.concat(orders, ",") == name .. ",spear,spear")
    live = {id=8, player=1, x=5, y=7, hp=100, type=name, held="engine", action="idle"}
    temple.producing, temple.queue = nil, 0
    step()
    assert(#first.units == 1 and first.units[1] == live.id and live.held == "script")
    assert(#first.slots == 1 and first.slots[1].c == "spear")
    assert(not plan(other) and not plan(name))
    live.held = "engine"
    assert(plan(other) == name, "reuse an idle converter before buying another")
    local reuse = group(plan(other))
    live.action = "attack"
    step()
    assert(#reuse.slots == 1 and not U.is_requested(memory, name), "do not replace a busy converter")

    reset()
    -- A previously paid order survives expiry of its original group.
    temple.queued = {tech[other].id}
    assert(not plan(name))
    temple.queued = {}
    local g = group(plan(name))
    reconcile()
    view.stock.gold = 0
    step()
    assert(not U.is_requested(memory, name) and R.state(memory).needs.gold == 0)
    assert(#g.slots == 1 and g.slots[1].c == "spear")
    view.stock.gold = 500
    step()
    assert(table.concat(orders, ",") == "spear", "unpaid support order survived release")
end
-- An earlier order can consume the surplus between planning and payment.
-- At 43 food a discounted Emissary and a soldier each fit, but only one
-- can be paid. A support request at the front must yield to the soldier.
reset()
local g = group(plan("emissary"))
reconcile()
food = 43
step()
assert(table.concat(orders, ",") == "spear" and not U.is_requested(memory, "emissary"))
assert(#g.slots == 1 and g.slots[1].c == "spear" and not plan("emissary"))
food = 140
assert(plan("emissary") == "emissary")
print("Classic defensive priest checks passed")
