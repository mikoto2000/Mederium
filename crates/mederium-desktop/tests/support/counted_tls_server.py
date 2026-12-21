"""Fixed bounded loopback TLS replies. No model, remote DNS or external service."""
from pathlib import Path
import json
import socket
import ssl
import sys

directory = Path(sys.argv[1])
context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
context.minimum_version = ssl.TLSVersion.TLSv1_2
context.load_cert_chain(directory / "server.pem", directory / "server.key")
rounds = int(sys.argv[2]) if len(sys.argv) > 2 else 1
mode = sys.argv[3] if len(sys.argv) > 3 else "utterance"
assert mode in ("memory-traits-invalid", "utterance", "stamina-mixed", "stamina-mixed-bearer", "experiment-stamina-bearer", "stamina-product", "normal-turn", "normal-invalid", "memory-known", "memory-unknown", "probe-known", "probe-unknown", "probe-overrun", "probe-cap", "memory-cycle", "normal-oversized", "memory-pressure", "stamina-retry", "memory-recovery", "memory-recovery-unknown", "memory-recovery-cycle")
assert 1 <= rounds <= (40 if mode == "memory-pressure" else 8 if mode in ("memory-cycle", "memory-pressure", "memory-recovery-cycle") else 3)
completed = 0
normal_decisions = 0
common = None
with socket.socket() as listener:
    listener.bind(("127.0.0.1", 443))
    listener.listen(2)
    listener.settimeout(8)
    print("READY", flush=True)
    paths = (None,) * (rounds * 2) if mode in ("memory-cycle", "memory-pressure", "memory-recovery-cycle") else ("/v1/responses/input_tokens", "/v1/responses") * rounds
    if mode in ("stamina-product", "memory-traits-invalid"):
        paths = ("/v1/responses",) * rounds
    if mode in ("normal-turn", "normal-invalid"):
        paths = ("/v1/responses/input_tokens",) + ("/v1/responses",) * rounds
    if mode == "stamina-retry":
        paths = ("/v1/responses/input_tokens", "/v1/responses") * 2 + ("/v1/responses",)
    if mode == "memory-cycle":
        paths = (None,) * 12
    if mode == "memory-recovery-cycle":
        paths = (None,) * 5
    if mode in ("memory-recovery", "memory-recovery-unknown"):
        paths = ("/v1/responses",)
    if mode == "probe-cap":
        paths = ("/v1/responses/input_tokens",)
    if mode == "normal-oversized":
        paths = ("/v1/responses/input_tokens", "/v1/responses")
    for expected_path in paths:
        connection, _ = listener.accept()
        connection.settimeout(5)
        with context.wrap_socket(connection, server_side=True) as stream:
            received = b""
            while b"\r\n\r\n" not in received:
                block = stream.recv(4096)
                if not block or len(received) + len(block) > 65536:
                    raise OSError("bounded fixture header")
                received += block
            headers, body = received.split(b"\r\n\r\n", 1)
            if mode in ("stamina-mixed-bearer", "experiment-stamina-bearer"):
                authorization = [h.split(b":", 1)[1].strip() for h in headers.split(b"\r\n")[1:] if h.lower().startswith(b"authorization:")]
                assert authorization == ([b"Bearer DUMMY-G2-BEARER-FIXTURE"] if completed == 0 else [])
            request_line = headers.split(b"\r\n", 1)[0]
            path = request_line.split(b" ")[1].decode()
            assert path in ("/v1/responses/input_tokens", "/v1/responses")
            assert expected_path is None or path == expected_path
            assert request_line == f"POST {path} HTTP/1.1".encode()
            length = int(next(h.split(b":", 1)[1] for h in headers.split(b"\r\n")[1:] if h.lower().startswith(b"content-length:")))
            assert 0 < length < 65536
            while len(body) < length:
                block = stream.recv(length - len(body))
                if not block:
                    raise OSError("bounded fixture body")
                body += block
            value = json.loads(body)
            current = {name: value[name] for name in ("model", "input", "truncation")}
            input_quantity = len(json.dumps(value["input"], ensure_ascii=False, separators=(",", ":")).encode())
            if mode == "memory-pressure":
                input_quantity = (input_quantity + 3) // 4
            if path.endswith("input_tokens"):
                common = current
                assert set(value) == {"model", "input", "truncation"}
                reply = {"object": "response.input_tokens", "input_tokens": input_quantity if mode in ("memory-cycle", "memory-pressure", "memory-recovery-cycle") else 37}
            else:
                exact_frame = mode not in ("memory-traits-invalid", "stamina-product", "memory-recovery", "memory-recovery-unknown", "memory-recovery-cycle", "memory-cycle", "memory-pressure")
                legacy_call = not (mode in ("normal-turn", "normal-invalid") and completed > 0 or mode == "stamina-retry" and completed == 2)
                if exact_frame and legacy_call:
                    assert current == common
                assert value["max_output_tokens"] == (512 if mode in ("memory-traits-invalid", "memory-cycle", "memory-pressure", "memory-recovery", "memory-recovery-unknown", "memory-recovery-cycle") else 16)
                assert value["store"] is False and value["stream"] is False
                assert value["service_tier"] == "default"
                reply = {"status": "completed", "service_tier": "default", "output": [{"type": "message", "role": "assistant", "status": "completed", "content": [{"type": "output_text", "text": "架空の庭です。"}]}], "usage": {"input_tokens": 37, "input_tokens_details": {"cached_tokens": 0, "cache_write_tokens": 0}, "output_tokens": 3, "output_tokens_details": {"reasoning_tokens": 0}, "total_tokens": 40}}
            if mode == "memory-traits-invalid":
                assert "reasoning" not in value and "own SOUL" in value["input"][1]["content"]
                assert "WORLD must not enter stamina" not in value["input"][1]["content"]
                reply["output"][0]["content"][0]["text"] = '{"shortTermMemory":{"level":3,"basis":"supported"},"longTermMemory":{"level":3,"basis":"fixture_not_a_basis"}}'
            if mode in ("memory-recovery", "memory-recovery-unknown") and not path.endswith("input_tokens"):
                reply["output"][0]["content"][0]["text"] = "私は庭で静かに過ごした。"
                if mode == "memory-recovery-unknown":
                    del reply["usage"]["output_tokens"]
                    del reply["usage"]["output_tokens_details"]
                    del reply["usage"]["total_tokens"]
            if mode == "probe-unknown" and not path.endswith("input_tokens"):
                del reply["usage"]["output_tokens"]
                del reply["usage"]["output_tokens_details"]
                del reply["usage"]["total_tokens"]
            if mode == "probe-overrun" and not path.endswith("input_tokens"):
                reply["usage"]["input_tokens"] = 900
                reply["usage"]["output_tokens"] = 300
                reply["usage"]["total_tokens"] = 1200
            if mode == "stamina-retry" and not path.endswith("input_tokens"):
                if completed == 0:
                    reply["output"][0]["content"][0]["text"] = "not a stamina assessment"
                    del reply["usage"]["output_tokens"]
                    del reply["usage"]["output_tokens_details"]
                    del reply["usage"]["total_tokens"]
                elif completed == 2:
                    reply["output"][0]["content"][0]["text"] = json.dumps({"staminaLevel": 3, "reason": "標準"}, ensure_ascii=False)
                completed += 1
            if mode in ("stamina-mixed", "stamina-mixed-bearer", "experiment-stamina-bearer", "stamina-product") and not path.endswith("input_tokens"):
                reply["output"][0]["content"][0]["text"] = json.dumps({"staminaLevel": 3, "reason": "標準"}, ensure_ascii=False)
                if completed == 1:
                    del reply["usage"]["output_tokens"]
                    del reply["usage"]["output_tokens_details"]
                    del reply["usage"]["total_tokens"]
                if completed == 2:
                    reply["usage"]["input_tokens"] = 900
                    reply["usage"]["output_tokens"] = 300
                    reply["usage"]["total_tokens"] = 1200
                completed += 1
            if mode in ("normal-turn", "normal-invalid") and not path.endswith("input_tokens") and completed > 0:
                assert [message["role"] for message in value["input"]] == ["system", "user"]
                user = json.loads(value["input"][1]["content"])
                keys = ["name", "soul", "world", "place", "currentActivity", "experiences", "ownDecision", "participants"]
                if list(user) != keys:
                    print("TURN_USER_ORDER_MISMATCH: " + ",".join(user), flush=True)
                    # End immediately so the client can report the wire regression.
                    sys.exit(1)
                assert user["name"] == "resident" and user["place"] == "public place"
                if completed == 1:
                    assert user["ownDecision"] is None
                else:
                    assert user["ownDecision"] == {"wantsToSpeak": True, "speakingDesire": 100, "reason": "ひと休み"}
            if mode in ("normal-turn", "normal-invalid", "normal-oversized") and not path.endswith("input_tokens"):
                if completed == 0:
                    text = json.dumps({"staminaLevel": 3, "reason": "標準"}, ensure_ascii=False)
                elif completed == 1:
                    decision = {"wantsToSpeak": True, "speakingDesire": 100, "reason": "ひと休み", "currentActivity": "椅子で休む", "activityKind": "REST"}
                    if mode == "normal-invalid":
                        del decision["activityKind"]
                    text = json.dumps(decision, ensure_ascii=False)
                else:
                    text = "resident：架空の庭です。"
                reply["output"][0]["content"][0]["text"] = text
                completed += 1
            if mode in ("memory-known", "memory-unknown") and not path.endswith("input_tokens"):
                reply["output"][0]["content"][0]["text"] = json.dumps({"staminaLevel": 3, "reason": "標準"}, ensure_ascii=False) if completed == 0 else "私は庭で静かに過ごした。"
                if completed == 1 and mode == "memory-unknown":
                    del reply["usage"]["output_tokens"]
                    del reply["usage"]["output_tokens_details"]
                    del reply["usage"]["total_tokens"]
                completed += 1
            if mode in ("memory-cycle", "memory-pressure", "memory-recovery-cycle") and not path.endswith("input_tokens"):
                if mode in ("memory-cycle", "memory-pressure", "memory-recovery-cycle") and "wantsToSpeak" in value["input"][0]["content"]:
                    if mode == "memory-pressure":
                        decision_input = value["input"][1]["content"]
                        assert "r6-marker-" in decision_input and "r6-private-" not in decision_input
                    normal_decisions += 1
                    reply["output"][0]["content"][0]["text"] = json.dumps({"wantsToSpeak": False, "speakingDesire": 0, "reason": "庭を眺めている", "currentActivity": None, "activityKind": None}, ensure_ascii=False)
                else:
                    source = json.loads(value["input"][1]["content"])
                    if mode == "memory-pressure":
                        assert isinstance(source, list) and source
                        assert all(set(row) == {"id", "text"} for row in source)
                        assert len({row["id"] for row in source}) == len(source)
                        texts = "\n".join(row["text"] for row in source)
                        owners = [i for i in range(2) if f"r6-marker-{i}" in texts]
                        assert len(owners) == 1
                        assert f"r6-private-{1 - owners[0]}-" not in texts
                        reply["output"][0]["content"][0]["text"] = json.dumps(
                            {"items": [{"id": row["id"], "importance": 3} for row in source]}
                        )
                    else:
                        assert "memoryMeter" not in json.loads(source["ownMemorySource"])
                        reply["output"][0]["content"][0]["text"] = "私は庭で静かに過ごした。"
                reply["usage"]["input_tokens"] = input_quantity
                reply["usage"]["total_tokens"] = input_quantity + 3
            encoded = json.dumps(reply, ensure_ascii=False).encode()
            stream.sendall(f"HTTP/1.1 200 OK\r\nContent-Length: {len(encoded)}\r\nConnection: close\r\n\r\n".encode() + encoded)
            print("REQUEST_OK", flush=True)
            if mode == "memory-pressure" and normal_decisions == 2:
                break
