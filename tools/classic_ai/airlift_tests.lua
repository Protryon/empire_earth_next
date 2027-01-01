-- Formation loading and recall use real arrival reports from the
-- previous decision. An accepted order never counts as a passenger.
package.path = "data/ai/?.lua;" .. package.path
local A = require("classic_lua.airlift")
local N = require("lib.navy")
local now, units, calls
local beach = {x=50,y=30,dx=1,dy=0,rx=61,ry=30}
local home = {x=14,y=30,dx=-1,dy=0}
ai = {
    time=function() return now end,
    me=function() return 1 end,
    unit=function(id) return units[id] end,
    class=function() return {can_board_air=true, transport_size=2} end,
    reach=function(x, _, dest) return x<25 and dest<25 or x>48 and dest>48 end,
    tile=function(x,y)
        if y < 27 then return {explored=false} end
        return {continent=x<25 and 1 or 2,sea=0}
    end,
    load=function(ids, ship)
        calls.load[#calls.load+1] = {ship=ship, ids=table.concat(ids, ",")}
        return "ok"
    end,
    stop=function(ids) calls.stop=table.concat(ids,",") end,
    move=function(ids,x,y)
        calls.move[ids[1]]={x=x,y=y}
        return "ok"
    end,
    unload=function(id,x,y)
        calls.drop[#calls.drop+1] = {id=id,x=x,y=y}
        return "ok"
    end,
}
local function setup()
    units, now = {}, 123000
    calls = {load={},move={},drop={}}
    for _, id in ipairs({1,2,3,80,81}) do
        units[id]={type="test",player=1,x=11,y=30,cargo=0}
    end
    local lift = N.manifest({1,2,3}, {{id=80,cap=4},{id=81,cap=2}}, "air")
    return assert(A.plan(lift, beach, home))
end
local function board()
    local f = setup()
    assert(not A.step(f, "hold"))
    assert(#calls.load==2 and calls.load[1].ship==80 and calls.load[1].ids=="1,2")
    assert(calls.load[2].ship==81 and calls.load[2].ids=="3")
    units[1].inside,units[2].inside,units[3].inside=80,80,81
    units[80].cargo,units[81].cargo=2,1
    now = now+1000
    assert(not A.step(f,"hold") and f.state=="ready" and f.aboard==3)
    assert(#calls.drop==0)
    return f
end

-- Both the transport's ID and the passenger's inside ID change
-- on a helicopter upgrade while loading. Keep this assignment.
local converted = board()
units[90], units[80].id = units[80], 90
units[1].inside, units[2].inside = 90, 90
assert(not A.step(converted, "go") and converted.state == "fly")
assert(#calls.drop == 2 and calls.drop[1].id == 90)
units[90] = nil

-- A clear beach is a separate decision from boarding.
local flight = board()
A.step(flight,"go")
assert(flight.state=="fly" and #calls.drop==2)
for _,d in ipairs(calls.drop) do
    assert(d.x>50 and d.y>=27, "use a known position inland")
end
local a,b=table.unpack(calls.drop)
assert(a.x~=b.x or a.y~=b.y)
units[80].action,units[81].action="unload","unload"
units[1].inside,units[1].x,units[80].cargo=nil,54,1
now=now+4500
assert(not A.step(flight,"go") and calls.move[1].x==61)
now=now+2000
assert(not A.step(flight,"go") and #calls.drop==3 and calls.drop[3].id==81)
units[3].inside,units[3].x,units[81].cargo=nil,55,0
assert(not A.step(flight,"go") and calls.move[81].x==14 and not calls.move[80])
-- Unit 1 landed and moved before the second aircraft was empty.
-- Its current tile has no land path. Unit 2 never reached the island.
units[1].x=43
units[2].inside,units[2].x,units[80].cargo=nil,43,0
local result, ids = A.step(flight,"go")
assert(result=="landed" and table.concat(ids,",")=="1,3" and calls.move[80].x==14)

-- A confirmed arrival that dies before the last transport lands
-- must never be handed back to the land army.
flight=board()
A.step(flight,"go")
units[1].inside,units[1].x,units[80].cargo=nil,54,1
assert(not A.step(flight,"go") and calls.move[1])
units[1]=nil
units[2].inside,units[2].x,units[80].cargo=nil,54,0
units[3].inside,units[3].x,units[81].cargo=nil,55,0
result,ids=A.step(flight,"go")
assert(result=="landed" and table.concat(ids,",")=="2,3")

-- Abort in flight. Reserve the aircraft until everyone is out.
flight=board()
A.step(flight,"go")
now=now+500
assert(not A.step(flight,"recall") and flight.state=="return")
assert(#calls.drop==4 and calls.drop[3].x<14 and calls.drop[4].x<14)
units[80].cargo,units[81].cargo = 0,0
for i=1,3 do units[i].inside=nil end
local status,why=A.step(flight,"go")
assert(status=="aborted" and why=="recalled")

-- A late threat only recalls the passengers still in the air.
flight=board()
A.step(flight,"go")
units[1].inside,units[1].x,units[80].cargo=nil,53,1
assert(not A.step(flight,"recall"))
units[80].cargo,units[81].cargo=0,0
units[2].inside,units[3].inside=nil,nil
status,ids=A.step(flight,"go")
assert(status=="landed" and #ids==1 and ids[1]==1)
assert(calls.move[1].x==61 and not calls.move[2] and not calls.move[3])

flight=setup()
A.step(flight,"go")
now=now+120000
status,why=A.step(flight,"go")
assert(status=="aborted" and why=="loading_timeout" and #calls.load==2 and calls.stop=="1,2,3")
flight=setup()
units[81].player=2
status,why=A.step(flight,"go")
assert(status=="aborted" and why=="aircraft_lost" and #calls.load==0)
flight=setup()
units[2].inside=90
status,why=A.step(flight,"go")
assert(status=="aborted" and why=="wrong_transport" and #calls.load==0)
assert(not A.plan({units={}, ships={}}, beach, home))
print("Air transport checks passed")
