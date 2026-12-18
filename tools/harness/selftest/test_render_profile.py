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
        self.assertEqual(result["render_fps"], 40000)
        self.assertIsNone(render_profile.render_fps([{"total": 0}]))
        self.assertEqual(result["frames_with_growth"], 1)
        self.assertEqual(result["staging_growths"], 4)
        self.assertEqual(result["peak_mesh_bytes"], 60)
        self.assertEqual(result["mesh_uploads"], 2)

    def test_presentation_separates_readbacks_and_excludes_skipped_frames(self):
        base = ("frame_us world=1 graphics=2 scene=3 ui=4 present=20 total=30 model_bytes=12 "
                "staging_growths=0 mesh_uploads=1 resident_meshes=4 mesh_bytes=400 ")
        detail = ("prepare=1 acquire=2 submit=3 swap=4 wait=2 limit=0 textures=5 texture_bytes=600 "
                  "buffers=8 buffer_bytes=900 gpu_creations=3 ")
        lines = [base + detail + suffix for suffix in (
            "shown=1 readbacks=0 hook=1", "shown=1 readbacks=1 hook=8", "shown=0 readbacks=0 hook=0")]
        result = render_profile.summarize(lines)
        self.assertEqual(result["frames_shown"], 2)
        self.assertEqual(result["model_gpu_buffer_creations"], 9)
        self.assertEqual(result["regular"]["frames"], 1)
        self.assertEqual(result["regular"]["render_fps"], 33333.333)
        self.assertEqual(result["regular"]["time_us"]["hook"]["p95"], 1)
        self.assertEqual(result["readback"]["time_us"]["hook"]["p95"], 8)
        self.assertEqual(result["peak_hal"]["texture_bytes"], 600)
        with self.assertRaises(ValueError):
            render_profile.summarize(lines + [base])

    def test_missing_evidence_does_not_report_zero_growth(self):
        for lines in ([], ["frame_us scene=0"]):
            with self.assertRaises(ValueError):
                render_profile.summarize(lines)


if __name__ == "__main__":
    unittest.main()
