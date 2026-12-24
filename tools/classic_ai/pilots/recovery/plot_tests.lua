-- Exercise the same field manager used by the exact-site and neighboring-plot trials.
package.path = "data/ai/?.lua;" .. package.path
local era = require("lib.era")
local near = arg[2] == "near"
local allowed, code = true, "ok"
local farm = {id=20,type="farm",x=70,y=80,built=false}
local plots = {[20]=farm}
package.loaded["classic_lua.tune"] = {C={farm="farm",robotic_farm="auto"}}
package.loaded["classic_lua.units"] = {hire_for_jobs=function() return allowed end}
ai = {
    repair=function(ids, target)
        assert(#ids == 1 and (ids[1] == 1 or ids[1] == 2) and target)
        return code
    end,
    gather=function() return code end,
    gatherers=function() return {} end,
    unit=function(id) return plots[id] end
}
local R = dofile(assert(arg[1]))
local w, v = {id=1}, {time=1000,era=era.copper}
local function reset()
    R.begin_step(v)
    local m = {}
    R.assign_plot(v,m,w,farm)
    return m
end
local function lost(m, killer, at)
    R.plot_loss(m.rm,1,killer,at)
    assert(not m.rm.to_plot[1])
    R.begin_step({time=at})
    return R.plot_wait(m,farm)
end
assert(not R.plot_wait({},farm))
v.era = era.stone
assert(not reset().rm.to_plot)
v.era = era.copper
allowed = false
assert(not reset().rm.to_plot)
allowed = true
code = "failed"
assert(not reset().rm.to_plot)
code = "ok"
assert(not lost(reset(),nil,1001))
assert(not lost(reset(),9,121001))
local m = reset()
farm.built = true
assert(not lost(m,9,2000))
farm.built = false
m = reset()
plots[20] = nil
assert(not lost(m,9,2000))
plots[20] = farm
m = reset()
local tower = {id=22,type="tower",x=70,y=80}
R.assign_plot(v,m,w,tower)
assert(not lost(m,9,2000))
m = reset()
assert(R.send_to_gather(m,1,{id=32,kind="food"}))
assert(not lost(m,9,2000))
m = reset()
code = "failed"
R.assign_plot(v,m,w,tower)
assert(not R.send_to_gather(m,1,{id=32,kind="food"}))
code = "ok"
if arg[2] == "confirmed" or arg[2] == "retry" then
    local replacement = arg[2] == "retry"
    local function twice(x, y, delay, target, travel)
        v.time = 1000
        local fresh = reset()
        assert(not lost(fresh, 9, 2000))
        local site = target or {id=21, type="auto", x=x, y=y, built=false}
        plots[site.id] = site
        v.time = 2000 + delay
        R.begin_step(v)
        R.assign_plot(v, fresh, {id=2}, site)
        v.time = v.time + (travel or 0)
        R.begin_step(v)
        R.plot_loss(fresh.rm, 2, 9, v.time)
        return R.plot_wait(fresh, site), fresh
    end
    local waiting, same = twice(0, 0, 1, farm)
    assert(waiting and #same.rm.plot_rest == 1)
    assert(twice(74, 84, 119999))
    assert(twice(74, 84, 0) == not replacement)
    assert(twice(74, 84, 119999, nil, 30) == replacement)
    assert(not twice(75, 83, 1))
    assert(not twice(74, 84, 120000))
    local pending, both = twice(74, 84, 10000)
    assert(pending and #both.rm.plot_rest == 2)
    assert(R.plot_wait(both, farm))
    assert(not R.plot_wait(both, tower))
    R.begin_step({time=132000})
    assert(not R.plot_wait(both, farm))
    -- Both workers had orders before the first casualty.
    v.time = 1000
    local party = reset()
    v.time = 1500
    R.begin_step(v)
    R.assign_plot(v, party, {id=2}, farm)
    assert(not lost(party, 9, 2000))
    R.begin_step({time=3000})
    R.plot_loss(party.rm, 2, 9, 3000)
    assert(R.plot_wait(party, farm) == not replacement)
    print("Checked two nearby builder losses", arg[2])
    return
end
assert(lost(m,9,121000))
assert(R.plot_wait(m,{id=21,type="auto",x=74,y=84}) == near)
assert(not R.plot_wait(m,{id=23,type="farm",x=75,y=83}))
assert(not R.plot_wait(m,tower))
R.begin_step({time=240999})
assert(R.plot_wait(m,farm))
R.begin_step({time=241000})
assert(not R.plot_wait(m,farm))
-- A later confirmed loss refreshes the deadline without duplicating the site.
v.time = 241001
R.begin_step(v)
R.assign_plot(v,m,w,farm)
assert(lost(m,9,241002))
assert(#m.rm.plot_rest == 1)
print("Checked plot pauses",arg[2])
