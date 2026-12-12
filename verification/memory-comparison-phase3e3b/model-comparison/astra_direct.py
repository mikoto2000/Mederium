"""Independent, fixed-material Astra experiment. No Mederium runtime access."""
import argparse
from datetime import datetime, timezone
import http.client
import json
import os
from pathlib import Path
import ssl
import subprocess
import sys
import time

from fixed_fixture import extract, reconstruct
from preflight import ASTRA, SYSTEM, V3, compact, digest, disposition, get_json, wire_digest

HOST = "api.openai.com"
ENDPOINTS = {"model": f"/v1/models/{ASTRA}", "count": "/v1/responses/input_tokens",
             "generate": "/v1/responses"}
MAX_INPUT, MAX_OUTPUT, MAX_GENERATIONS = 50_000, 8_000, 9
MAX_COUNTS = 2 * MAX_GENERATIONS
BUDGET = 10_000_000  # micro-USD
MAX_COST = 20 * MAX_INPUT + 40 * MAX_OUTPUT  # both cache-write durations covered
MAX_TIME, IO_TIMEOUT = 10_800, 500
MAX_BODY = 2 * 1024 * 1024
FIXTURES = ("P1", "P2", "P3")
WIRE_SHA = {
    "P1": "36c0cb7844c48b88f85f6dcf2427d67e76049b65922a670958a97cd15edbebf3",
    "P2": "8bf99fa27db3392c1b396b8290816cc21c434c8d99152ec29bf5ef1e0e6c0569",
    "P3": "f4b7954738291374f5eb647ea56a3893343031110466867c613347613f14dcff",
}
QUOTA_CODES = {"insufficient_quota", "billing_hard_limit_reached", "credit_balance_exhausted",
               "api_key_spend_limit_exceeded", "project_spend_limit_exceeded",
               "organization_usage_limit_exceeded"}
ERROR_CODES = QUOTA_CODES | {"rate_limit_exceeded", "server_overloaded", "invalid_api_key",
                            "model_not_found", "requests", "tokens"}


class Stop(Exception):
    """Safe, fixed diagnostic only."""


def freeze_wires(root):
    system = get_json(root / V3 / "p1-v1-dry/fixed-wire.json")["input"][0]["content"]
    expected = get_json(Path(__file__).with_name("materials.json"))
    wires = {}
    for name in FIXTURES:
        draft = reconstruct(extract(root, name), system)
        if draft is None:
            raise Stop("fixture_not_due")
        wire = draft | {"model": ASTRA, "reasoning": {"effort": "low"}}
        if (disposition(wire) != "ready" or digest(system) != SYSTEM
                or wire_digest(wire) != expected[name]["normalized_input_sha256"]
                or digest(compact(wire)) != WIRE_SHA[name]):
            raise Stop("fixed_wire_mismatch")
        wires[name] = wire
    return wires


def write_new(path, value):
    with path.open("x", encoding="utf-8", newline="\n") as stream:
        json.dump(value, stream, ensure_ascii=False, indent=2)
        stream.write("\n")
        stream.flush()
        os.fsync(stream.fileno())


def now():
    return datetime.now(timezone.utc).isoformat(timespec="milliseconds")


def wire_io(kind):
    """Single request per process. HTTPSConnection never follows a redirect."""
    key = os.environ.get("OPENAI_API_KEY")
    if not key or key.strip() != key:
        return 2
    body = sys.stdin.buffer.read(MAX_BODY + 1)
    if len(body) > MAX_BODY or key.encode() in body:
        return 2
    if kind == "generate":
        from hashlib import sha256
        if sha256(body).hexdigest() not in WIRE_SHA.values():
            return 2
    connection = http.client.HTTPSConnection(HOST, timeout=IO_TIMEOUT,
                                               context=ssl.create_default_context())
    try:
        connection.request("GET" if kind == "model" else "POST", ENDPOINTS[kind],
                           None if kind == "model" else body,
                           {"Authorization": "Bearer " + key, "Content-Type": "application/json",
                            "Connection": "close"})
        with connection.getresponse() as reply:
            if reply.status != 200:
                record = {"http_status": reply.status}
                try:
                    error = json.loads(reply.read(8192)).get("error", {})
                    for field in ("type", "code"):
                        value = error.get(field)
                        if isinstance(value, str) and value in ERROR_CODES:
                            record["error_" + field] = value
                except (ValueError, AttributeError):
                    pass
                retry = reply.getheader("retry-after", "")
                if retry.isascii() and retry.isdecimal() and len(retry) < 6:
                    record["retryAfterSeconds"] = int(retry)
                print(json.dumps(record))
                return 0
            raw = reply.read(MAX_BODY + 1)
        if len(raw) > MAX_BODY or key.encode() in raw:
            return 2
        sys.stdout.buffer.write(raw)
        return 0
    except (ValueError, OSError, http.client.HTTPException):
        return 2
    finally:
        connection.close()


def io(kind, body, remaining):
    try:
        process = subprocess.run([sys.executable, "-B", "-E", str(Path(__file__).resolve()),
                                  "--wire", kind], input=body, capture_output=True,
                                 timeout=min(IO_TIMEOUT, remaining), check=False)
        if process.returncode or len(process.stdout) > MAX_BODY:
            raise Stop("transport_error_or_oversize")
        result = json.loads(process.stdout)
        if not isinstance(result, dict):
            raise Stop("malformed_envelope")
        return result
    except subprocess.TimeoutExpired:
        raise Stop("timeout") from None
    except (ValueError, OSError):
        raise Stop("transport_error_or_oversize") from None


def usage_of(reply, expected_input):
    raw = reply.get("usage")
    if not isinstance(raw, dict):
        return None
    numbers = [raw.get(k) for k in ("input_tokens", "output_tokens", "total_tokens")]
    if any(type(n) is not int or n < 0 for n in numbers):
        return None
    i, o, total = numbers
    if i != expected_input or not 0 < i <= MAX_INPUT or o > MAX_OUTPUT or total != i + o:
        return None
    detail = raw.get("output_tokens_details")
    reason = detail.get("reasoning_tokens") if isinstance(detail, dict) else None
    if reason is not None and (type(reason) is not int or not 0 <= reason <= o):
        return None
    return {"input": i, "output": o, "total": total, "reasoning": reason,
            "cost_upper_micro_usd": 20 * i + 40 * o}


def candidate(reply):
    """Single completed assistant output_text, mirroring responses_result."""
    status = reply.get("status")
    if status == "incomplete" or reply.get("incomplete_details") is not None:
        return "truncated", None
    if status != "completed":
        return "missing" if status in ("failed", "cancelled") else "unsupported", None
    output = reply.get("output")
    if not isinstance(output, list) or not 1 <= len(output) <= 8:
        return "malformed", None
    if any(not isinstance(item, dict) or not isinstance(item.get("type"), str)
           for item in output):
        return "malformed", None
    messages = [item for item in output if item["type"] != "reasoning"]
    if not messages:
        return "missing", None
    if any(item["type"] in ("function_call", "custom_tool_call") for item in messages):
        return "tool_requested", None
    if len(messages) != 1 or (messages[0].get("type"), messages[0].get("role")) != ("message", "assistant"):
        return "unsupported", None
    message = messages[0]
    if message.get("status") != "completed":
        return "truncated", None
    content = message.get("content")
    if content is None:
        return "empty", None
    if not isinstance(content, list) or any(not isinstance(part, dict)
                                            or not isinstance(part.get("type"), str)
                                            for part in content):
        return "malformed", None
    if len(content) != 1:
        return "unsupported", None
    part = content[0]
    if part["type"] == "refusal":
        return "refused", None
    if part["type"] != "output_text":
        return "unsupported", None
    text = part.get("text")
    if text is not None and not isinstance(text, str):
        return "malformed", None
    if not text or not text.strip():
        return "empty", None
    return "accepted", text


class Cohort:
    def __init__(self, output, send=io):
        self.output, self.send = output, send
        self.deadline = time.monotonic() + MAX_TIME
        self.generation_count = self.count_calls = self.held = self.spent = 0
        self.active_slot = None

    def request(self, kind, payload=None):
        remaining = self.deadline - time.monotonic()
        if remaining < IO_TIMEOUT:
            raise Stop("deadline")
        if kind == "count":
            if self.count_calls >= MAX_COUNTS:
                raise Stop("count_limit")
            self.count_calls += 1
        raw = b"" if payload is None else compact(payload).encode()
        reply = self.send(kind, raw, remaining)
        if "http_status" in reply:
            name = self.active_slot or "setup"
            write_new(self.output / f"{name}-{kind}-error.json", reply)
            if reply.get("error_type") in QUOTA_CODES or reply.get("error_code") in QUOTA_CODES:
                raise Stop("insufficient_quota")
            raise Stop(f"http_{reply['http_status']}" if type(reply["http_status"]) is int else "http_error")
        return reply

    def count(self, input_parts):
        response = self.request("count", {"model": ASTRA, "input": input_parts,
                                         "truncation": "disabled", "reasoning": {"effort": "low"}})
        count = response.get("input_tokens")
        if (response.get("object") != "response.input_tokens"
                or type(count) is not int or not 0 < count <= MAX_INPUT):
            raise Stop("invalid_or_oversize_input_count")
        return count

    def attempt(self, slot, name, wire):
        self.active_slot = slot
        input_count = self.count(wire["input"])
        if self.generation_count >= MAX_GENERATIONS:
            raise Stop("generation_limit")
        if self.spent + self.held + MAX_COST > BUDGET:
            raise Stop("budget")
        if self.deadline - time.monotonic() < IO_TIMEOUT:
            raise Stop("deadline")
        intent = {"slot": slot, "fixture": name, "modelRequested": ASTRA, "submittedAtUtc": now(),
                  "normalizedInputSha256": wire_digest(wire), "wireSha256": digest(compact(wire)),
                  "inputCount": input_count, "heldMicroUsd": MAX_COST}
        write_new(self.output / f"{slot}-intent.json", intent)
        self.held += MAX_COST
        self.generation_count += 1
        start = time.monotonic()
        reply = self.request("generate", wire)
        seconds = time.monotonic() - start
        usage = usage_of(reply, input_count)
        if usage is not None and reply.get("service_tier") == "default":
            self.held -= MAX_COST
            self.spent += usage["cost_upper_micro_usd"]
        else:
            usage = None
        contract, text = candidate(reply)
        units = (len(text.encode()) + 3) // 4 if text is not None else None
        result = intent | {
            "returnedAtUtc": now(), "modelReported": reply.get("model"), "serviceTier": reply.get("service_tier"),
            "responseId": reply.get("id"), "status": reply.get("status"), "incomplete": reply.get("incomplete_details"),
            "seconds": round(seconds, 3), "outputContract": contract, "capacityUnits": units,
            "withinCapacity": units is not None and units <= 4000,
            "withinTarget": units is not None and units <= 3600,
            "usage": usage, "candidateMeterTokens": None,
        }
        if text is not None:
            write_new(self.output / f"{slot}-candidate.json", {"text": text, "sha256": digest(text)})
        try:
            if usage is None:
                raise Stop("usage_or_tier_unconfirmed")
            if not isinstance(reply.get("model"), str) or not reply["model"].startswith(ASTRA):
                raise Stop("model_mismatch")
            if text is not None:
                meter = {"memoryMeter": "memory-meter-v1", "text": text}
                parts = [wire["input"][0], {"role": "user",
                                           "content": compact({"ownMemorySource": compact(meter, sort=True)})}]
                measured = self.count(parts)
                result["candidateMeterTokens"] = measured
                result["meterWithinOutputLimit"] = measured <= MAX_OUTPUT
            else:
                result["meterWithinOutputLimit"] = None
        finally:
            write_new(self.output / f"{slot}-result.json", result)

    def run(self, wires, resume=False, quota_resume=False):
        status = "completed"
        try:
            if quota_resume:
                self.resume_quota_stop(wires)
            elif resume:
                self.resume_initial_429(wires)
            else:
                model = self.request("model")
                if model.get("id") != ASTRA or model.get("object") != "model":
                    raise Stop("model_unavailable")
                write_new(self.output / "model.json", {"observedAtUtc": now(),
                         **{key: model.get(key) for key in ("id", "object", "created", "owned_by")}})
            for repeat in range(1, 4):
                for name in FIXTURES:
                    if repeat == 1 and ((quota_resume and name in ("P1", "P2"))
                                        or (resume and name == "P1")):
                        continue
                    self.attempt(f"{name}-{repeat}", name, wires[name])
        except Stop as error:
            status = str(error)
        finally:
            receipt = ("cohort-quota-resume.json" if quota_resume else
                       "cohort-resume.json" if resume else "cohort.json")
            write_new(self.output / receipt,
                      {"status": status, "generations": self.generation_count, "counts": self.count_calls,
                       "heldMicroUsd": self.held, "knownCostUpperMicroUsd": self.spent})
        return status == "completed"

    def resume_initial_429(self, wires):
        old = get_json(self.output / "cohort.json")
        intent = get_json(self.output / "P1-1-intent.json")
        model = get_json(self.output / "model.json")
        error_path = self.output / "P1-1-generate-error.json"
        error = get_json(error_path) if error_path.exists() else {}
        if (old != {"status": "http_429", "generations": 1, "counts": 1,
                    "heldMicroUsd": MAX_COST, "knownCostUpperMicroUsd": 0}
                or model.get("id") != ASTRA
                or error.get("error_type") in QUOTA_CODES or error.get("error_code") in QUOTA_CODES
                or list(self.output.glob("*-intent.json")) != [self.output / "P1-1-intent.json"]
                or intent.get("wireSha256") != digest(compact(wires["P1"]))):
            raise Stop("resume_evidence_mismatch")
        elapsed = (datetime.now(timezone.utc) - datetime.fromisoformat(model["observedAtUtc"])).total_seconds()
        if not max(60, error.get("retryAfterSeconds", 0)) <= elapsed <= MAX_TIME - IO_TIMEOUT:
            raise Stop("resume_time_window")
        write_new(self.output / "resume-intent.json", {"after": "P1-1", "firstNewSlot": "P2-1",
                                                        "atUtc": now()})
        self.deadline -= elapsed
        self.generation_count, self.count_calls, self.held = 1, 1, MAX_COST


    def resume_quota_stop(self, wires):
        """Explicit operator continuation, preserving the original budget and slots."""
        old = get_json(self.output / "cohort-resume.json")
        error = get_json(self.output / "P2-1-generate-error.json")
        model = get_json(self.output / "model.json")
        previous = get_json(self.output / "resume-intent.json")
        slots = ("P1-1", "P2-1")
        expected_files = {f"{slot}-intent.json" for slot in slots} | {"resume-intent.json"}
        if (old != {"status": "http_429", "generations": 2, "counts": 2,
                    "heldMicroUsd": 2 * MAX_COST, "knownCostUpperMicroUsd": 0}
                or error.get("http_status") != 429
                or error.get("error_type") != "insufficient_quota"
                or model.get("id") != ASTRA or previous.get("firstNewSlot") != "P2-1"
                or {path.name for path in self.output.glob("*-intent.json")} != expected_files
                or next(self.output.glob("*-result.json"), None) is not None):
            raise Stop("resume_evidence_mismatch")
        for slot in slots:
            intent = get_json(self.output / f"{slot}-intent.json")
            fixture = slot.split("-", 1)[0]
            if (intent.get("slot") != slot or intent.get("fixture") != fixture
                    or intent.get("heldMicroUsd") != MAX_COST
                    or intent.get("wireSha256") != digest(compact(wires[fixture]))):
                raise Stop("resume_evidence_mismatch")
        elapsed = (datetime.now(timezone.utc) - datetime.fromisoformat(model["observedAtUtc"])).total_seconds()
        if not 0 <= elapsed <= MAX_TIME - IO_TIMEOUT:
            raise Stop("resume_time_window")
        write_new(self.output / "quota-resume-intent.json",
                  {"after": "P2-1", "firstNewSlot": "P3-1", "atUtc": now()})
        self.deadline -= elapsed
        self.generation_count, self.count_calls, self.held = 2, 2, 2 * MAX_COST


def main():
    if len(sys.argv) == 3 and sys.argv[1] == "--wire" and sys.argv[2] in ENDPOINTS:
        return wire_io(sys.argv[2])
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("output", type=Path, nargs="?")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--resume-initial-429", action="store_true")
    mode.add_argument("--resume-quota-stop", action="store_true")
    args = parser.parse_args()
    wires = freeze_wires(args.root)
    print(json.dumps({name: wire_digest(wire) for name, wire in wires.items()}), flush=True)
    if args.output is None:
        return 0
    output = args.output.resolve()
    if output.parent != args.root.resolve() or not output.name.startswith("p3e-3b-e3b-direct-"):
        raise Stop("output_outside_experiment")
    if not os.environ.get("OPENAI_API_KEY"):
        raise Stop("credential_unavailable")
    if args.resume_quota_stop:
        if ((output / "quota-resume-intent.json").exists()
                or (output / "cohort-quota-resume.json").exists()):
            raise Stop("resume_already_used")
    elif args.resume_initial_429:
        if (output / "resume-intent.json").exists():
            raise Stop("resume_already_used")
    else:
        output.mkdir()
    return 0 if Cohort(output).run(wires, args.resume_initial_429, args.resume_quota_stop) else 1


if __name__ == "__main__":
    try:
        sys.exit(main())
    except Stop as error:
        print(str(error), file=sys.stderr)
        sys.exit(2)
