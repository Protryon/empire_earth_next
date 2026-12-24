-- Exercise Classic's shared targeting code with real unit names and mixed orders.
package.path = "data/ai/?.lua;" .. package.path
local G = dofile(arg[1] or "data/ai/lib/groups.lua")
local function get(fn, name)
    for i = 1, math.huge do
        local key, value = debug.getupvalue(fn, i)
        assert(key, name)
        if key == name then return value end
    end
end
local step = get(G.step, "group_step")
local citizen, tower, infantry = 101, 102, 103
local actors = {}
local function make(id, player, kind, category, x)
    actors[id] = {id=id, type=kind, x=x, y=10, hp=100, range=100, attack=12, player=player,
                  armed=category~="citizen", category=category}
end
make(citizen, 1, "citizen", "citizen", 11)
make(tower, 1, "b_guard_tower_bronze", "building", 12)
make(infantry, 1, "inf02_spearman", "soldier", 13)
local sam, spear, ram, cat, other, dog = 1, 2, 3, 4, 5, 6
make(sam, 2, "inf02_sampson", "soldier", 10)
make(spear, 2, "inf02_spearman", "soldier", 10)
make(ram, 2, "siege04_ram", "soldier", 10)
make(cat, 2, "gun_siege04_catapult", "soldier", 10)
make(other, 2, "inf02_sampson", "soldier", 10)
make(dog, 2, "domestic_wolf", "soldier", 10)
actors[cat].range = 700
local visible, orders, moves, calls, stops
ai = {
    me=function() return 2 end,
    time=function() return 30000 end,
    seen=function() return visible end,
    memory=function() return {} end,
    unit=function(id) return actors[id] end,
    keys=function(t)
        local ids = {}
        for id in pairs(t) do ids[#ids+1] = id end
        table.sort(ids)
        return ids
    end,
    attack=function(ids, target)
        for _, id in ipairs(ids) do
            assert(not orders[id])
            orders[id] = target
        end
        return "ok"
    end,
    stop=function(ids)
        for _, id in ipairs(ids) do stops[id] = true end
    end,
    move=function(ids)
        for _, id in ipairs(ids) do moves[id] = true end
    end,
    can_hurt=function(kind, target)
        local key = kind .. ">" .. target
        calls[key] = (calls[key] or 0) + 1
        if kind == "inf02_sampson" or kind == "siege04_ram" then
            return target == "b_guard_tower_bronze"
        end
        return kind ~= "domestic_wolf" or target ~= "b_guard_tower_bronze"
    end,
}
local function run(ids, enemies, opts)
    opts = opts or {}
    local g = {id=7, task="attack", role="army", target=1, x=25, y=10, home_x=10, home_y=10,
               units=ids, state="moving", state_t=0, way_t=0, radius=12, aims=opts.aims or {},
               sea=opts.sea, can_hurt=opts.can_hurt, focus=opts.focus}
    visible, orders, moves, calls, stops = enemies, {}, {}, {}, {}
    step(g, {time=30000,town_x=10,town_y=10}, {}, opts.classic ~= false)
    return g
end

local g = run({sam, spear, ram, cat, other, dog}, {citizen, tower})
assert(orders[sam] == tower and orders[ram] == tower and orders[other] == tower)
assert(orders[spear] == citizen and orders[cat] == citizen and orders[dog] == citizen)
assert(g.aims[sam] == tower and next(moves) == nil)
-- Cache both misses and hits for one pass, including multiple Sampsons.
assert(calls["inf02_sampson>citizen"] == 1 and calls["inf02_sampson>b_guard_tower_bronze"] == 1)
actors[sam].action, actors[sam].target = "attack", citizen
g = run({sam, spear}, {citizen, tower}, {aims={[sam]=citizen}, focus=true})
assert(orders[sam] == tower and g.aims[sam] == tower)
assert(calls["inf02_sampson>citizen"] == 1)
actors[sam].target = tower
g = run({sam, spear}, {citizen, tower}, {aims={[sam]=tower}})
assert(not orders[sam] and g.aims[sam] == tower and orders[spear] == citizen)
actors[sam].action, actors[sam].target = nil, nil
-- Retain the rule against sending rams to a defended building.
g = run({ram, spear}, {tower, infantry})
assert(not g.aims[ram] and orders[spear] == infantry)
g = run({dog, spear}, {tower})
assert(not g.aims[dog] and orders[spear] == tower)
g = run({sam, spear}, {citizen})
assert(not g.aims[sam] and orders[spear] == citizen)
assert(not moves[sam] and not moves[spear], "an impossible target must not force a group move")
-- A restored group may still be chasing a worker. Cancel only its own pursuit.
actors[sam].action, actors[sam].target = "attack", citizen
g = run({sam, spear}, {citizen}, {aims={[sam]=citizen}})
assert(stops[sam] and not stops[spear] and not g.aims[sam] and orders[spear] == citizen)
g = run({sam, spear}, {citizen, tower}, {aims={[sam]=citizen}})
assert(orders[sam] == tower and not stops[sam])
actors[sam].target = tower
g = run({sam, spear}, {citizen}, {aims={[sam]=citizen}})
assert(not stops[sam] and not moves[sam])
actors[sam].target = citizen
G.committed[sam] = true
g = run({sam, spear}, {citizen, tower}, {aims={[sam]=citizen}})
assert(not orders[sam] and not moves[sam] and not stops[sam] and g.aims[sam] == citizen)
G.committed[sam] = nil
actors[sam].action, actors[sam].target = nil, nil
-- Leave other scripts and the explicit naval opt-in independent.
run({sam}, {citizen, tower}, {classic=false})
assert(orders[sam] == citizen and not next(calls))
run({sam}, {citizen, tower}, {sea=true})
assert(orders[sam] == citizen and not next(calls))
run({sam}, {citizen, tower}, {classic=false, sea=true, can_hurt=true})
assert(orders[sam] == tower)
print("Classic group weapon checks passed")
