-- Exercise the real boarding and return controller with one hull.
package.path = "data/ai/?.lua;" .. package.path
local F = require("classic_lua.ferry")
local R = require("classic_lua.resource")
local D = require("classic_lua.dispatch")
local N = require("lib.navy")

local now, moves, loads, stops, cargo, units, m, L
ai = {
    me=function() return 1 end,
    time=function() return now end,
    unit=function(id) return units[id] end,
    get=function(ids, keys)
        local t={}
        for _, k in ipairs(keys) do
            t[k]={}
            for i,id in ipairs(ids) do t[k][i]=units[id][k] end
        end
        return t
    end,
    move=function(ids,x,y,opts)
        assert(opts.forced)
        moves[#moves+1]=table.concat(ids,",").."@"..x..","..y
        return "ok"
    end,
    load=function(ids,ship)
        assert(ship==9)
        loads=loads+1
        return "ok"
    end,
    stop=function(ids) stops[#stops+1]=table.concat(ids,",") end,
    area=function(x) if x<=10 then return {category=1,id=7} end end,
    tile=function(x) return {continent=x<=10 and 1 or 0,sea=1,terrain=x<=10 and 0 or 1} end,
    route=function() return nil end,
    unload=function(id,x) assert(id==9 and x<=10) cargo=cargo+1 end,
}
local function start()
    now,moves,loads,stops,cargo=500000,{},0,{},0
    units={
        [9]={id=9,x=28,y=10,player=1,cargo=0,action="load"},
        [1]={id=1,x=8,y=10,player=1,action="load"},
        [2]={id=2,x=2,y=10,player=1,action="load"},
        [3]={id=3,x=3,y=9,player=1,action="load"},
    }
    L={state="board",state_t=now,ships={9},soldiers={1,2,3},aboard=0,sea=1,
        board_x=10,board_y=10,board_wx=11,board_wy=10,site_x=51,site_y=10,water_x=50,water_y=10}
    m={ferry={trip={L=L,far=55,busy={[1]=true,[2]=true,[3]=true}}}}
end
local function step(elapsed)
    now=500000+elapsed
    local view={time=now}
    R.begin_step(view)
    F.step(view,m)
end
local function board(i)
    units[i].inside,units[i].action=9,"inside"
    units[9].cargo=units[9].cargo+1
end

-- Let ship and workers close separately, then resume loading.
start()
step(1000)
assert(loads==1)
step(30000)
assert(moves[2]=="9@11,10" and moves[3]=="2,3@10,10")
step(31000)
assert(#moves==3 and loads==1 and not D.can_join(2,"repair",71))
units[9].x=12
step(32000)
assert(loads==2 and #moves==4)
step(63000)
assert(loads==3)
-- The final boarding decision does not renew load orders. An
-- emergency order that superseded loading survives the timeout.
units[3].action="move"
step(180000)
assert(not m.ferry.trip and not m.ferry.returning and loads==3)
assert(#stops==1 and stops[1]=="1,2")

-- A new passenger restarts the wait. Only the two walkers are
-- eligible for the next move. Resume even if the ship is stuck.
start()
step(1000)
board(3)
step(29000)
step(31000)
assert(loads==2)
step(60000)
assert(moves[#moves]=="2@10,10" and loads==2)
step(79000)
assert(loads==3)
units[9].x=11
step(180000)
assert(loads==3 and #stops==1 and stops[1]=="1,2")
assert(not m.ferry.trip and #m.ferry.returning==1)
assert(#L.soldiers==1 and L.soldiers[1]==3 and L.site_x==10)
step(181000)
assert(L.state=="unload" and not D.can_join(3,"build"))
assert(D.can_join(1,"build") and D.can_join(2,"repair",71))
step(182000)
assert(cargo==1)
units[9].cargo=0
units[3].inside,units[3].x=nil,10
step(184000)
assert(#m.ferry.returning==0 and not m.ferry.trip)

-- A viable partial load continues to the mine without waiting
-- for the one worker left behind.
start()
board(1)
board(2)
step(180000)
assert(L.state=="sail" and #L.soldiers==2 and stops[1]=="3")
assert(F.busy(m,1) and not F.busy(m,3) and not m.ferry.returning)

-- A captured ship has no orders. Never move a captured passenger.
start()
units[9].player,units[1].player=2,2
step(37000)
assert(not m.ferry.trip and not m.ferry.returning and #moves==0 and #stops==1 and stops[1]=="2,3")

-- If the home beach stays blocked, try another shore while the
-- other ships remain available. A lost hull ends recovery.
start()
board(2)
step(180000)
local tries=0
N.divert=function(plan,accept)
    assert(plan==L and plan.tx==10 and not accept(10,10) and accept(10,22))
    tries=tries+1
end
step(550000)
assert(tries==1 and #m.ferry.returning==1 and not m.ferry.trip)
units[9]=nil
step(552000)
assert(#m.ferry.returning==0)
print("ferry recovery tests passed")
