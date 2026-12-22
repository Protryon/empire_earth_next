-- Pass the prepared responsive/classic_lua/army.lua. Run the actual decisions
-- with a small fake map, without starting the rest of the combat manager.
local file = assert(io.open(assert(arg[1])))
local src = file:read("*a")
file:close()
local function block(first, last)
    local i = assert(src:find(first, 1, true))
    return src:sub(i, assert(src:find(last, i, true)) - 1)
end

local units = {
    [1]={x=20,y=0,hp=40,hp_max=100,type="s",attack=5},
    [2]={x=29,y=0,hp=80,hp_max=100,type="s",attack=5},
    [3]={x=20,y=0}, -- worker
    [4]={x=21,y=0}, -- raider
    [5]={x=0,y=0},  -- hospital
}
local pool = {units={}}
for i=1,16 do pool.units[i] = i end
local g = {id=1,task="attack",role="army",mission=2,state="fighting",units={1,2,17,18},aims={}}
local view = {epoch=2,time=2000000,town_x=0,town_y=0,population=60,population_cap=100,
              enemies={{player=3,town_x=70,town_y=40}}}
local M, G, moves, attacks, raids = {}, {committed={}}, 0, 0, 0
local function d2(x,y,a,b) return (x-a)^2+(y-b)^2 end
local function near(q,u)
    local r=q.near
    return d2(r[1],r[2],u.x,u.y)<=r[3]^2
end
local ai = {
    unit=function(id) return units[id] end,
    keys=function() return {} end, -- no prior orders at the first triage
    reach=function() return true end,
    get=function(ids,keys)
        local out={}
        for _,k in ipairs(keys) do
            out[k]={}
            for i,id in ipairs(ids) do out[k][i]=units[id] and units[id][k] end
        end
        return out
    end,
    units=function(q)
        if q.type=="hospital" then return {5} end
        if q.category=="citizen" then return near(q,units[3]) and {3} or {} end
        local ids={}
        for _,id in ipairs({1,2,19}) do
            if units[id] and near(q,units[id]) then ids[#ids+1]=id end
        end
        return ids
    end,
    seen=function(q) return near(q,units[4]) and {4} or {} end,
    attack=function(ids,enemy)
        assert(ids[1]==2 and enemy==4)
        attacks=attacks+1
        return "ok"
    end,
    move=function(ids) assert(ids[1]==1) moves=moves+1 return "ok" end,
}
G.all=function() return {g} end
G.over_share=function() return false end
G.note_spots=function() end
G.role=function(_,role) if role=="pool" then return pool end end
G.create=function() return {} end
G.add=function(_,_,ids) assert(#ids==14) raids=raids+1 end
local env=setmetatable({
    M=M,G=G,C={hospital="hospital"},ai=ai,d2=d2,GUARD_RADIUS=12,
    cls=function() return {epoch=2} end,
    U={class_tech=function() return {} end,military=function() return 4 end},
    unit_limit=function() return 50 end,army=function(m) return m end,
},{__index=_G})
local raid,cover=assert(load(block("M.RAID = {","-- New (AI_RESEARCH 8.94)") ..
    block("M.escort = false","function M.step(view, memory)") ..
    "return raid_step, worksite_cover","army","t",env))()

M.triage(view,{}, {})
assert(attacks==1 and moves==0, "an intercept order alone is not cover")
units[2].x=28
assert(cover(units[3],{[1]=true},{[2]=true})==0)
units[2].hp=50
assert(cover(units[3],{[1]=true},{})==0)
units[2].hp=80
G.committed={}
g.post_until=nil
M.triage(view,{}, {})
assert(attacks==2 and moves==1, "nearby healthy intercept permits withdrawal")
local a={}
raid(view,a)
assert(raids==0 and a.raid_wait, "departing troops cannot cover the worker")
units[19]=units[2]
view.time=view.time+5000
raid(view,a)
assert(raids==1 and not a.raid_wait, "release once another defender is present")
units[19]=nil
view.epoch=1
raid(view,{})
assert(raids==2, "leave Stone raids unchanged")
