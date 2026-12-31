# Staffing a mine under a friendly tower

The warning that closes a mine to new workers can come from a
distant enemy in the same region. At home that can leave a mine
empty while its tower has no one to shoot. This is separate from
[bringing spare workers to a drop-off](CLASSIC_MINE_CREWS.md).

## Decision

From Copper through Industrial, allow a regional warning to yield
to a local check at an **active gold or iron mine**. Keep the
exception within 18 tiles of town in the regular land strategy
that hires for specific jobs. Require a completed armed tower
whose actual range covers the mine. Keep it closed after a
recent strike or a known hostile tower loss. Reject an armed
contact within ten tiles or within its estimated range plus two,
whichever is farther. Use the same contact reports as dispatch.

Apply the decision to resource demand, job openings and the target
search. Check the walk from the individual worker as before.
`metal.resume` logs the worker, patch and covering tower on an
accepted order. It does not claim the worker arrived. The
[dispatch tests](../../tools/classic_ai/dispatch_tests.lua) cover
the boundaries and a safe mine with a dangerous approach.

## Fresh comparison

Freeze `17fbd6a950` against `a171b22889` for 61501–61524. Start
both players in Prehistoric with ordinary Classic permissions.
Alternate Low on odd seeds and High on even seeds. Play the
previous policy against itself and replace one seat at a time.
Stop at defeat or minute 300. Publish interrupted maps separately.
Use the last common sample per seat, then average the two seat
changes per map. Keep mean and median, signs, wins and unfinished
games. Count paid metal, wood left in stock, surviving workers,
army size, citizen deaths by job, raw and income-adjusted
military exchange. Follow the workers in the order log through
their first deliveries and deaths.

The main question is whether more metal reaches the bank in
ordinary games without a recurring loss of home workers.
Compare miner deaths separately even if total worker losses fall.
