-- A group of transports can fill the entire beach before the last
-- ships arrive. Preserve the safe route until all ships are nearby.
package.path = "data/ai/?.lua;" .. package.path
local N = require("lib.navy")
local now, orders, units
ai = {
    me=function() return 1 end,
    time=function() return now end,
    unit=function(id) return units[id] end,
    move=function(ids) orders=orders+1 return "ok" end,
    route=function() return nil end,
    load=function() return "ok" end,
    get=function(ids)
        local result={x={}, y={}, cargo={}}
        for i, id in ipairs(ids) do
            result.x[i],result.y[i],result.cargo[i]=units[id].x,0,units[id].cargo
        end
        return result
    end,
}
local function convoy(size)
    now, orders, units = 100000, 0, {}
    local plan = {state="sail", state_t=now, ships={}, soldiers={}, water_x=40, water_y=0, board_wx=0, board_wy=0}
    for i=1, size do
        plan.ships[i]=i
        units[i]={cargo=0,x=34,player=1}
    end
    for i=1, 10 do
        plan.soldiers[i]=i+10
        units[i+10]={x=0,player=1}
    end
    return plan
end

local p = convoy(4)
units[4].x, units[3].x = 24, 25
N.landing_step(p)
assert(p.state=="sail", "one ship still needs the safe route")
units[4].x,units[2].x=25,32
N.landing_step(p)
assert(p.state=="sail", "fewer than half can approach")
units[2].x=34
N.landing_step(p)
assert(p.state=="unload")
p=convoy(3)
units[1].x=30
N.landing_step(p)
assert(p.state=="sail")
now=now+180000
N.landing_step(p)
assert(p.state=="unload", "keep the final timeout")

for _, size in ipairs({2, 4}) do
    p=convoy(size)
    p.state="board"
    units[1].cargo=9
    N.landing_step(p)
    now=now+12000
    N.landing_step(p)
    assert(orders==(size==4 and 2 or 1))
    now=p.state_t+60000
    N.landing_step(p)
    assert(p.state==(size==4 and "board" or "sail"))
    if size==4 then
        units[1].cargo=10
        N.landing_step(p)
        assert(p.state=="sail")
    end
end
print("Convoy departure and approach checks passed")
