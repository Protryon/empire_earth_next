-- Check both ways of keeping a partial force out of an ordinary land attack.
package.path = "data/ai/?.lua;" .. package.path
local E = require("lib.era")
local A = dofile(assert(arg[1]))
local pool = arg[2] == "pool"
local v, m, g, sent, classes, log
local say = print
print = function(s) log[#log+1] = s end
ai = {
    get=function(ids, names)
        assert(ids==g.units and names[1]=="type")
        return {type=classes}
    end,
    time=function() return v.time end,
    release=function(ids) assert(ids==g.units) sent=sent+1 end,
    class=function(name) return {ai_kind=({ram=20, artillery=16})[name] or 3} end,
}
local function setup()
    g = {id=2, task="defend", mission=2, role="army", deadline=700000, units={13,14}, state="arrived"}
    v = {era=E.bronze,time=700000,town_x=52,town_y=39}
    m = {t={personality={demand_split=true}}, army={groups={[2]=g}}}
    sent, classes, log = 0, {"inf", "inf"}, {}
end
for _, change in ipairs({
    function() v.era=E.stone end,
    function() v.era=E.industrial+1 end,
    function() g.deadline=v.time+1 end,
    function() g.deadline=nil end,
    function() v.town_x=-1 end,
    function() g.mission=1 end,
    function() g.sea=true end,
    function() g.air=true end,
    function() g.goto_x=0 end,
    function() g.wonder_id=91 end,
    function() m.t.deathmatch=true end,
    function() m.t.planets=true end,
    function() m.t.island=true end,
    function() m.t.personality.demand_split=false end,
    function() classes[1]="gun_siege04_catapult" end,
    function() classes[2]="ram" end,
    function() classes[2]="artillery" end,
}) do
    setup()
    change()
    assert(not A.keep_guard(v,m,g,2))
    assert(sent==0 and #log==0 and m.army.groups[2]==g)
end
setup()
assert(not A.keep_guard(v,m,g,12) and #log==0 and sent==0)
for _, era in ipairs({E.copper,E.bronze,E.industrial}) do
    setup()
    v.era=era
    assert(A.keep_guard(v,m,g,2))
    assert(#log==2 and log[1]=="classic_lua army.reserve id=2 first=1 ready=2 units=13,14")
    if pool then
        assert(sent==1 and not m.army.groups[2])
    else
        assert(sent==0 and g.mission==1 and g.task=="defend" and m.army.groups[2]==g)
        assert(g.x==52 and g.y==39 and g.radius>0 and g.task_check==760000)
    end
end
say("Deadline checks passed")
