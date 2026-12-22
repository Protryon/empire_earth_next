"""Review one Classic decision offline. Only --live can contact TypeSafe."""
import argparse
import hashlib
import http.client
import json
import math
import os
from pathlib import Path
import re
import time

HOST = "api.typesafe.ai"
# The alias returned 1.14 during the 1.16 campaign. Keep trials reproducible.
MODEL = "jev-1.16.0"
FIELDS = frozenset("""epoch citizens food wood gold iron stone army strength ready ready_strength raid
    press_count press_strength sweep_count sweep_strength threat hurt enemy_epoch seen_army seen_strength seen_workers town_distance town_defense
    exposed_distance exposed_worker""".split())
CHOICES = {
    "classic": "Let the existing attack and raid controllers decide normally.",
    "reserve": "Delay new town pushes and raids for three game minutes. Existing missions continue.",
    "press": "Commit 20–48 available ground troops to the reachable enemy town or known building now. "
             "Accept one overlapping tower. Leave at least 12 and a quarter of ready troops behind.",
    "sweep": "Send 10 available troops toward an exposed visible worker or land unit. Avoid tower cover.",
}
QUESTION = (
    "Choose the best next move in this Empire Earth duel. Aim to win, protect workers and prevent army "
    "collapse. In close fights value enemy resource losses and production denied relative to your losses. "
    "Epochs increase with technology. Army strength is HP times attack. Ready is a subset available for "
    "a ground attack. Press and sweep strengths estimate actual dispatches. Raid counts committed "
    "troops. Threat is enemy strength near home. "
    "Hurt indicates a worker hit within 30 seconds. Seen enemy figures may be stale or incomplete. "
    "Town defense estimates nearby buildings at one quarter HP times attack. Distances are in tiles, "
    "-1 means no suitable destination. Exposed worker is 1 for a worker target. Local defenses and "
    "retreat checks stay active. Choose only among the offered actions."
)


def digest(obj):
    return hashlib.sha256(json.dumps(obj, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def position(state, choices):
    """Project an allowlist of integers. No files, player identifiers, chat or outcome data."""
    if (not isinstance(state, dict) or state.keys() != FIELDS or
            any(type(v) is not int or not -1 <= v < 2**31 for v in state.values())):
        raise ValueError("invalid Classic decision fields")
    if (not isinstance(choices, list) or not choices or choices[0] != "classic"
            or choices != [k for k in CHOICES if k in choices]):
        raise ValueError("invalid alternatives")
    packet = dict(schema=1, state=state, choices=choices)
    return dict(packet, id=digest(packet))


def validate(packet):
    if not isinstance(packet, dict) or packet != position(packet.get("state"), packet.get("choices")):
        raise ValueError("unexpected or modified decision packet")


def scripted(packet):
    validate(packet)
    s, actions = packet["state"], packet["choices"]
    if s["hurt"] or s["threat"]:
        return "reserve" if "reserve" in actions else "classic"
    if ("press" in actions and s["epoch"] >= s["enemy_epoch"] and
            s["press_strength"] >= 2 * s["seen_strength"] + s["town_defense"]):
        return "press"
    if "sweep" in actions and s["strength"] > 2 * s["seen_strength"]:
        return "sweep"
    return "classic"


def model_name(value):
    if not isinstance(value, str) or not re.fullmatch(r"[\w./:-]{1,128}", value, re.ASCII):
        raise ValueError("invalid model name")
    return value


def request_body(packet, model):
    validate(packet)
    return dict(model=model_name(model), state=packet["state"],
                questions=dict(plan=dict(type="choice", instructions=QUESTION,
                                         criteria={k: CHOICES[k] for k in packet["choices"]})))


class ServiceError(ValueError):
    def __init__(self, status):
        super().__init__(f"TypeSafe HTTP {status}")
        self.status = status


def call(body=None, *, key_file=None):
    """One bounded HTTPS request to the documented host. Never follow redirects or log a response body."""
    key = (os.environ.get("TYPESAFE_API_KEY", "") if key_file is None else
           key_file.expanduser().read_text(encoding="ascii")).strip()
    if not key or not all("!" <= c <= "~" for c in key):
        raise ValueError("missing or malformed TypeSafe credential")
    conn = http.client.HTTPSConnection(HOST, timeout=10)
    try:
        headers = {"Authorization": "Bearer " + key, "Content-Type": "application/json"}
        if body is None:
            conn.request("GET", "/v1/models", headers=headers)
        else:
            conn.request("POST", "/v1/systemone", body=json.dumps(body).encode(), headers=headers)
        response = conn.getresponse()
        if response.status != 200:
            raise ServiceError(response.status)
        raw = response.read(65537)
        if len(raw) > 65536 or key.encode() in raw:
            raise ValueError("invalid TypeSafe response")
        return json.loads(raw)
    finally:
        conn.close()


def probability(v):
    return type(v) in (int, float) and 0 <= v <= 1


def decode(reply, actions):
    answer = reply["answers"]["plan"]
    choice, confidence, probs = answer["choice"], answer["confidence"], answer["probabilities"]
    if (answer["type"] != "choice" or choice not in actions or not probability(confidence)
            or not isinstance(probs, dict) or probs.keys() != set(actions)
            or not all(probability(v) for v in probs.values()) or not math.isclose(sum(probs.values()), 1, abs_tol=.01)
            or probs[choice] < max(probs.values())):
        raise ValueError("invalid choice or distribution")
    usage = {k: reply["usage"][k] for k in ("input_tokens", "output_tokens")}
    if not all(type(v) is int and v >= 0 for v in usage.values()):
        raise ValueError("invalid token counts")
    return dict(choice=choice, model=model_name(reply["model"]), usage=usage,
                confidence=confidence, probabilities=probs)


def choose(packet, model=MODEL, *, live=False, key_file=None):
    body = request_body(packet, model)
    record = dict(id=packet["id"], schema=1, request_sha256=digest(body), requested_model=model)
    if not live:
        return dict(record, source="scripted", choice=scripted(packet))
    if len(packet["choices"]) < 2:
        return dict(record, source="only_choice", choice="classic")
    started = time.monotonic()
    try:
        result = decode(call(body, key_file=key_file), packet["choices"])
    except (OSError, http.client.HTTPException, ValueError, TypeError, KeyError) as err:
        # A failed or absent service may only preserve the original plan.
        result = dict(choice="classic", error=type(err).__name__)
        if isinstance(err, ServiceError):
            result["http_status"] = err.status
    return dict(record, source="fallback" if "error" in result else "jev",
                elapsed_ms=round((time.monotonic() - started) * 1000), **result)


def replay(packet, record):
    body = request_body(packet, record["requested_model"])
    if (record["id"] != packet["id"] or record["schema"] != 1 or record["request_sha256"] != digest(body)
            or record["choice"] not in packet["choices"]):
        raise ValueError("choice does not match this position or request")
    source = record["source"]
    if source == "jev":
        answer = dict(type="choice", choice=record["choice"], confidence=record["confidence"],
                      probabilities=record["probabilities"])
        decode(dict(answers=dict(plan=answer), model=record["model"], usage=record["usage"]), packet["choices"])
    elif source == "scripted":
        if record["choice"] != scripted(packet):
            raise ValueError("scripted choice changed")
    elif source not in ("fallback", "only_choice") or record["choice"] != "classic":
        raise ValueError("invalid recorded source or fallback")
    return record["choice"]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("command", choices=("models", "preview", "choose", "replay"))
    parser.add_argument("positions", type=Path, nargs="?")
    parser.add_argument("--index", type=int, default=0)
    parser.add_argument("--model", default=MODEL)
    parser.add_argument("--record", type=Path, help="new file for choose, existing file for replay")
    parser.add_argument("--live", action="store_true", help="allow one API request for models or choose")
    parser.add_argument("--key-file", type=Path, help="private token file issued by TypeSafe for api.typesafe.ai")
    args = parser.parse_args()
    if args.live and args.command not in ("models", "choose"):
        parser.error("only models and choose support --live")
    if args.key_file and not args.live:
        parser.error("--key-file requires --live")
    if args.command == "models":
        if not args.live:
            parser.error("model discovery requires --live")
        try:
            result = [model_name(item["name"]) for item in call(key_file=args.key_file)["models"]]
        except ServiceError as err:
            parser.error(f"model discovery failed ({err})")
        except (OSError, http.client.HTTPException, ValueError, TypeError, KeyError) as err:
            parser.error(f"model discovery failed ({type(err).__name__}), check credentials and connectivity")
    else:
        if not args.positions or args.index < 0:
            parser.error("supply a positions file and a nonnegative index")
        packets = json.loads(args.positions.read_text())
        if not isinstance(packets, list) or args.index >= len(packets):
            parser.error("no such decision")
        packet = packets[args.index]
        if args.command == "preview":
            result = request_body(packet, args.model)
        elif not args.record:
            parser.error("choose and replay require --record")
        elif args.command == "choose":
            validate(packet)
            model_name(args.model)
            with args.record.open("x") as stream:
                result = choose(packet, args.model, live=args.live, key_file=args.key_file)
                stream.write(json.dumps(result, indent=2) + "\n")
        else:
            result = replay(packet, json.loads(args.record.read_text()))
    print(json.dumps(result, indent=2))


if __name__ == "__main__":
    main()
