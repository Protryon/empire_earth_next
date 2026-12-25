-- Lua 5.4, from the repository root. Real contacts come through the
-- same fogged read APIs as Classic. Deployment APIs are unavailable.
package.path = "tools/classic_ai/battles/?.lua;data/ai/?.lua;" .. package.path
local W = require("wings")
local R = require("classic_lua.resource")
local known, view, orders, visible, m, blocked, refused
ai = {
    class=function(name)
        local families = {horse=15, lance=41, sword=13, pike=40, gun=31, ram=30}
        local kinds = {horse=4, lance=6, sword=4, pike=6, gun=20, ram=20}
        return {family=families[name],ai_kind=kinds[name]}
    end,
    unit=function(id)
        local u = known[id]
        if u and u.enemy then
            local seen = false
            for _, v in ipairs(visible) do if id == v then seen = true end end
            assert(seen, "asked for a hidden unit")
        end
        return u
    end,
    seen=function(q)
        assert(q.enemy and q.armed and q.near[1]==30 and q.near[2]==30)
        return visible
    end,
    reach=function(x,y,a,b) return not blocked or b==30 end,
    can_hurt=function() return true end,
    move=function(ids,x,y,options)
        assert(options.forced and #ids==1)
        if refused then return "failed" end
        orders[ids[1]]={x=x,y=y}
        return "ok"
    end,
    attack=function(ids,id)
        assert(#ids==1 and known[id].type=="gun")
        orders[ids[1]]={victim=id}
        return "ok"
    end
}
local function reset()
    m = {hx=30,hy=30,ids={1,2,3,4}}
    known = {
        {id=1,type="horse",x=30,y=33,speed=80},
        {id=2,type="lance",x=30,y=32,speed=80},
        {id=3,type="sword",x=30,y=24,speed=60},
        {id=4,type="horse",x=30,y=35,speed=80,inside=10},
        {id=5,type="gun",x=40,y=30,range=700,enemy=true},
        {id=6,type="ram",x=39,y=30,range=50,enemy=true},
        {id=7,type="sword",x=38,y=30,range=50,enemy=true},
        {id=8,type="pike",x=38,y=31,range=50,enemy=true},
        {id=9,type="gun",x=41,y=30,range=700,enemy=true}
    }
    blocked,refused = false,false
end
local function step(policy,time,seen)
    view, visible, orders = {time=time}, seen, {}
    R.begin_step(view)
    local busy = {}
    W.step(view,m,policy,busy)
    return busy
end

reset()
assert(not next(step("focus",0,{6,7,8})))
assert(not m.wing, "short-range rams should not launch a gun strike")
local busy = step("focus",1000,{5,6,7,8})
assert(busy[1] and busy[2] and not busy[3] and not busy[4])
assert(orders[1].victim==5 and orders[2].victim==5)
known[1].action,known[1].target = "attack",5
assert(step("focus",2000,{5})[1] and not orders[1], "unnecessary repeat command")
step("focus",3000,{9})
assert(orders[1].victim==9, "target another visible gun")
assert(not next(step("focus",4000,{})) and not next(orders))

for _, policy in ipairs({"flank","pincer"}) do
    reset()
    step(policy,0,{5})
    assert(orders[1].x==40 and orders[1].y~=30)
    assert(step(policy,1000,{5})[1] and not orders[1])
    known[2].x,known[2].y=40,31
    step(policy,2000,{5})
    assert(orders[2].victim==5 and not orders[1])
    step(policy,15000,{5})
    assert(orders[1].victim==5, "stalled detour must expire")
end

for _, policy in ipairs({"split","wing","both","reserve"}) do
    reset()
    assert(not next(step(policy,0,{7,8})))
    assert(step(policy,1000,{6,7,8})[1])
    if policy=="both" then
        assert(orders[1].y>30 and orders[2].y<30)
    elseif policy=="reserve" then
        assert(orders[1].x<30 and orders[1].y==30)
    else
        assert(orders[1].y>30 and orders[2].y>30)
    end
    assert(step(policy,15000,{7})[2] and not next(orders))
    known[1]=nil
    assert(not step(policy,16000,{5})[1] and orders[2].victim==5)
end
reset()
step("wing",0,{6,7,8})
assert(not next(step("wing",21000,{})), "return an unused reserve to its group")

reset()
blocked = true
step("flank",0,{5})
assert(orders[1].victim==5 and orders[2].victim==5, "unreachable detour")
reset()
refused = true
step("flank",0,{5})
assert(orders[1].victim==5 and orders[2].victim==5, "rejected move")
print("Mounted response checks passed")
