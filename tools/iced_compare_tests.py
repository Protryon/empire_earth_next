"""Unit tests for tools/iced_compare.py (parity gate thresholds, overrides, gameplay state matching)."""

import json
import pathlib
import struct
import sys
import tempfile
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import iced_compare


def write_bmp24(path, w, h, rgb_fn):
    """Write a minimal bottom-up 24-bit BMP."""
    stride = (w * 3 + 3) & ~3
    pixel_size = stride * h
    file_size = 54 + pixel_size
    header = struct.pack(
        '<2sIHHI IIIHHIIIIII',
        b'BM', file_size, 0, 0, 54,
        40, w, h, 1, 24, 0, pixel_size, 2835, 2835, 0, 0,
    )
    body = bytearray()
    for y in range(h - 1, -1, -1):
        row = bytearray(stride)
        for x in range(w):
            r, g, b = rgb_fn(x, y)
            row[x * 3] = b
            row[x * 3 + 1] = g
            row[x * 3 + 2] = r
        body.extend(row)
    path.write_bytes(header + bytes(body))


def make_pair(base, name, diff_pixels, total_w=10, total_h=10, txt_a=None, txt_b=None):
    ev_a = base / 'a'
    ev_b = base / 'b'
    ev_a.mkdir(parents=True, exist_ok=True)
    ev_b.mkdir(parents=True, exist_ok=True)
    write_bmp24(ev_a / f'{name}.bmp', total_w, total_h, lambda x, y: (20, 40, 60))
    write_bmp24(
        ev_b / f'{name}.bmp',
        total_w,
        total_h,
        lambda x, y: (200, 40, 60) if (y * total_w + x) < diff_pixels else (20, 40, 60),
    )
    if txt_a is not None:
        (ev_a / f'{name}.txt').write_text(txt_a, encoding='latin-1', newline='\n')
    if txt_b is not None:
        (ev_b / f'{name}.txt').write_text(txt_b, encoding='latin-1', newline='\n')
    return ev_a, ev_b


class IcedCompareGateTests(unittest.TestCase):
    def test_threshold_pass_and_fail(self):
        with tempfile.TemporaryDirectory() as td:
            base = pathlib.Path(td)
            # 10x10 = 100 pixels -> 2 differing pixels = 2.00% (PASS at default 2.0%)
            ev_a, ev_b = make_pair(base, 'main-menu', diff_pixels=2, txt_a='form 12 controls 5\nstack 12\n',
                                   txt_b='form 12 controls 5\nstack 12\n')
            out = base / 'out_pass'
            rc = iced_compare.main(['--a', str(ev_a), '--b', str(ev_b), '--out', str(out)])
            self.assertEqual(rc, 0)
            rep = json.loads((out / 'report.json').read_text(encoding='utf-8'))
            self.assertTrue(rep['passed'])
            self.assertEqual(rep['milestones']['main-menu']['status'], 'PASS')
            self.assertAlmostEqual(rep['milestones']['main-menu']['diff_pct'], 2.0)
            # Ensure Unix LF only
            self.assertNotIn(b'\r\n', (out / 'report.md').read_bytes())
            self.assertNotIn(b'\r\n', (out / 'report.json').read_bytes())

            # 3 differing pixels = 3.00% (FAIL at default 2.0%)
            make_pair(base, 'main-menu', diff_pixels=3, txt_a='form 12 controls 5\nstack 12\n',
                      txt_b='form 12 controls 5\nstack 12\n')
            out_fail = base / 'out_fail'
            rc = iced_compare.main(['--a', str(ev_a), '--b', str(ev_b), '--out', str(out_fail)])
            self.assertEqual(rc, 1)
            rep = json.loads((out_fail / 'report.json').read_text(encoding='utf-8'))
            self.assertFalse(rep['passed'])
            self.assertEqual(rep['milestones']['main-menu']['status'], 'FAIL')
            self.assertIn('main-menu', rep['failures'][0])

    def test_overrides_json_and_cli_with_reasons(self):
        with tempfile.TemporaryDirectory() as td:
            base = pathlib.Path(td)
            ev_a, ev_b = make_pair(base, 'settings-video', diff_pixels=4,
                                   txt_a='form 5 controls 10\nstack 12 5\n',
                                   txt_b='form 5 controls 10\nstack 12 5\n')
            ov_path = base / 'overrides.json'
            ov_path.write_text(json.dumps({
                'settings-video': {'max_diff': 5.0, 'reason': 'font antialiasing on dense checkboxes'}
            }), encoding='utf-8', newline='\n')
            out = base / 'out_ov'
            rc = iced_compare.main([
                '--a', str(ev_a), '--b', str(ev_b), '--out', str(out),
                '--max-diff', '2.0', '--overrides', str(ov_path),
            ])
            self.assertEqual(rc, 0)
            rep = json.loads((out / 'report.json').read_text(encoding='utf-8'))
            self.assertTrue(rep['passed'])
            self.assertEqual(rep['milestones']['settings-video']['limit_pct'], 5.0)
            self.assertEqual(rep['milestones']['settings-video']['override_reason'],
                             'font antialiasing on dense checkboxes')
            md = (out / 'report.md').read_text(encoding='utf-8')
            self.assertIn('font antialiasing on dense checkboxes', md)
            self.assertIn('## Overrides', md)

            # CLI --override supersedes JSON override
            out_cli = base / 'out_cli'
            rc = iced_compare.main([
                '--a', str(ev_a), '--b', str(ev_b), '--out', str(out_cli),
                '--overrides', str(ov_path),
                '--override', 'settings-video=3.0:tighter check',
            ])
            self.assertEqual(rc, 1)

    def test_override_validation_requires_reason(self):
        with self.assertRaises(ValueError):
            iced_compare.validate_override_entry('x', {'max_diff': 5.0, 'reason': '   '})
        with self.assertRaises(ValueError):
            iced_compare.validate_override_entry('x', {'max_diff': -1.0, 'reason': 'neg'})
        with self.assertRaises(ValueError):
            iced_compare.parse_cli_override('x=5.0:')

    def test_gameplay_state_matching_from_txt(self):
        with tempfile.TemporaryDirectory() as td:
            base = pathlib.Path(td)
            txt_a = (
                'form 11 controls 300\n'
                'stack 12 6 11\n'
                'game ms 1000 ticks 30 over 0 players 3 map 1 local 1\n'
                'selection 2 105,101\n'
            )
            txt_b_match = (
                'form 11 controls 300\n'
                'stack 12 6 11\n'
                'game ms 1000 ticks 30 over 0 players 3 map 1 local 1\n'
                'selection 2 101,105\n'
            )
            ev_a, ev_b = make_pair(base, 'hud-selected', diff_pixels=0, txt_a=txt_a, txt_b=txt_b_match)
            out_ok = base / 'out_ok'
            rc = iced_compare.main(['--a', str(ev_a), '--b', str(ev_b), '--out', str(out_ok)])
            self.assertEqual(rc, 0)
            rep = json.loads((out_ok / 'report.json').read_text(encoding='utf-8'))
            ms = rep['milestones']['hud-selected']
            self.assertTrue(ms['gameplay'])
            self.assertTrue(ms['state_match'])

            # PT mismatch must fail even at 0% pixel diff
            txt_b_pt = (
                'form 11 controls 300\n'
                'stack 12 6 11\n'
                'game ms 1033 ticks 31 over 0 players 3 map 1 local 1\n'
                'selection 2 101,105\n'
            )
            make_pair(base, 'hud-selected', diff_pixels=0, txt_a=txt_a, txt_b=txt_b_pt)
            out_pt = base / 'out_pt'
            rc = iced_compare.main(['--a', str(ev_a), '--b', str(ev_b), '--out', str(out_pt)])
            self.assertEqual(rc, 1)
            rep = json.loads((out_pt / 'report.json').read_text(encoding='utf-8'))
            self.assertFalse(rep['milestones']['hud-selected']['state_match'])
            self.assertIn('PT mismatch', rep['milestones']['hud-selected']['state_mismatch_reason'])

            # Selection mismatch must fail even at 0% pixel diff
            txt_b_sel = (
                'form 11 controls 300\n'
                'stack 12 6 11\n'
                'game ms 1000 ticks 30 over 0 players 3 map 1 local 1\n'
                'selection 0 -\n'
            )
            make_pair(base, 'hud-selected', diff_pixels=0, txt_a=txt_a, txt_b=txt_b_sel)
            out_sel = base / 'out_sel'
            rc = iced_compare.main(['--a', str(ev_a), '--b', str(ev_b), '--out', str(out_sel)])
            self.assertEqual(rc, 1)
            rep = json.loads((out_sel / 'report.json').read_text(encoding='utf-8'))
            self.assertFalse(rep['milestones']['hud-selected']['state_match'])
            self.assertIn('selection mismatch', rep['milestones']['hud-selected']['state_mismatch_reason'])

    def test_gameplay_state_from_summary_json_and_stacked_dialog(self):
        with tempfile.TemporaryDirectory() as td:
            base = pathlib.Path(td)
            # In-game pause dialog (form 28) stacked over form 11, using summary.json metadata
            ev_a, ev_b = make_pair(base, 'pause-menu', diff_pixels=0)
            (ev_a / 'summary.json').write_text(json.dumps({
                'milestones': [{'milestone': 'pause-menu', 'form': 28, 'stack': [12, 6, 11, 28], 'pt': 45, 'selection': []}]
            }), encoding='utf-8', newline='\n')
            (ev_b / 'summary.json').write_text(json.dumps({
                'milestones': [{'milestone': 'pause-menu', 'form': 28, 'stack': [12, 6, 11, 28], 'pt': 45, 'selection': []}]
            }), encoding='utf-8', newline='\n')
            out = base / 'out_dlg'
            rc = iced_compare.main(['--a', str(ev_a), '--b', str(ev_b), '--out', str(out)])
            self.assertEqual(rc, 0)
            rep = json.loads((out / 'report.json').read_text(encoding='utf-8'))
            self.assertTrue(rep['milestones']['pause-menu']['gameplay'])
            self.assertTrue(rep['milestones']['pause-menu']['state_match'])

            # Missing PT/selection on gameplay milestone fails
            (ev_b / 'summary.json').write_text(json.dumps({
                'milestones': [{'milestone': 'pause-menu', 'form': 28, 'stack': [12, 6, 11, 28]}]
            }), encoding='utf-8', newline='\n')
            out_miss = base / 'out_miss'
            rc = iced_compare.main(['--a', str(ev_a), '--b', str(ev_b), '--out', str(out_miss)])
            self.assertEqual(rc, 1)
            rep = json.loads((out_miss / 'report.json').read_text(encoding='utf-8'))
            self.assertIn('missing PT', rep['milestones']['pause-menu']['state_mismatch_reason'])


if __name__ == '__main__':
    unittest.main()
