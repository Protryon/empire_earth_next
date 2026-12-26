-- Pass army.lua with late_cover.patch applied.
package.path = "data/ai/?.lua;" .. package.path
local A = dofile(assert(arg[1]))
local G, R = require("lib.groups"), require("classic_lua.resource")
local ERA = require("lib.era")
local function binding(fn, key)
    for i = 1, math.huge do
        local name, value = debug.getupvalue(fn, i)
        assert(name, key)
        if name == key then return value end
    end
end
local raid = binding(A.step, "raid_step")

local function exercise(opts)
    local view = {time=3100000, player=1, era=opts.era or ERA.bronze, town_x=8, town_y=10,
        enemies={{player=2, town_x=65, town_y=64}}, threat_strength=opts.threat or 0}
    local units, taken, stopped, released = {}, {}, {}, {}
    ai = {
        me = function() return 1 end,
        time = function() return view.time end,
        keys = function(tab)
            local t = {}
            for key in pairs(tab) do t[#t+1] = key end
            table.sort(t)
            return t
        end,
        class = function() return {domain="land", speed=1, attack=5} end,
        get = function(ids)
            local v = {id={}, player={}, inside={}}
            for i,id in ipairs(ids) do
                v.id[i], v.player[i], v.inside[i] = id, units[id].player, units[id].inside
            end
            return v
        end,
        unit = function(id) return units[id] end,
        move = function() end,
        take = function(ids) for _,id in ipairs(ids) do taken[id] = true end end,
        release = function(ids) for _,id in ipairs(ids) do released[id] = true end end,
        stop = function(ids) for _,id in ipairs(ids) do stopped[id] = true end end,
        seen = function(o) assert(o.armed and o.enemy) return opts.enemy and {400} or {} end,
    }
    local a = {spots_t=view.time}
    local memory = {army=a, t={personality={demand_split=true}, deathmatch=opts.dm}, militia={fight={}}}
    if opts.untuned then memory.t = nil end
    R.begin_step(view)
    R.bind_classes(memory)
    local troop = "inf04_phalanx"
    local function attach(g, id, class, away)
        units[id] = {id=id, player=1, hp=120, attack=5, type=class, x=away and 40 or 7, y=9}
        g.units[#g.units+1] = id
    end
    local battery = G.create(a, {role="army", task="defend"})
    battery.enemy, battery.mission = opts.target or 2, 2
    battery.phase, battery.phase_t = opts.phase or "wait", view.time - (opts.wait or 120000)
    battery.raid_help = opts.prior
    for i=1,opts.guns or 2 do attach(battery, 80+i, "gun_siege04_catapult", opts.away) end
    for i=1,opts.crew or 8 do attach(battery, 90+i, troop) end
    local old = #battery.units
    local g = G.create(a, {role="raid", task="raid", target=2})
    g.state, g.raid_sent, g.raid_n = opts.state or "arrived", view.time - (opts.ms or 6000), opts.size or 24
    for i=1,g.raid_n do attach(g, i, troop, opts.remote and i>opts.remote) end
    if opts.busy then
        units[1].action = "attack"
        memory.militia.fight[2] = view.time + 5000
        units[3].type = "gun_siege04_catapult"
        units[4].inside = 42
    end
    raid(view, memory)
    if opts.state == "fighting" then
        assert(a.groups[g.id] and not next(taken) and not next(stopped))
    else
        assert(not a.groups[g.id])
        for i=1,g.raid_n do
            assert((taken[i] or false) ~= (stopped[i] or false))
            assert(stopped[i] == released[i])
        end
    end
    if opts.busy then
        for i=1,4 do assert(not taken[i]) end
    end
    return #battery.units - old
end

assert(exercise({}) == 12)
assert(exercise({phase="gather", wait=0, size=17, busy=true}) == 7)
assert(exercise({crew=17}) == 3)
for _, opts in ipairs({
    {era=ERA.copper}, {dm=true}, {untuned=true}, {threat=1}, {enemy=true}, {state="fighting"},
    {target=3}, {prior=true}, {wait=119999}, {ms=30001}, {size=15}, {guns=1}, {crew=18},
    {remote=8}, {away=true}, {phase="out"}, {crew=0, remote=15},
}) do
    assert(exercise(opts) == 0)
end
print("Classic returned raid and waiting battery checks passed")
