-- Price and move the same living units when an upgrade or conversion
-- has happened since the last group update.
package.path = "data/ai/?.lua;" .. package.path
local A = require("classic_lua.army")
local G = require("lib.groups")
local ERA = require("lib.era")
local units = {}
for id = 1, 13 do
    units[id] = {x=id, y=10, id=id, hp=10, attack=3, speed=1, player=1, type="inf02_spearman"}
end
units[1], units[2].player, units[3].inside = nil, 2, 500
units[4], units[5] = units[11], units[11]
units[6].type, units[6].attack = "gun_siege04_catapult", 7
units[7].x = 123  -- a different continent
units[8].player = 2
units[9] = units[13]

local taken
ai = {
    me=function() return 1 end,
    time=function() return 3000000 end,
    tile=function(x) return {continent=x==123 and 2 or 1} end,
    unit=function(id) return units[id] end,
    units=function(opts)
        assert(opts.held=="engine" and opts.category=="soldier")
        return {12}
    end,
    move=function() end,
    take=function(ids) taken=table.concat(ids, ",") end,
    keys=function(t)
        local keys={}
        for key in pairs(t) do keys[#keys+1]=key end
        table.sort(keys)
        return keys
    end,
    get=function(ids, names)
        local out = {}
        for _, name in ipairs(names) do
            local col = {}
            for i, id in ipairs(ids) do col[i] = units[id] and units[id][name] end
            out[name] = col
        end
        return out
    end,
}
local view = {time=ai.time(), town_x=10, town_y=10, era=ERA.bronze, epoch=3, citizens=60}
local a = {cit_seen={[2]=50}}
local pool = G.create(a, {role="pool"})
pool.units, pool.aims = {1,2,3,4,5,6,7}, {[4]=1,[2]=1}
local guard = G.create(a, {role="army"})
guard.units, guard.phase, guard.cx, guard.cy = {8,9,10}, "task", 7, 10
local deployed = G.create(a, {role="army"})
deployed.units, deployed.mission, deployed.phase, deployed.cx, deployed.cy = {1,2}, 2, "task", 7, 10
local ids, power, kinds, upgrades = A.push_candidates(view, a)
assert(table.concat(ids,",")=="11,6,12,13,10")
assert(table.concat(power,",")=="30,100,130,160,190")
assert(#kinds==5 and kinds[2]=="gun_siege04_catapult")
assert(pool.lost==0 and guard.lost==0 and pool.aims[4] and pool.aims[2])
assert(table.concat(pool.units,",")=="1,2,3,4,5,6,7" and table.concat(guard.units,",")=="8,9,10")
assert(upgrades[4]==11 and upgrades[5]==11 and upgrades[9]==13)
assert(#deployed.units==2 and deployed.lost==0, "leave an active attack alone")
local say, notes = print, {}
print = function(line) notes[#notes+1] = line end
local n = A.send_push(view, {army=a}, {player=2,town_x=39,epoch=3}, 40, 20, ids, 4, 43, 10, upgrades)
print = say
local g = assert(G.role(a,"push"))
assert(n==4 and g.push_str==160 and g.push_n==4)
assert(taken=="11,6,12,13" and table.concat(g.units,",")==taken)
assert(table.concat(pool.units,",")=="1,2,3,7" and table.concat(guard.units,",")=="8,10")
assert(not pool.aims[4] and pool.aims[2])
assert(notes[1]:find("army.swap id="..guard.id.." old=9 new=13",1,true))
assert(notes[#notes]:find("guns=1",1,true) and notes[#notes]:find("sent=4",1,true))
print("Classic assault rosters and field gun counts passed")
