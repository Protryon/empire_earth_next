"""TEST ONLY: savefile.py finds a save's chunks after a header that holds numbers like a chunk's."""
import pathlib, struct, sys, tempfile, unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
import savefile


def chunk(tag, data):
    return struct.pack("<IIII", 0, 303, tag, len(data)) + data


class Parse(unittest.TestCase):
    def test_a_header_with_numbers_like_a_chunks(self):
        decoy = struct.pack("<IIII", 0, 303, 1, 0) + b"options"
        body = decoy + chunk(1, b"sum") + chunk(6, b"triggers") + chunk(11, b"")
        with tempfile.TemporaryDirectory() as folder:
            save = pathlib.Path(folder) / "a.ees"
            save.write_bytes(struct.pack("<I", len(body)) + body)
            found = savefile.parse(save)
        self.assertEqual(found["header"], decoy)
        self.assertEqual([(c["name"], c["data"]) for c in found["chunks"]],
                         [("checksum", b"sum"), ("scenario", b"triggers"), ("calamities", b"")])


if __name__ == "__main__":
    unittest.main()
