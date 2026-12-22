"""Offline Classic observation, hosted-choice and deterministic replay tests."""
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent / "strategy"))
import jev
import review


def reply():
    return dict(model="jev-version-1", usage=dict(input_tokens=284, output_tokens=12),
                answers=dict(plan=dict(type="choice", choice="press", confidence=.8,
                                       probabilities=dict(press=.8, classic=.2))))


class StrategyTests(unittest.TestCase):
    def setUp(self):
        self.state = {k: 0 for k in jev.FIELDS}
        self.state.update(epoch=3, enemy_epoch=2, citizens=90, ready=40, army=70, strength=10000,
                          ready_strength=8000, press_count=28, press_strength=4100, seen_strength=100, town_defense=3000, town_distance=41)
        self.packet = jev.position(self.state, ["classic", "press"])

    def test_key_is_not_inherited_by_accelerated_games(self):
        with patch.dict(jev.os.environ, {"TYPESAFE_API_KEY": "unused", "EE_AI_EXP": "spending"}):
            env = review.screen.copper.game_env(Path("probe"))
            self.assertNotIn("TYPESAFE_API_KEY", env)
            self.assertEqual(env["EE_AI_EXP"], "spending")
            self.assertEqual(env["EE_AI_SCRIPTS"], "probe")

    def test_request_uses_only_blind_fields_and_offered_choices(self):
        body = jev.request_body(self.packet, "jev-latest")
        self.assertEqual(set(body), {"model", "state", "questions"})
        self.assertEqual(body["state"], self.state)
        self.assertEqual(set(body["questions"]["plan"]["criteria"]), {"press", "classic"})
        for field in ("seed", "seat", "opponent_stock", "chat", "result", "id"):
            with self.assertRaises(ValueError):
                jev.position(dict(self.state, **{field: 0}), ["classic"])
        for bad in ("hidden", -200, None, True):
            with self.assertRaises(ValueError):
                jev.position(dict(self.state, army=bad), ["classic"])
        with self.assertRaises(ValueError):
            jev.request_body(dict(self.packet, chat="secret"), "model")
        for actions in ([], ["press"], ["classic", "press", "press"], ["classic", "malformed"]):
            with self.assertRaises(ValueError):
                jev.position(self.state, actions)

    def test_script_and_single_choice_never_contact_service(self):
        with patch.object(jev, "call", side_effect=AssertionError):
            self.assertEqual(jev.choose(self.packet)["choice"], "press")
            packet = jev.position(self.state, ["classic"])
            self.assertEqual(jev.choose(packet, live=True)["source"], "only_choice")
            guarded = jev.position(dict(self.state, hurt=1), ["classic", "reserve"])
            self.assertEqual(jev.scripted(guarded), "reserve")

    def test_http_host_body_auth_and_record(self):
        with patch.dict(jev.os.environ, {"TYPESAFE_API_KEY": "test-credential"}), \
                patch.object(jev.http.client, "HTTPSConnection") as client:
            connection = client.return_value
            response = connection.getresponse.return_value
            response.status = 200
            response.read.return_value = json.dumps(reply()).encode()
            record = jev.choose(self.packet, live=True)
            client.assert_called_once_with("api.typesafe.ai", timeout=10)
            args, kwargs = connection.request.call_args
            self.assertEqual(args, ("POST", "/v1/systemone"))
            self.assertEqual(kwargs["headers"]["Authorization"], "Bearer test-credential")
            self.assertEqual(json.loads(kwargs["body"]), jev.request_body(self.packet, jev.MODEL))
            connection.close.assert_called_once()
            self.assertEqual(record["model"], "jev-version-1")
            self.assertEqual(record["source"], "jev")
            self.assertNotIn("test-credential", json.dumps(record))
            self.assertEqual(record["usage"]["input_tokens"], 284)
        with patch.object(jev, "call", side_effect=AssertionError):
            self.assertEqual(jev.replay(self.packet, record), "press")
            other = jev.position(dict(self.state, citizens=91), ["classic", "press"])
            with self.assertRaises(ValueError):
                jev.replay(other, record)
            for field in ("request_sha256", "choice", "id", "requested_model"):
                with self.assertRaises(ValueError):
                    jev.replay(self.packet, dict(record, **{field: "changed"}))

    def test_file_key_stays_out_of_records_and_is_read_only_on_demand(self):
        with tempfile.TemporaryDirectory() as tmp, patch.object(jev.http.client, "HTTPSConnection") as client:
            path = Path(tmp) / "token"
            with patch.object(Path, "read_text", side_effect=AssertionError):
                jev.choose(self.packet, key_file=path)
                jev.choose(jev.position(self.state, ["classic"]), live=True, key_file=path)
            path.write_text("first\nsecond")
            self.assertEqual(jev.choose(self.packet, live=True, key_file=path)["source"], "fallback")
            client.assert_not_called()
            path.write_text("private-token\n")
            response = client.return_value.getresponse.return_value
            response.status = 402
            record = jev.choose(self.packet, live=True, key_file=path)
            self.assertEqual(record["http_status"], 402)
            self.assertEqual(record["source"], "fallback")
            self.assertNotIn("private-token", json.dumps(record))
            _, kwargs = client.return_value.request.call_args
            self.assertEqual(kwargs["headers"]["Authorization"], "Bearer private-token")
            response.read.assert_not_called()
            client.return_value.request.assert_called_once()

    def test_invalid_or_unavailable_model_can_only_preserve_classic(self):
        for patch_value in (dict(choice="retreat"), dict(confidence=float("nan")), dict(type="other"),
                            dict(probabilities={"classic": .2}), dict(probabilities={"classic": .6, "press": .4}),
                            dict(probabilities={"classic": .1, "press": .3})):
            value = reply()
            value["answers"]["plan"].update(patch_value)
            with patch.object(jev, "call", return_value=value):
                result = jev.choose(self.packet, live=True)
                self.assertEqual((result["source"], result["choice"]), ("fallback", "classic"))
        for error in (TimeoutError("secret"), OSError("secret"), ValueError("secret")):
            with patch.object(jev, "call", side_effect=error) as call:
                result = jev.choose(self.packet, live=True)
                self.assertEqual(result["choice"], "classic")
                self.assertNotIn("secret", json.dumps(result))
                call.assert_called_once()

    def test_no_credential_or_redirect_never_sends_a_second_request(self):
        with patch.dict(jev.os.environ, {"TYPESAFE_API_KEY": ""}), \
                patch.object(jev.http.client, "HTTPSConnection") as client:
            self.assertEqual(jev.choose(self.packet, live=True)["source"], "fallback")
            client.assert_not_called()
            jev.os.environ["TYPESAFE_API_KEY"] = "unused"
            client.return_value.getresponse.return_value.status = 307
            self.assertEqual(jev.choose(self.packet, live=True)["source"], "fallback")
            client.return_value.request.assert_called_once()

    def test_pin_concrete_model_and_keep_failed_requests_out_of_grades(self):
        with patch.object(jev, "call", side_effect=TimeoutError):
            record = jev.choose(self.packet, live=True)
        self.assertEqual(record["requested_model"], "jev-1.16.0")
        self.assertEqual(jev.replay(self.packet, record), "classic")
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "positions.json").write_text(json.dumps([self.packet]))
            (root / "local-key.json").write_text("[]")
            (root / "result.json").write_text(json.dumps(record))
            with self.assertRaisesRegex(ValueError, "no decision"):
                review.grade(root, root / "result.json")

    def test_observations_and_applied_action_share_the_decision_tick(self):
        def line(t, text):
            return f"debugstring EE-AI {t} p3 next next.print classic_lua review.{text} | f=0"
        fields = " ".join(f"{k}={v}" for k, v in self.state.items() if k not in ("town_distance", "press_count"))
        data = [line(42, "state " + fields), line(42, "target town_distance=41 choices=classic,press"),
                line(42, "force press_count=28"), line(42, "orders group=3 sent=28"), line(42, "result requested=press applied=press")]
        self.assertEqual(review.decision(data, 3, "press"), (42, self.packet, "press"))
        self.assertIsNone(review.decision(data, 2, "press"))
        for invalid in (data[:-1], data[:2] + data[3:], data + data, [data[0].replace("42 p", "43 p"), *data[1:]]):
            with self.assertRaises(ValueError):
                review.decision(invalid, 3, "press")

    def test_observation_must_be_neutral_even_when_ticks_match(self):
        with tempfile.TemporaryDirectory() as tmp:
            a, b = Path(tmp), Path(tmp) / "observed"
            b.mkdir()
            for path in (a, b):
                (path / "ticks").write_text("CT 1 ms=3\n")
                (path / "trace").write_text("debugstring EE-AI 3 p2 next next.cmd attack result=ok reason=none\n")
            review.check_control(a, b)
            (b / "trace").write_text("")
            with self.assertRaisesRegex(ValueError, "orders"):
                review.check_control(a, b)
            (b / "ticks").write_text("CT 1 ms=5\n")
            with self.assertRaisesRegex(ValueError, "ticks"):
                review.check_control(a, b)

    def test_alternative_may_change_orders_and_ticks_only_from_the_decision(self):
        with tempfile.TemporaryDirectory() as tmp:
            a, b = Path(tmp), Path(tmp) / "observed"
            b.mkdir()
            for path, order in ((a, "patrol"), (b, "attack")):
                (path / "ticks").write_text(f"LOADED ms=1\nCT 1 ms=3 same=1\nCT 2 ms=9 order={order}\n")
                (path / "trace").write_text(f"debugstring EE-AI 9 p2 next next.cmd {order} result=ok reason=none\n")
            review.check_control(a, b, before=9)
            with (b / "trace").open("a") as stream:
                stream.write("debugstring EE-AI 8 p3 next next.cmd build result=ok reason=none\n")
            with self.assertRaisesRegex(ValueError, "orders"):
                review.check_control(a, b, before=9)
            (b / "ticks").write_text("LOADED ms=1\nCT 1 ms=3 same=0\n")
            with self.assertRaisesRegex(ValueError, "ticks"):
                review.check_control(a, b, before=9)


if __name__ == "__main__":
    unittest.main()
