-- Pass the root prepared with raids/prepare.py. Exercise the staged modules.
local root = assert(arg[1])
package.loaded["lib.units"] = {}
local function load_policy(name)
    return dofile(root .. "/" .. name .. "/classic_lua/lib/groups.lua")
end
local units = {}
for id, kind in ipairs({"sword", "bow", "ram", "sword"}) do
    units[id] = {id=id, type=kind, category="soldier", x=10, y=10, hp=100,
                 attack=5, range=kind=="bow" and 500 or 100}
end
units[5] = {id=5, type="citizen", category="citizen", x=19, y=10}
local function keys(t)
    local out = {}
    for k in pairs(t) do out[#out+1] = k end
    table.sort(out)
    return out
end
local enemy, tower, moves, attacks
ai = {
    time=function() return 61000 end,
    keys=keys,
    unit=function(id) return units[id] end,
    class=function(name)
        if name=="tower" then return {attack=10, range=500} end
        return {ai_kind=name=="ram" and 20 or 0}
    end,
    get=function() return {} end,
    seen=function(q) return enemy and not q.category and not q.armed and {5} or {} end,
    memory=function() return tower and {{x=20,y=10,type="tower"}} or {} end,
    reach=function() return true end,
    tile=function() return {} end,
    attack=function(ids,target) attacks[#attacks+1]=target end,
    move=function(ids,x,y,opts) moves[#moves+1]={ids=ids,x=x,y=y,forced=opts.forced} end,
}
local view = {epoch=2, time=61000, town_x=0, town_y=0}
local function step(policy, task, x)
    local g = {task=task, role="raid", id=1, units={1,2,3,4}, aims={}, state="moving",
               target=3, x=x, y=10, home_x=0, home_y=0, way_t=0}
    moves, attacks = {}, {}
    policy.step(view,{groups={g}})
    return g
end
local ranks = load_policy("ranks")
ranks.committed[4] = true
step(ranks,"raid",40)
assert(#moves==3 and moves[1].x==24 and moves[2].x==21 and moves[3].x==19)
for i, m in ipairs(moves) do assert(#m.ids==1 and m.ids[1]==i) end
step(ranks,"retreat",40)
assert(#moves==1 and moves[1].forced)
view.epoch=1
step(ranks,"raid",40)
assert(#moves==1 and #moves[1].ids==3)
view.epoch=2
local avoid = load_policy("avoid")
-- At dispatch the pool can still carry a pre-upgrade id.
local observer = load_policy("probe")
units[9] = units[1]
ai.take = function() end
moves = {}
local saved, record = print
print = function(s) record = s end
observer.create({}, {role="raid", task="raid", units={9, 2, 99}})
print = saved
assert(record == "trial.roster id=1 units=1,2")
-- The periodic attack roster has its own scope outside raid dispatch.
view.time = 60000
step(observer,"attack",40)
view.time = 61000
enemy, tower = true, true
step(load_policy("probe"),"raid",20)
assert(attacks[1]==5, "reproduce incumbent attack on protected citizen")
local g = step(avoid,"raid",20)
assert(#attacks==0 and g.flank_x==20 and (g.x~=20 or g.y~=10))
tower=false
step(avoid,"raid",20)
assert(attacks[1]==5)

local old = {x=12,y=12,range=500,type="b_guard_tower_paleo"}
local class = "b_guard_tower_copper"
local T = {C={dock=1, navy_yard=2, space_dock=3}, tower_class=function() return class end,
           b=function() return 1000 end}
local R = {
    d2=function(x,y,a,b) return (x-a)^2+(y-b)^2 end,
    unit=function() return old end, state=function() return {} end, town=function() return 10,10 end,
    find_site=function(_,x,y) return x+1,y end, enemy_near=function() return false end,
}
package.loaded["classic_lua.tune"], package.loaded["classic_lua.resource"] = T,R
ai.class=function() return {range=500} end
ai.units=function(q)
    if q.category=="building" then return {10} end
    assert(q.category=="citizen" and q.action=="gather")
    return {1,2,3,4,5,6,7,8,9}
end
ai.get=function() return {x={12,12,12,12,12,31,31,31,31},y={12,12,12,12,12,31,31,31,31},inside={}} end
local build = dofile(root .. "/worksite/classic_lua/build.lua")
local x,y,_,n = build.find_site(view,{t={}},class)
assert(x==32 and y==31 and n==4, "skip workers already covered by an older tower")

local file = assert(io.open(root .. "/escape/classic_lua/army.lua"))
local src = file:read("a")
file:close()
local first = assert(src:find("M.RAID = {", 1, true))
local last = assert(src:find("-- New (AI_RESEARCH 8.94)", first, true))
local escaping = {id=7, task="retreat", role="raid", units={1,2}, raid_sent=1000, raid_n=2}
local memory, disbanded = {}, false
local env = setmetatable({
    M={}, G={
        note_spots=function() end, role=function() return escaping end,
        disband=function() disbanded=true end,
    },
    army=function(m) return m end,
}, {__index=_G})
local raid = assert(load(src:sub(first, last-1) .. "return raid_step", "escape", "t", env))()
raid(view, memory)
assert(not disbanded and memory.next_raid==121000)
view.time=86000
raid(view, memory)
assert(not disbanded)
view.time=91000
raid(view, memory)
assert(disbanded and memory.next_raid==121000, "no extra cooldown after the escape")
disbanded=false
escaping.task, escaping.state = "defend","arrived"
view.time=96000
raid(view, memory)
assert(disbanded, "release on arrival at home")
