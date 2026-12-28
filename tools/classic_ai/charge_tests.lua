-- Check the actual move and attack orders that leave the group step.
package.path = "data/ai/?.lua;" .. package.path
local G = require("lib.groups")
local musketeer, rider = "inf08_musketeer", "cav07_royal_cuirassier_sword"
local view = {time=1000, town_x=10, town_y=10}
local units, mem, g, orders, refuse, close
local siege = {battery=function() end, escort=function() end}

local function command(ids, what)
    for _, id in ipairs(ids) do
        assert(not orders[id], "an order overwrote an earlier move or shot")
        orders[id] = what
    end
    return "ok", nil, #ids
end
ai = {
    time=function() return view.time end,
    me=function() return 1 end,
    unit=function(id) return units[id] end,
    keys=function(t)
        local ids = {}
        for id in pairs(t) do ids[#ids+1] = id end
        table.sort(ids)
        return ids
    end,
    get=function(ids) assert(#ids == 0) return {} end,
    seen=function(q)
        assert(q.enemy)
        if q.category then return {} end
        return close and {101,102} or {101}
    end,
    move=function(ids, x, y, opts)
        assert(x==(units[12] and 44 or 45) and y==40 and opts.forced)
        if refuse then return "blocked" end
        return command(ids, "move")
    end,
    attack=function(ids, target)
        assert(target==101 or target==102)
        return command(ids, "fire")
    end
}
local function add(id, name, x, range, enemy)
    units[id] = {id=id, type=name, x=x, y=40, category="soldier", player=enemy and 2 or 1,
                 action="idle", hp=400, hp_max=400, range=range, attack=50, armed=true}
    if not enemy then g.units[#g.units+1] = id end
end
local function reset()
    units, mem, view.time, refuse, close = {}, {}, 1000, false, false
    g = G.create(mem, {role="army", task="attack", target=2, x=89, y=40})
    g.phase, g.state, g.mission = "task", "moving", 2
    for i=1,8 do add(i, musketeer, 45, 500) end
    for i=9,11 do add(i, rider, 49, 100) end
    add(101, musketeer, 55, 500, true)
end
local function step(now, reservations, active)
    view.time, orders, G.committed = now, {}, reservations or {}
    G.step(view, mem, 0, active ~= false, siege)
end

reset()
step(1000)
assert(g.charge_t==1000 and g.state=="fighting")
for i=1,8 do assert(orders[i]=="fire" and g.aims[i]==101) end
for i=9,11 do assert(orders[i]=="move" and not g.aims[i] and G.committed[i]) end
units[9].x = 46
units[10].action, units[10].tx, units[10].ty = "move", 45, 40
step(2000)
assert(not orders[9] and not orders[10] and orders[11]=="move")
units[101].x = 51
step(3000)
for i=9,11 do assert(orders[i]=="fire" and not G.committed[i]) end
assert(g.charge_next==33000 and not g.charge_t)
units[101].x = 55
step(4000)
assert(not next(G.committed), "a charge cannot pull back immediately")

reset()
step(1000)
step(9000)
assert(orders[9]=="fire" and not g.charge_t, "released after eight seconds")
reset()
step(1000)
step(34000)
assert(g.charge_t==34000 and orders[9]=="move", "a stale contact cannot consume a new approach")

reset()
refuse = true
step(1000)
assert(not g.charge_t and orders[9]=="fire" and not next(G.committed))
reset()
step(1000, {[9]=true})
assert(not orders[9] and not g.charge_t, "leave reserved units to the other order")
for i=1,11 do
    if i~=9 then assert(orders[i]=="fire", "a reserved rider cannot cancel the volley") end
end
reset()
step(1000, {[9]=true, [10]=true})
assert(not g.charge_t and not orders[9] and not orders[10] and orders[11]=="fire")
for i=1,8 do assert(orders[i]=="fire") end
reset()
add(13, rider, 48, 100)
step(1000, {[9]=true})
assert(g.charge_t and not orders[9] and orders[10]=="move" and orders[13]=="move")
for i=1,8 do assert(orders[i]=="fire") end
reset()
step(1000, nil, false)
assert(not g.charge_t and orders[9]=="fire", "other group callers retain their own combat")
reset()
close = true
add(102, musketeer, 50, 500, true)
step(1000)
assert(not g.charge_t and orders[9]=="fire", "a nearby threat releases the cavalry")
reset()
units[101].attack = 0
step(1000)
assert(not g.charge_t and orders[9]=="fire")
reset()
add(12, "gun_artillery08_bombard", 44, 1100)
step(1000)
assert(not g.charge_t and not next(G.committed), "keep the battery escort in place")
assert(orders[9]=="move" and orders[12]=="fire")
reset()
g.wait_gun = {group=8}
step(1000)
assert(not g.charge_t and orders[9]=="fire", "respect a linked battery")
print("Classic gun line cavalry checks passed")
