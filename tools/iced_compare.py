"""Side by side: the toolkit's screens against their iced versions (docs/progress/iced-migration-plan.md, "Playbook").

  python -I tools/iced_compare.py --switch ui_iced.main_menu [--switch ...] [--exercise tour] [--data TREE]
  python -I tools/iced_compare.py --a EVIDENCE_DIR --b EVIDENCE_DIR        # two runs already made

Runs the fixture driver's exercise twice through a harness slot (tools/harness/slot.py): A with the switches off
(the toolkit draws), B with them on (iced draws), extra fixture_game.py options after `--`. Then, for every
milestone capture (`<name>.bmp`) the two runs share, writes `<name>.png` into the output folder: A | B | the
difference (black where equal, brighter where they differ), and `report.md` / `report.json`: each milestone's
share of differing pixels (any channel off by more than --tolerance), its limit (--max-diff or per-milestone
override with a reason), gameplay state match (PT and selection), PASS/FAIL verdict, and the box around differing
pixels.

Exits non-zero when any milestone exceeds its allowed threshold or any gameplay milestone has mismatched state
(PT or selection) between A and B. Pure Python: no image library.
"""

import argparse
import json
import math
import os
import pathlib
import re
import shutil
import struct
import subprocess
import sys
import time
import zlib

ROOT = pathlib.Path(__file__).resolve().parent.parent
GAME_FORM = 11

# All 29 ui_iced config switches (crates/ee_game/src/app/settings.rs).
ALL_ICED_SWITCHES = (
    'ui_iced.main_menu',
    'ui_iced.single_player',
    'ui_iced.settings',
    'ui_iced.random_map',
    'ui_iced.campaign',
    'ui_iced.load_save',
    'ui_iced.scenario_picker',
    'ui_iced.pause_menu',
    'ui_iced.chat_log',
    'ui_iced.post_game',
    'ui_iced.civ_builder',
    'ui_iced.hud',
    'ui_iced.save_game',
    'ui_iced.game_tools',
    'ui_iced.scenario_intro',
    'ui_iced.diplomacy',
    'ui_iced.scenario_editor',
    'ui_iced.custom_campaign',
    'ui_iced.campaign_scenario',
    'ui_iced.civ_choice',
    'ui_iced.chat_input',
    'ui_iced.splash',
    'ui_iced.editor_subscreens',
    'ui_iced.campaign_editor',
    'ui_iced.editor_triggers',
    'ui_iced.lan_lobby',
    'ui_iced.won_internet',
    'ui_iced.won_dialogs',
    'ui_iced.won_staging',
)

# Built-in per-milestone overrides: {milestone_name: {"max_diff": float_percent, "reason": str}}.
# Empty by default so --max-diff (2.0%) is enforced on every milestone unless explicitly overridden with a reason.
DEFAULT_OVERRIDES = {}


def read_bmp(path):
    """(width, height, rows of RGB bytes, top first) of a 24- or 32-bit BMP (the fixture's frames)."""
    d = path.read_bytes()
    off = struct.unpack('<I', d[10:14])[0]
    w, h = struct.unpack('<ii', d[18:26])
    bpp = struct.unpack('<H', d[28:30])[0]
    if bpp not in (24, 32):
        raise ValueError(f'{path}: {bpp}-bit BMP')
    bp = bpp // 8
    stride = (w * bp + 3) & ~3
    rows = []
    for y in range(abs(h)):
        src = (abs(h) - 1 - y) if h > 0 else y
        r = d[off + src * stride: off + src * stride + w * bp]
        row = bytearray(w * 3)
        row[0::3] = r[2::bp]
        row[1::3] = r[1::bp]
        row[2::3] = r[0::bp]
        rows.append(bytes(row))
    return w, abs(h), rows


def write_png(path, w, h, rows):
    def chunk(t, b):
        return struct.pack('>I', len(b)) + t + b + struct.pack('>I', zlib.crc32(t + b))
    raw = b''.join(b'\x00' + r for r in rows)
    path.write_bytes(b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', struct.pack('>IIBBBBB', w, h, 8, 2, 0, 0, 0))
                     + chunk(b'IDAT', zlib.compress(raw, 6)) + chunk(b'IEND', b''))


def compare(a, b, tolerance):
    """The side-by-side rows and the difference's statistics of two captures (B padded or cut to A's size)."""
    wa, ha, ra = a
    wb, hb, rb = b
    w, h = wa, ha
    gap = bytes([40, 40, 40]) * 8
    rows, differ, box = [], 0, None
    for y in range(h):
        row_a = ra[y]
        row_b = (rb[y] if y < hb else b'')[:w * 3].ljust(w * 3, b'\x00')
        diff = bytearray(w * 3)
        for x in range(w):
            i = x * 3
            d = max(abs(row_a[i] - row_b[i]), abs(row_a[i + 1] - row_b[i + 1]), abs(row_a[i + 2] - row_b[i + 2]))
            if d > tolerance:
                differ += 1
                v = min(255, 64 + d * 4)
                diff[i] = v
                diff[i + 1] = v // 3
                diff[i + 2] = v // 3
                box = (x, y, x, y) if box is None else (min(box[0], x), min(box[1], y), max(box[2], x), max(box[3], y))
        rows.append(row_a + gap + row_b + gap + bytes(diff))
    share = differ / (w * h)
    return rows, w * 3 + 16, h, dict(share=share, diff_pct=round(share * 100.0, 4), pixels=differ, box=box,
                                     size_a=[wa, ha], size_b=[wb, hb])


def text_breakdown(a, b, tolerance, grad_threshold=24):
    """Diagnostic breakdown of differing pixels into thin-stroke/edge (text/1px AA) vs solid-block/flat (non-text chrome).

    Purely diagnostic: does NOT affect the strict gate PASS/FAIL verdict.
    - solid_block: differing pixels whose full 3x3 neighborhood also differs (contiguous >=3x3 diff interior).
    - thin_stroke: remaining differing pixels (1-2px glyph fringes and 1px border AA).
    - high_grad: differing pixels where local 4-neighbor max channel gradient in A or B >= grad_threshold.
    - flat_region: differing pixels on flat (low-gradient) areas.
    """
    wa, ha, ra = a
    wb, hb, rb = b
    w, h = wa, ha
    mask = bytearray(w * h)
    diff_coords = []
    padded_b = []
    for y in range(h):
        row_a = ra[y]
        row_b = (rb[y] if y < hb else b'')[:w * 3].ljust(w * 3, b'\x00')
        padded_b.append(row_b)
        base = y * w
        for x in range(w):
            i = x * 3
            d = max(abs(row_a[i] - row_b[i]), abs(row_a[i + 1] - row_b[i + 1]), abs(row_a[i + 2] - row_b[i + 2]))
            if d > tolerance:
                mask[base + x] = 1
                diff_coords.append((x, y))

    total = len(diff_coords)
    solid = 0
    high_grad = 0
    for x, y in diff_coords:
        if 0 < x < w - 1 and 0 < y < h - 1:
            up = (y - 1) * w + x
            mid = y * w + x
            dn = (y + 1) * w + x
            if (mask[up - 1] and mask[up] and mask[up + 1]
                    and mask[mid - 1] and mask[mid + 1]
                    and mask[dn - 1] and mask[dn] and mask[dn + 1]):
                solid += 1

        is_edge = False
        i = x * 3
        for rows in (ra, padded_b):
            row = rows[y]
            r0, g0, b0 = row[i], row[i + 1], row[i + 2]
            if x > 0:
                j = i - 3
                if max(abs(row[j] - r0), abs(row[j + 1] - g0), abs(row[j + 2] - b0)) >= grad_threshold:
                    is_edge = True
                    break
            if x + 1 < w:
                j = i + 3
                if max(abs(row[j] - r0), abs(row[j + 1] - g0), abs(row[j + 2] - b0)) >= grad_threshold:
                    is_edge = True
                    break
            if y > 0:
                prow = rows[y - 1]
                if max(abs(prow[i] - r0), abs(prow[i + 1] - g0), abs(prow[i + 2] - b0)) >= grad_threshold:
                    is_edge = True
                    break
            if y + 1 < h:
                nrow = rows[y + 1]
                if max(abs(nrow[i] - r0), abs(nrow[i + 1] - g0), abs(nrow[i + 2] - b0)) >= grad_threshold:
                    is_edge = True
                    break
        if is_edge:
            high_grad += 1

    thin = total - solid
    flat = total - high_grad
    denom = float(w * h) if (w * h) else 1.0
    return dict(
        total_pixels=total,
        thin_pixels=thin,
        solid_pixels=solid,
        high_grad_pixels=high_grad,
        flat_pixels=flat,
        total_pct=round(total * 100.0 / denom, 4),
        thin_stroke_pct=round(thin * 100.0 / denom, 4),
        solid_block_pct=round(solid * 100.0 / denom, 4),
        high_grad_pct=round(high_grad * 100.0 / denom, 4),
        flat_region_pct=round(flat * 100.0 / denom, 4),
    )


def _parse_ids(count_str, ids_str):
    if ids_str == '-':
        return []
    return [int(v) for v in ids_str.split(',')][:int(count_str)]


def parse_ui_state(text):
    """Extract form, stack, PT (ticks), and selection from a fixture <milestone>.txt dump."""
    info = dict(form=None, stack=None, pt=None, selection=None)
    for line in text.splitlines():
        p = line.split()
        try:
            if p[:1] == ['form'] and len(p) >= 2:
                info['form'] = int(p[1])
            elif p[:1] == ['stack'] and len(p) >= 2:
                info['stack'] = [int(v) for v in p[1:]]
            elif p[:2] == ['game', 'ms'] and len(p) >= 5 and p[3] == 'ticks':
                info['pt'] = int(p[4])
            elif p[:1] == ['selection'] and len(p) == 3:
                info['selection'] = _parse_ids(p[1], p[2])
        except (IndexError, ValueError):
            pass
    return info


def load_summary_milestones(ev_dir):
    """Load per-milestone metadata from summary.json (or milestones.json fallback) -> {name: row}."""
    for fname in ('summary.json', 'milestones.json'):
        p = ev_dir / fname
        if not p.is_file():
            continue
        try:
            data = json.loads(p.read_text(encoding='utf-8'))
        except (OSError, ValueError):
            continue
        rows = data.get('milestones', []) if isinstance(data, dict) else data
        if isinstance(rows, list):
            return {r['milestone']: r for r in rows if isinstance(r, dict) and 'milestone' in r}
    return {}


def find_bmps(ev_dir):
    """Collect milestone BMPs in ev_dir (and host/joiner subdirs for lan_game/won runs) -> {stem: Path}."""
    found = {}
    for p in sorted(ev_dir.glob('*.bmp')):
        found[p.stem] = p
    for sub in ('host', 'joiner'):
        sub_dir = ev_dir / sub
        if sub_dir.is_dir():
            for p in sorted(sub_dir.glob('*.bmp')):
                found.setdefault(p.stem, p)
    return found


def milestone_state(ev_dir, name, summary_map, bmp_path=None):
    """Combine summary.json metadata and <name>.txt dump for a single milestone -> dict(form, stack, pt, selection)."""
    state = dict(form=None, stack=None, pt=None, selection=None)
    txt = bmp_path.with_suffix('.txt') if bmp_path is not None else (ev_dir / f'{name}.txt')
    if txt.is_file():
        state.update(parse_ui_state(txt.read_text(encoding='latin-1', errors='replace')))
    row = summary_map.get(name)
    if isinstance(row, dict):
        if row.get('form') is not None:
            state['form'] = int(row['form'])
        if row.get('stack') is not None:
            state['stack'] = [int(v) for v in row['stack']]
        if row.get('pt') is not None:
            state['pt'] = int(row['pt'])
        if row.get('selection') is not None:
            state['selection'] = [int(v) for v in row['selection']]
    return state


def is_gameplay_milestone(state_a, state_b):
    """True when the milestone is on the game form (11) or an in-game dialog stacked over form 11."""
    for st in (state_a, state_b):
        if st.get('form') == GAME_FORM:
            return True
        stack = st.get('stack')
        if stack and GAME_FORM in stack:
            return True
    return False


def check_gameplay_state(state_a, state_b):
    """Verify PT and selection match between A and B -> (matched: bool, reason: str or None)."""
    pt_a, pt_b = state_a.get('pt'), state_b.get('pt')
    sel_a, sel_b = state_a.get('selection'), state_b.get('selection')
    issues = []
    if pt_a is None or pt_b is None:
        issues.append(f'missing PT (A={pt_a}, B={pt_b})')
    elif pt_a != pt_b:
        issues.append(f'PT mismatch (A={pt_a}, B={pt_b})')
    if sel_a is None or sel_b is None:
        issues.append(f'missing selection (A={sel_a}, B={sel_b})')
    elif sorted(sel_a) != sorted(sel_b):
        issues.append(f'selection mismatch (A={sorted(sel_a)}, B={sorted(sel_b)})')
    if issues:
        return False, '; '.join(issues)
    return True, None


def validate_override_entry(name, entry):
    if not isinstance(entry, dict):
        raise ValueError(f'override for {name!r} must be an object with max_diff and reason')
    if 'max_diff' not in entry or 'reason' not in entry:
        raise ValueError(f'override for {name!r} must specify both max_diff and reason')
    val = float(entry['max_diff'])
    if not math.isfinite(val) or val < 0.0:
        raise ValueError(f'override for {name!r} has invalid max_diff: {entry["max_diff"]!r}')
    reason = str(entry['reason']).strip()
    if not reason:
        raise ValueError(f'override for {name!r} must include a non-empty reason')
    return dict(max_diff=val, reason=reason)


def parse_cli_override(spec):
    """Parse MILESTONE=MAX_DIFF:REASON into (name, {max_diff, reason})."""
    if '=' not in spec:
        raise ValueError(f'invalid --override {spec!r}: expected MILESTONE=MAX_DIFF:REASON')
    name, rest = spec.split('=', 1)
    name = name.strip()
    if not name or ':' not in rest:
        raise ValueError(f'invalid --override {spec!r}: expected MILESTONE=MAX_DIFF:REASON')
    val_str, reason = rest.split(':', 1)
    return name, validate_override_entry(name, dict(max_diff=float(val_str), reason=reason))


def load_overrides(overrides_path=None, cli_overrides=()):
    """Build the merged per-milestone override table: DEFAULT_OVERRIDES <- JSON file <- CLI --override flags."""
    table = {k: validate_override_entry(k, v) for k, v in DEFAULT_OVERRIDES.items()}
    if overrides_path is not None:
        raw = json.loads(pathlib.Path(overrides_path).read_text(encoding='utf-8'))
        if not isinstance(raw, dict):
            raise ValueError(f'{overrides_path}: expected a JSON object mapping milestone -> {{max_diff, reason}}')
        for k, v in raw.items():
            table[k] = validate_override_entry(k, v)
    for spec in cli_overrides:
        k, v = parse_cli_override(spec)
        table[k] = v
    return table


DEFAULT_SIZE = (1024, 768)


def parse_size(spec):
    """Parse WxH (e.g. '1024x768') into (width, height) positive integers."""
    m = re.fullmatch(r'\s*(\d+)[xX](\d+)\s*', str(spec))
    if not m:
        raise ValueError(f'invalid --size {spec!r}: expected WxH (e.g. 1024x768)')
    w, h = int(m.group(1)), int(m.group(2))
    if w <= 0 or h <= 0:
        raise ValueError(f'invalid --size {spec!r}: width and height must be positive')
    return (w, h)


def run(exercise, switches, on, data, extra, owner, size=DEFAULT_SIZE):
    if exercise == 'won':
        driver_cmd = [sys.executable, '-I', 'tools/harness/lan_game.py', '--lobby-only', '--timeout', '900']
    else:
        driver_cmd = [sys.executable, '-I', 'tools/harness/fixture_game.py', '--exercise', exercise, '--timeout', '900']
        if exercise == 'tour' and '--seed' not in extra:
            driver_cmd += ['--seed', '2']
    if data:
        driver_cmd += ['--data', data]
    w, h = size
    if not any('display.window_width' in x or 'display.window_height' in x for x in extra):
        driver_cmd += ['--config', f'display.window_width={w}', '--config', f'display.window_height={h}']
    if not any('display.resolution.' in x for x in extra):
        driver_cmd += ['--config', f'display.resolution.width={w}', '--config', f'display.resolution.height={h}']
    for s in switches:
        driver_cmd += ['--config', f'{s}={"true" if on else "false"}']
    driver_cmd += extra
    if os.environ.get('EE_HARNESS_SLOT'):
        cmd = driver_cmd
    else:
        cmd = [sys.executable, '-I', 'tools/harness/slot.py', 'run', '--owner', owner, '--'] + driver_cmd
    if sys.platform.startswith('linux') and not os.environ.get('DISPLAY') and shutil.which('xvfb-run'):
        cmd = ['xvfb-run', '-a', '-s', '-screen 0 1280x960x24'] + cmd
    print('run', 'B (iced)' if on else 'A (toolkit)', ' '.join(cmd), flush=True)
    res = subprocess.run(cmd, cwd=ROOT, capture_output=True, text=True, errors='replace')
    out = res.stdout + ('\n' + res.stderr if res.stderr else '')
    result = re.findall(r'^RESULT .*', out, re.M)
    evidence = re.findall(r'^EVIDENCE (.*)$', out, re.M)
    print('  ', result[-1] if result else 'no RESULT line', flush=True)
    if res.returncode != 0 or not evidence or (result and not result[-1].startswith('RESULT PASS')):
        sys.exit(f'run {"B (iced)" if on else "A (toolkit)"} failed (rc={res.returncode}); tail:\n{out[-3000:]}')
    return pathlib.Path(evidence[-1].strip())


def compare_runs(ev_a, ev_b, out, switches=(), tolerance=8, max_diff=2.0, overrides=None, exercise=None,
                 expected_size=DEFAULT_SIZE, include_text_breakdown=False):
    """Compare all BMP milestones in ev_a and ev_b, writing PNGs, report.json, and report.md -> report dict."""
    overrides = dict(overrides or {})
    ev_a, ev_b, out = pathlib.Path(ev_a), pathlib.Path(ev_b), pathlib.Path(out)
    out.mkdir(parents=True, exist_ok=True)
    bmps_a = find_bmps(ev_a)
    bmps_b = find_bmps(ev_b)
    all_names = sorted(set(bmps_a) | set(bmps_b))
    if not all_names:
        raise RuntimeError(f'no capture in {ev_a} or {ev_b}')

    sum_a = load_summary_milestones(ev_a)
    sum_b = load_summary_milestones(ev_b)

    size_label = f'{expected_size[0]}x{expected_size[1]}' if expected_size is not None else 'any'
    report = dict(
        exercise=exercise,
        a=str(ev_a),
        b=str(ev_b),
        switches=list(switches),
        tolerance=tolerance,
        max_diff=max_diff,
        expected_size=list(expected_size) if expected_size is not None else None,
        overrides=overrides,
        passed=True,
        failures=[],
        milestones={},
    )
    lines = [
        f'# iced compare{f" ({exercise})" if exercise else ""}',
        '',
        f'- A (toolkit): `{ev_a}`',
        f'- B (iced, {", ".join(switches) or "?"}): `{ev_b}`',
        f'- tolerance {tolerance}; max diff {max_diff:.2f}%; expected size {size_label}; images: A | B | difference',
        '',
        '| milestone | differing | limit | status | reason / notes | box (x0, y0, x1, y1) | image |',
        '|---|---|---|---|---|---|---|',
    ]

    state_mismatches = 0
    size_mismatches = 0
    missing_milestones = 0
    for name in all_names:
        ov = overrides.get(name)
        limit_pct = ov['max_diff'] if ov else max_diff
        override_reason = ov['reason'] if ov else None

        in_a = name in bmps_a
        in_b = name in bmps_b
        if not in_a or not in_b:
            missing_milestones += 1
            missing_side = 'A' if not in_a else 'B'
            reason = f'missing in run {missing_side}'
            report['passed'] = False
            report['failures'].append(f'{name}: {reason}')
            report['milestones'][name] = dict(
                share=None,
                diff_pct=None,
                pixels=None,
                box=None,
                size_a=None,
                size_b=None,
                size_match=None,
                size_mismatch_reason=None,
                missing=missing_side,
                missing_reason=reason,
                limit_pct=limit_pct,
                override_reason=override_reason,
                gameplay=False,
                state_a=None,
                state_b=None,
                state_match=None,
                state_mismatch_reason=None,
                status='FAIL',
            )
            lines.append(f'| {name} | - | {limit_pct:.2f}% | FAIL | {reason} | - | - |')
            print(f'{name:24}      - / {limit_pct:5.2f}%  FAIL  [{reason}]', flush=True)
            continue

        img_a = read_bmp(bmps_a[name])
        img_b = read_bmp(bmps_b[name])
        rows, w, h, stats = compare(img_a, img_b, tolerance)
        write_png(out / f'{name}.png', w, h, rows)
        tb = text_breakdown(img_a, img_b, tolerance) if include_text_breakdown else None

        state_a = milestone_state(ev_a, name, sum_a, bmp_path=bmps_a[name])
        state_b = milestone_state(ev_b, name, sum_b, bmp_path=bmps_b[name])
        gameplay = is_gameplay_milestone(state_a, state_b)
        state_match, state_mismatch_reason = (check_gameplay_state(state_a, state_b) if gameplay else (None, None))

        size_match = True
        size_mismatch_reason = None
        if expected_size is not None:
            ew, eh = expected_size
            wa, ha = stats['size_a']
            wb, hb = stats['size_b']
            if (wa, ha) != (ew, eh) or (wb, hb) != (ew, eh):
                size_match = False
                size_mismatch_reason = f'size mismatch: A={wa}x{ha} B={wb}x{hb} expected={ew}x{eh}'

        diff_pct = stats['share'] * 100.0
        milestone_failures = []
        if not size_match:
            size_mismatches += 1
            milestone_failures.append(size_mismatch_reason)
        if diff_pct > limit_pct:
            milestone_failures.append(f'diff {diff_pct:.2f}% > limit {limit_pct:.2f}%')
        if gameplay and not state_match:
            state_mismatches += 1
            milestone_failures.append(state_mismatch_reason)

        status = 'FAIL' if milestone_failures else 'PASS'
        if milestone_failures:
            report['passed'] = False
            report['failures'].append(f'{name}: {"; ".join(milestone_failures)}')

        stats.update(
            size_match=size_match,
            size_mismatch_reason=size_mismatch_reason,
            missing=None,
            missing_reason=None,
            limit_pct=limit_pct,
            override_reason=override_reason,
            gameplay=gameplay,
            state_a=state_a,
            state_b=state_b,
            state_match=state_match,
            state_mismatch_reason=state_mismatch_reason,
            status=status,
        )
        if tb is not None:
            stats['text_breakdown'] = tb
        report['milestones'][name] = stats

        notes = []
        if not size_match:
            notes.append(size_mismatch_reason)
        if override_reason:
            notes.append(f'override: {override_reason}')
        if gameplay:
            if state_match:
                notes.append(f'PT {state_a["pt"]}, sel {len(state_a["selection"])}')
            else:
                notes.append(state_mismatch_reason)
        notes_text = '; '.join(notes) if notes else '-'
        box = ', '.join(map(str, stats['box'])) if stats['box'] else '-'
        lines.append(
            f'| {name} | {diff_pct:.2f}% | {limit_pct:.2f}% | {status} | {notes_text} | {box} | [{name}.png]({name}.png) |'
        )
        print(f'{name:24} {diff_pct:6.2f}% / {limit_pct:5.2f}%  {status:4}  box {box}'
              + (f'  [{notes_text}]' if notes_text != '-' else ''), flush=True)

    passed_count = sum(1 for m in report['milestones'].values() if m['status'] == 'PASS')
    failed_count = len(report['milestones']) - passed_count
    report['summary'] = dict(
        total=len(report['milestones']),
        passed=passed_count,
        failed=failed_count,
        state_mismatches=state_mismatches,
        size_mismatches=size_mismatches,
        missing_milestones=missing_milestones,
    )

    if include_text_breakdown:
        tb_rows = [(n, m['text_breakdown']) for n, m in report['milestones'].items() if m.get('text_breakdown')]
        if tb_rows:
            lines += [
                '',
                '## Text vs Non-Text Diagnostic Breakdown (informational; does not alter PASS/FAIL)',
                '',
                '| milestone | total diff | thin-stroke / edge | solid-block (>=3x3) | high-grad edge | flat-region |',
                '|---|---|---|---|---|---|',
            ]
            for n, tb in tb_rows:
                lines.append(
                    f'| {n} | {tb["total_pct"]:.2f}% | {tb["thin_stroke_pct"]:.2f}% | '
                    f'{tb["solid_block_pct"]:.2f}% | {tb["high_grad_pct"]:.2f}% | {tb["flat_region_pct"]:.2f}% |'
                )

    if overrides:
        lines += ['', '## Overrides', '', '| milestone | max_diff | reason |', '|---|---|---|']
        for k, v in sorted(overrides.items()):
            lines.append(f'| {k} | {v["max_diff"]:.2f}% | {v["reason"]} |')

    if report['failures']:
        lines += ['', '## Failures', ''] + [f'- {f}' for f in report['failures']]

    lines += [
        '',
        f'**Summary: {passed_count}/{len(report["milestones"])} passed, {failed_count} failed, '
        f'{state_mismatches} state mismatches, {size_mismatches} size mismatches, '
        f'{missing_milestones} missing (tolerance={tolerance}, max_diff={max_diff:.2f}%, size={size_label})**',
        '',
        f'**Gate: {"PASS" if report["passed"] else "FAIL"}**',
    ]

    with open(out / 'report.json', 'w', encoding='utf-8', newline='\n') as fh:
        fh.write(json.dumps(report, indent=2) + '\n')
    with open(out / 'report.md', 'w', encoding='utf-8', newline='\n') as fh:
        fh.write('\n'.join(lines) + '\n')
    return report


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument('--switch', action='append', default=[], help='a ui_iced config key (block.key), e.g. ui_iced.main_menu')
    ap.add_argument('--all-switches', action='store_true',
                    help='enable/disable all 29 ui_iced switches (instead of listing each --switch)')
    ap.add_argument('--exercise', default='tour', help='fixture_game exercise (tour, iced, ...) or won (lan_game)')
    ap.add_argument('--data', help='the data tree (fixture_game.py --data)')
    ap.add_argument('--a', type=pathlib.Path, help='evidence folder of a toolkit run (skips running A)')
    ap.add_argument('--b', type=pathlib.Path, help='evidence folder of an iced run (skips running B)')
    ap.add_argument('--out', type=pathlib.Path, help='default build/iced_compare/<time>')
    ap.add_argument('--tolerance', type=int, default=8, help='a channel difference counted as equal (default 8)')
    ap.add_argument('--max-diff', type=float, default=2.0,
                    help='maximum allowed percentage of differing pixels per milestone (default 2.0)')
    ap.add_argument('--size', default='1024x768', metavar='WxH',
                    help='required capture size WxH for both runs (default 1024x768)')
    ap.add_argument('--text-breakdown', action='store_true',
                    help='add diagnostic thin-stroke/edge vs solid-block/flat breakdown (does not alter PASS/FAIL)')
    ap.add_argument('--overrides', type=pathlib.Path,
                    help='JSON file mapping milestone -> {"max_diff": float, "reason": str}')
    ap.add_argument('--override', action='append', default=[], metavar='MILESTONE=MAX_DIFF:REASON',
                    help='per-milestone threshold override with required reason (repeatable)')
    ap.add_argument('--owner', default='iced-compare', help='the harness slot owner')
    ap.add_argument('extra', nargs='*', help='after --: more fixture_game.py / lan_game.py options')
    a = ap.parse_args(argv)
    switches = list(ALL_ICED_SWITCHES) if a.all_switches else list(a.switch)
    if a.all_switches and a.switch:
        for s in a.switch:
            if s not in switches:
                switches.append(s)
    if (a.a is None or a.b is None) and not switches:
        ap.error('--switch or --all-switches is needed to run A or B')
    if not math.isfinite(a.max_diff) or a.max_diff < 0.0:
        ap.error('--max-diff must be a non-negative finite number')
    try:
        expected_size = parse_size(a.size)
    except ValueError as e:
        ap.error(str(e))
    try:
        overrides = load_overrides(a.overrides, a.override)
    except (OSError, ValueError) as e:
        ap.error(str(e))
    out = a.out or ROOT / 'build' / 'iced_compare' / time.strftime('%Y%m%d-%H%M%S')
    ev_a = a.a or run(a.exercise, switches, False, a.data, a.extra, a.owner, size=expected_size)
    ev_b = a.b or run(a.exercise, switches, True, a.data, a.extra, a.owner, size=expected_size)
    try:
        report = compare_runs(ev_a, ev_b, out, switches=switches, tolerance=a.tolerance,
                              max_diff=a.max_diff, overrides=overrides, exercise=a.exercise,
                              expected_size=expected_size, include_text_breakdown=a.text_breakdown)
    except RuntimeError as e:
        sys.exit(str(e))
    print(f'COMPARE {out} {"PASS" if report["passed"] else "FAIL"}')
    return 0 if report['passed'] else 1


if __name__ == '__main__':
    sys.exit(main())
