"""Check the frame statistics used by the two-game render comparison."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
import render_profile


class RenderProfile(unittest.TestCase):
    def test_excludes_non_model_frames_and_counts_multiple_flushes(self):
        def record(us, size, growths):
            return (f"render frame_us world=1 graphics=2 scene=3 ui=4 present={us - 10} total={us} "
                    f"model_bytes={size} staging_growths={growths} mesh_uploads=1 "
                    f"resident_meshes=4 mesh_bytes={size * 3}")

        result = render_profile.summarize([
            "unrelated", record(1000, 0, 0), record(30, 20, 4), record(20, 10, 0)])
        self.assertEqual(result["time_us"]["total"], {"p50": 20, "p95": 30, "p99": 30})
        self.assertEqual(result["model_frames"], 2)
        self.assertEqual(result["frames_with_growth"], 1)
        self.assertEqual(result["staging_growths"], 4)
        self.assertEqual(result["peak_mesh_bytes"], 60)
        self.assertEqual(result["mesh_uploads"], 2)

    def test_missing_evidence_does_not_report_zero_growth(self):
        for lines in ([], ["frame_us scene=0"]):
            with self.assertRaises(ValueError):
                render_profile.summarize(lines)


if __name__ == "__main__":
    unittest.main()
