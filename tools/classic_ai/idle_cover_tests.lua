-- A free worker can use a nearby tower without taking a job from a crew.
package.path = (arg[1] and arg[1] .. "/?.lua;" or "") .. "data/ai/?.lua;" .. package.path
local R = require("classic_lua.resource")
local D = require("classic_lua.dispatch")
local view = {guard_class="tower"}
local memory = {town_x=10,town_y=10,dispatch={}}
local w = {id=1,category="citizen",action="idle",x=40,y=30}
local function tower(id,x,y)
    return {id=id,x=x,y=y,hp=50,hp_max=100,range=500,attack=5,built=true}
end
local towers = {tower(1,27,27),tower(2,33,25),tower(3,46,30)}
local ok,tile,route,danger,accepted = true,true,true,nil,1
local moved,touched=0,0
ai = {
    tile=function(x,y) assert(x==31 and y==23); return {continent=tile and 1 or 0} end,
    reach=function(x,y,a,b) assert(x==w.x and y==w.y and a==31 and b==23); return ok end,
    move=function(ids,x,y)
        assert(#ids==1 and ids[1]==1 and x==31 and y==23)
        moved=moved+1
        return "ok",nil,accepted
    end,
}
R.of_type=function(name) assert(name=="tower"); return {1,2,3} end
R.unit=function(id) return towers[id] end
R.danger_at=function(m,x,y) return x==danger end
R.travel_clear=function(m,u,pos,kind,inspect)
    assert(m==memory and u==w and kind=="cover" and inspect and pos.x==31 and pos.y==23)
    return route
end
R.touch=function(id) assert(id==1); touched=touched+1 end
local function wait() return D.cover_idle(view,memory,w) end
assert(wait() and moved==1 and touched==1)
-- An existing guard anywhere on the list takes precedence over a move.
towers[3].x=44
assert(not wait())
towers[3].x=46
w.action="gather"
assert(not wait())
w.action,w.inside="idle",true
assert(not wait())
w.inside,w.x,w.y=false,17,13
assert(not wait())
w.x,w.y=40,30
route=false
assert(not wait())
route,ok=true,false
assert(not wait())
ok,tile=true,false
assert(not wait())
tile,danger=true,31
assert(not wait())
towers[1].built=false
danger=33
assert(not wait())
danger=nil
towers[2].hp=49
assert(not wait())
towers[2].hp,towers[2].built=50,false
assert(not wait())
towers[2].built,towers[2].x=true,20
assert(not wait() and moved==1 and touched==1)
towers[2].x,accepted=33,0
assert(not wait() and moved==2 and touched==1)
print("Idle worker cover respects existing guards, routes and command receipts")
