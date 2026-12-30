-- Run from the repository root with Lua 5.5. The snapshot must leave
-- the job search and its rate-limited warning untouched.
package.path = "data/ai/?.lua;" .. package.path
local ERA = require("lib.era")
package.loaded["classic_lua.tune"] = {C = {farm = "farm"}, guard = function(v) return v.guard_class end, b = function(_, k)
    assert(k == "mining_limit")
    return 6
end}
local busy = false
package.loaded["lib.groups"] = {over_share = function() return busy end}
local R = dofile("data/ai/classic_lua/resource.lua")
local view = {town_x=30, town_y=30, time=61000, epoch=2, era=ERA.copper}
local rm = {danger={{x=50,y=80}}, lists={idle={1,2}, food={3}, wood={4}, iron={5}, gold={}, stone={}},
    wanted={food=1, wood=1, iron=1, gold=1, stone=0},
    centres={{active=true, u={11,12,13,14,15,16,17,18,19,20,21,22}}, {active=false, u={23}}}}
local memory = {t={}, rm=rm, civ={farm_type="plot"},
    worker_towers={{x=45,y=30,radius=4,until_ms=99999,mines={[13]=99999}}}}
local units = {}
local function add(id, x, y, kind, amount)
    units[id] = {id=id, x=x, y=y, built=id<=4, kind=kind, amount=amount or 100}
end
add(1, 30, 30)
add(2, 33, 30)
add(3, 51, 79)
add(4, 95, 90)
add(5, 33, 30)
add(6, 49, 80)
add(7, 94, 89)
add(11, 34, 33, "iron")
add(12, 46, 33, "iron")
add(13, 30, 36, "iron")
add(14, 62, 30, "iron")
add(15, 22, 28, "iron")
add(16, 50, 80, "iron")
add(17, 95, 90, "iron")
add(18, 28, 20, "iron")
add(19, 12, 24, "iron")
add(20, 13, 24, "iron")
add(21, 12, 23, "gold", 0)
add(22, 21, 24, "stone")
add(23, 20, 28, "gold")
ai = {
    unit = function(id) return units[id] end,
    units = function(q) assert(q.type=="plot"); return {1,2,3,4,5,6,7,8} end,
    memory = function(q) assert(q.armed and q.enemy); return {{x=95,y=90}} end,
    reach = function(_, _, x) return x ~= 28 end,
    gatherers = function() return {[1]=1,[13]=1,[15]=6,[20]=2} end,
}
local out, write = {}, print
print = function(line) out[#out+1] = line end
R.begin_step(view)
busy = true
R.supply(view, memory)
busy, view.epoch, view.era = false, 1, ERA.stone
R.supply(view, memory)
view.epoch, view.era, memory.t.deathmatch = 2, ERA.copper, true
R.supply(view, memory)
memory.t.deathmatch = false
assert(#out == 0)
-- A stop or garrison order can invalidate previously planned jobs.
-- Neither the mine totals nor the field count should keep them.
R.add_gatherers(13, 1)
R.add_gatherers(2, 1)
R.supply(view, memory)
assert(R.gatherers(13) == 2 and R.gatherers(2) == 1)
R.add_gatherers(13, -1)
R.add_gatherers(2, -1)
assert(#out == 4 and not memory.tower_log)
assert(out[1] == "classic_lua supply.fields staffed=1 free=1 recent=1 enemy=1 unfinished=3 open=1 hit=1 unsafe=1 spare=1", out[1])
assert(out[2] == "classic_lua supply.mines kind=gold want=1 assigned=0 limit=6 from=30,30 orders=0 omitted=0 sites=21:12,23:0:empty/23:20,28:0:inactive", out[2])
assert(out[3] == "classic_lua supply.mines kind=iron want=1 assigned=1 limit=6 from=30,30 orders=9 omitted=2 sites="
    .. "11:34,33:0:open/12:46,33:0:tower/13:30,36:1:warning/14:62,30:0:crossing/15:22,28:6:full/"
    .. "16:50,80:0:recent/17:95,90:0:enemy/18:28,20:0:disconnected", out[3])
assert(out[4] == "classic_lua supply.mines kind=stone want=0 assigned=0 limit=6 from=30,30 orders=0 omitted=0 sites=22:21,24:0:open", out[4])
assert(R.farms(memory, true, 8)[1].id == 2 and R.farms(memory, false, 8)[1].id == 5)
assert(R.tower_risk(memory, {x=30,y=30}, units[13]))
assert(memory.tower_log == view.time and #out == 5 and out[5]:find("tower.skip",1,true))
assert(#R.farms(memory, true, 8, true) == 1)
assert(out[6] == "classic_lua supply.plots vacant=1 partial=0 omitted=0 sites=2:33,30:free/3:51,79:recent/4:95,90:enemy", out[6])
assert(#R.farms(memory, true, 1, true) == 1)
assert(out[7] == "classic_lua supply.plots vacant=1 partial=1 omitted=0 sites=2:33,30:free", out[7])
-- Nine unsafe fields before an open one. Cap the diagnostic without
-- capping the search, and do not log another scan from an assignment.
local ids = {}
for id = 30, 38 do
    add(id, 95, 90)
    units[id].built = true
    ids[#ids+1] = id
end
ids[#ids+1] = 2
ai.units = function() return ids end
assert(R.farms(memory, true, 8, true)[1].id == 2)
assert(out[8]:find("vacant=1 partial=0 omitted=2", 1, true) and not out[8]:find("38:", 1, true))
assert(R.farms(memory, true, 8)[1].id == 2 and #out == 8)
view.guard_class = "tower"
local plots = ai.units
local tower_ids = {21,22,23}
ai.stock = function() return {stone=51} end
ai.class = function(c) assert(c=="tower"); return {cost={stone=148}} end
ai.units = function(q)
    if q.category=="building" then return {30,table.unpack(tower_ids)} end
    return plots(q)
end
local function types(list)
    local names = {}
    for i, id in ipairs(list) do
        names[i] = id == 30 and "b_barracks" or (id == 21 and "b_guard_tower_bronze" or "tower")
    end
    return {type=names}
end
ai.get = function(list, fields)
    if fields[1]=="type" then return types(list) end
    assert(table.concat(list,",")=="21,22,23")
    return {x={25,30,26}, y={22,26,18}, built={true,false,true}, range={500,600,500}, attack={1,1,0}}
end
memory.bm={q={{},{ {class="tower"}, {class="other"} }}}
R.supply(view,memory)
assert(out[#out]=="classic_lua supply.guards class=tower price=148 stone=51 queued=1 count=3 part=1/1 towers="
    .."21:25,22:500:armed/22:30,26:600:pending/23:26,18:500:idle",out[#out])
tower_ids={}
memory.bm=nil
R.supply(view,memory)
assert(out[#out]=="classic_lua supply.guards class=tower price=148 stone=51 queued=0 count=0 part=1/1 towers=-")
assert(not memory.bm)
for i=1,13 do tower_ids[i]=1000000000+i end
ai.get=function(list,fields)
    if fields[1]=="type" then return types(list) end
    local a={x={},y={},built={},range={},attack={}}
    for i in ipairs(list) do
        a.x[i],a.y[i],a.built[i],a.range[i],a.attack[i]=999,999,false,1100,0
    end
    return a
end
R.supply(view,memory)
for i=1,3 do
    local line=out[#out-3+i]
    assert(#line<400 and line:find("count=13 part="..i.."/3",1,true))
end
assert(out[#out]:find("1000000013:999,999:1100:pending",1,true))
write("Classic supply snapshot tests passed")
