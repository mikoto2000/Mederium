"""Two fixed loopback TLS replies. No model, remote DNS or external service."""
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
assert 1 <= rounds <= 3
mode = sys.argv[3] if len(sys.argv) > 3 else "utterance"
assert mode in ("utterance", "stamina-mixed", "normal-turn", "normal-invalid", "memory-known", "memory-unknown")
completed = 0
common = None
with socket.socket() as listener:
    listener.bind(("127.0.0.1", 443))
    listener.listen(2)
    listener.settimeout(8)
    print("READY", flush=True)
    for path in ("/v1/responses/input_tokens", "/v1/responses") * rounds:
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
            assert headers.split(b"\r\n", 1)[0] == f"POST {path} HTTP/1.1".encode()
            length = int(next(h.split(b":", 1)[1] for h in headers.split(b"\r\n")[1:] if h.lower().startswith(b"content-length:")))
            assert 0 < length < 65536
            while len(body) < length:
                block = stream.recv(length - len(body))
                if not block:
                    raise OSError("bounded fixture body")
                body += block
            value = json.loads(body)
            current = {name: value[name] for name in ("model", "input", "truncation")}
            if path.endswith("input_tokens"):
                common = current
                assert set(value) == {"model", "input", "truncation"}
                reply = {"object": "response.input_tokens", "input_tokens": 37}
            else:
                assert current == common
                assert value["max_output_tokens"] == 16
                assert value["store"] is False and value["stream"] is False
                assert value["service_tier"] == "default"
                reply = {"status": "completed", "service_tier": "default", "output": [{"type": "message", "role": "assistant", "status": "completed", "content": [{"type": "output_text", "text": "架空の庭です。"}]}], "usage": {"input_tokens": 37, "input_tokens_details": {"cached_tokens": 0, "cache_write_tokens": 0}, "output_tokens": 3, "output_tokens_details": {"reasoning_tokens": 0}, "total_tokens": 40}}
            if mode == "stamina-mixed" and not path.endswith("input_tokens"):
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
            if mode in ("normal-turn", "normal-invalid") and not path.endswith("input_tokens"):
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
            encoded = json.dumps(reply, ensure_ascii=False).encode()
            stream.sendall(f"HTTP/1.1 200 OK\r\nContent-Length: {len(encoded)}\r\nConnection: close\r\n\r\n".encode() + encoded)
            print("REQUEST_OK", flush=True)
