-- Run from the checkout with prepared pilot directories under arg[1].
local dir = assert(arg[1])
local function file(name, module)
    return dir .. "/" .. name .. "/classic_lua/" .. module .. ".lua"
end
local function block(name, module, first, last, env, result)
    local f = assert(io.open(file(name, module)))
    local src = f:read("*a")
    f:close()
    local i = assert(src:find(first, 1, true))
    src = src:sub(i, assert(src:find(last, i, true)) - 1)
    return assert(load(src .. "\nreturn " .. result, module, "t", setmetatable(env, {__index=_G})))()
end

local units = {
    [10]={x=0,y=0,type="settlement",action="idle",built=true},
    [20]={x=20,y=0,px=2100,py=100,type="settlement",action="idle",built=true},
    [30]={x=25,y=3,amount=100},
}
local R = {
    RES={"wood","gold"}, unit=function(id) return units[id] end, touch=function() end,
    of_type=function() return {10,20} end, add_costs=function() end,
    class_of=function() return {size=2} end,
    gatherers=function() return 8 end,
    d2=function(x,y,a,b) return (x-a)^2 + (y-b)^2 end,
    state=function(m) return m.rm end,
}
local tree = {byId={}}
for _, id in ipairs({1307,1308,4091,4092}) do
    tree.byId[id]={id=id, kind=id<2000 and 9 or 0, epoch=id<2000 and 0 or 3,
                   producers={"settlement"},plain_producer=true,available=true,producible=true,cost={wood=50}}
end
local U = {tree=function() return tree end, count=function() return 2 end, can_afford=function() return true end}
local T = {C={}, b=function() return 100 end, research_frequency_modifier_k=function() return 1000 end}
package.loaded["classic_lua.resource"] = R
package.loaded["classic_lua.units"] = U
package.loaded["classic_lua.tune"] = T
local orders = {}
local refused = true
ai = {
    tech_allowed=function() return true end,
    resources=function(q) return q.kind=="gold" and {30} or {} end,
    research=function(_,id)
        orders[#orders+1] = id
        if refused and id == 1307 then return "cannot_afford" end
        return "ok"
    end,
    random=function(_,n) return n end,
}
local function init(name)
    local mod = dofile(name and file(name, "research") or "data/ai/classic_lua/research.lua")
    local m = {rm={lists={gold={},iron={}}}}
    local rs=mod.state(m)
    rs.enabled,rs.started,rs.epoch,rs.next_time=true,true,3,9000000
    return mod, m, rs, {time=100000,epoch=3,stock={wood=60,gold=0}}
end

do
    local mod,m,rs,v=init("retry")
    rs.ids[1]={1307,1308}
    mod.update(v,m)
    assert(#orders==2 and orders[1]==1307 and orders[2]==1308)
    v.time=v.time+29999
    mod.update(v,m)
    assert(#orders==2 and #rs.ids[1]==1)
    refused=false
    v.time=v.time+1
    mod.update(v,m)
    assert(#orders==3 and orders[3]==1307 and #rs.ids[1]==0)
end

do
    local mod,m,rs,v=init("garrison_only")
    rs.ids[1]={1307}
    rs.candidates={1307,4091}
    mod.update(v,m)
    assert(#orders==3 and #rs.ids[1]==0 and #rs.candidates==1 and rs.candidates[1]==4091)
end

do
    local mod,m,rs,v=init("queued")
    local start=#orders
    local production={producing={[2]=1307},queued={{4091,1308}}}
    ai.get=function() return production end
    rs.ids[1]={1307,1308}
    mod.update(v,m)
    assert(#orders==start and #rs.ids[1]==2)
    production.queued[1][2]=nil
    v.time=v.time+1000
    mod.update(v,m)
    assert(#orders==start+1 and orders[#orders]==1308)
    production.producing[2]=nil
    v.time=v.time+1000
    mod.update(v,m)
    assert(#orders==start+2 and orders[#orders]==1307 and #rs.ids[1]==0)
end

do
    local mod,m,rs,v=init("paid")
    rs.next_time,rs.candidates=0,{4091}
    mod.update(v,m)
    assert(rs.ids[4][1]==4091, "zero stock of a free ingredient should not block research")
end

do
    local mod,m,rs,v=init()
    local allowed=false
    local start=#orders
    ai.tech_allowed=function(id) assert(id==1307) return allowed end
    rs.ids[1]={1307,4091}
    mod.update(v,m)
    assert(#orders==start+1 and orders[#orders]==4091 and rs.ids[1][1]==1307)
    allowed=true
    v.time=v.time+1000
    mod.update(v,m)
    assert(#orders==start+2 and orders[#orders]==1307 and #rs.ids[1]==0)
    for epoch=0,1 do
        v.epoch,rs.epoch=epoch,epoch
        rs.ids[1]={1307}
        allowed=false
        local before=#orders
        v.time=v.time+1000
        mod.update(v,m)
        assert(#orders==before and rs.ids[1][1]==1307)
        allowed=true
        v.time=v.time+1000
        mod.update(v,m)
        assert(#orders==before+1 and orders[#orders]==1307 and #rs.ids[1]==0)
    end
    ai.tech_allowed=function() return true end
end

do
    local mod,m,rs,v=init("metals")
    rs.next_time,rs.candidates=0,{4091,4092}
    m.rm.lists.iron={1,2,3,4,5,6,7,8}
    mod.update(v,m)
    assert(rs.ids[4][1]==4092 and #rs.candidates==1 and rs.candidates[1]==4091)
end

do
    local mod,m,rs,v=init("fast_metals")
    rs.candidates={4091,4092}
    m.rm.lists.gold={1,2,3,4,5,6,7}
    mod.update(v,m)
    assert(rs.next_mining==130000 and #rs.ids[4]==0)
    m.rm.lists.gold[8]=8
    v.time=129999
    mod.update(v,m)
    assert(#rs.ids[4]==0)
    v.time=130000
    mod.update(v,m)
    assert(rs.ids[4][1]==4091 and rs.next_mining==430000 and rs.next_time==9000000)
end

for _, name in ipairs({"metal_budget","metal_surplus"}) do
    local mod,m,rs,v=init(name)
    rs.enabled,rs.candidates=false,{4091}
    m.rm.lists.gold={1,2,3,4,5,6,7,8}
    v.stock.food=300
    mod.update(v,m)
    if name=="metal_surplus" then
        assert(#rs.ids[4]==0)
        v.time,v.stock.wood=130000,150
        mod.update(v,m)
    end
    assert(rs.ids[4][1]==4091 and rs.next_time==9000000)
end

do
    local mod,m,rs,v=init("metal_hold")
    local start=#orders
    rs.enabled,rs.candidates=false,{4091}
    m.rm.lists.gold={1,2,3,4,5,6,7,8}
    v.stock.food,v.stock.wood=300,150
    mod.update(v,m)
    assert(rs.ids[4][1]==4091 and rs.mining_request[4091])
    -- The building manager spent part of the surplus during the previous step.
    v.time,v.stock.wood=101000,149
    rs.ids[4][2]=4092
    mod.update(v,m)
    assert(#orders==start+1 and orders[#orders]==4092 and rs.ids[4][1]==4091)
    v.time,v.stock.wood=102000,150
    mod.update(v,m)
    assert(#orders==start+2 and orders[#orders]==4091 and not rs.mining_request[4091])
end

do
    local site=block("mine","civ","local function mine_site","local function choose_garrison",{R=R},"mine_site")
    assert(site({epoch=1},{10,20},10)==10)
    assert(site({epoch=2},{10,20},10)==20, "count the bonus boundary at squared distance 20")
    units[30].x=26
    assert(site({epoch=2},{10,20},10)==10)
    units[30].px,units[30].py=2500,300
    assert(site({epoch=2},{10,20},10)==20)
    units[30].px=2501
    assert(site({epoch=2},{10,20},10)==10)
    units[30].px,units[30].amount=2500,0
    assert(site({epoch=2},{10,20},10)==10)
end

do
    local site=block("safe_mine","civ","local function mine_site","local function choose_garrison",{R=R},"mine_site")
    units[30].amount=100
    R.danger_at=function(m,x,y) assert(x==21 and y==1) return m.exposed end
    R.enemy_near=function() return false end
    assert(site({epoch=2},{exposed=true},{10,20},10)==10)
    assert(site({epoch=2},{exposed=false},{10,20},10)==20)
    R.enemy_near=function() return true end
    assert(site({epoch=2},{exposed=false},{10,20},10)==10)
end

do
    local bought={}
    ai.units=function() return {8} end
    ai.improve_cost=function(_,key) if key==1 or key==9 or key==11 then return {} end end
    ai.improve=function(_,key) bought[#bought+1]=key return "ok" end
    local army={of_type=function() return {1,2,3,4} end}
    local improve=block("stats","army","local function give_improvements","local function create_group",
                         {R=army,shuffle=function() end},"give_improvements")
    local m={cp={improve_enabled=true}, t={difficulty=2,behavior={num_improved_unit_types=1,num_improved_attributes=2}}}
    improve({epoch=2},m,{slots={"bow"},held={}})
    assert(table.concat(bought,",")=="11,1,1")
    bought={}
    improve({epoch=1},m,{slots={"bow"},held={}})
    assert(table.concat(bought,",")=="1,9,9")
end
