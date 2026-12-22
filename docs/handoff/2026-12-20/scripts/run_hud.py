"""posix_game random-game, then (in place of the box selection exercise): the capitol picked, captures; two Citizen
clicks and captures in a row (the queued count); units box-selected, captures; the first attribute icon (an upgrade)
clicked, captures."""
import os, re, sys, time, pathlib
ROOT = pathlib.Path(os.environ.get('EE_ROOT', '.')).resolve()   # the checkout (run from its root)
sys.path.insert(0, str(ROOT / 'tools' / 'harness'))
import fixture_driver, fixture_game, posix_game

GAME = posix_game.GAME


def shot(g, name):
    g.capture(name)
    try:
        fixture_driver.frame(g, name + '-frame')
    except Exception as e:
        g.note(f'FRAME {name} failed: {e}')


def hud(g, form):
    w, h = g.state().get('window') or (1024, 768)
    g.note(f'window {w}x{h}')
    seq = g.command(f'pickselect {form} {fixture_game.ICED_CAPITOL_TYPE} 0')
    g.wait(lambda s: s['command'] >= seq, 'pickselect', 30)
    end = time.monotonic() + 30
    while not re.search(r'^TEST UI pickselect (\S+)', g.game_output(), re.M) and time.monotonic() < end:
        time.sleep(0.3)
    time.sleep(2)
    shot(g, 'capitol')
    for i in range(2):
        fixture_game.lclick(g, form, fixture_game.ICED_CITIZEN_BUTTON[0] * w, fixture_game.ICED_CITIZEN_BUTTON[1] * h,
                            'the Citizen button', 0.5)
    for i in range(6):
        shot(g, f'queue{i}')
        time.sleep(0.7)
    r = fixture_driver.box_select(g, form)
    time.sleep(2)
    shot(g, 'units')
    st = fixture_driver.box_state(g.raw())
    g.note(f'selection {st["selection"]} kinds {st["kinds"]}')
    fixture_game.lclick(g, form, 30 / 1023 * w, 548 / 639 * h, 'the first attribute icon', 2.0)
    shot(g, 'upgrade')
    return r


fixture_driver.box_select_orig = fixture_driver.box_select
_orig = fixture_driver.box_select
fixture_driver.box_select = lambda g, form: hud(g, form) if not getattr(g, '_in', False) else _orig(g, form)


def box_select(g, form):
    g._in = True
    try:
        return _orig(g, form)
    finally:
        g._in = False


def hud_entry(g, form):
    return hud(g, form)


fixture_driver.box_select = hud_entry
fixture_driver_box = box_select
# hud() calls fixture_driver.box_select: point it at the original during hud()
_hud = hud


def hud(g, form):  # noqa: F811
    fixture_driver.box_select = _orig
    try:
        return _hud(g, form)
    finally:
        fixture_driver.box_select = hud_entry


posix_game.main()
