"""TLS Responses fixture bound to an ephemeral literal loopback address."""
import json
import ssl
import subprocess
import threading
from contextlib import contextmanager
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

H1_SYSTEM = (Path(__file__).resolve().parents[2]
             / "crates/mederium-desktop/src/memory/h1_prompt.txt").read_bytes().decode("utf8")


@contextmanager
def responses_server(root, usage_mode="complete", purpose_log=None):
    openssl = Path("C:/Program Files/Git/usr/bin/openssl.exe")
    def cert(*args):
        subprocess.run([openssl, *args], cwd=root, check=True, capture_output=True)
    cert("req", "-x509", "-newkey", "rsa:2048", "-noenc", "-keyout", "ca.key", "-out", "ca.pem",
         "-days", "2", "-subj", "/CN=Mederium loopback test CA", "-addext", "basicConstraints=critical,CA:TRUE",
         "-addext", "keyUsage=critical,keyCertSign,cRLSign")
    cert("req", "-new", "-newkey", "rsa:2048", "-noenc", "-keyout", "server.key", "-out", "server.csr",
         "-subj", "/CN=127.0.0.1")
    (root / "extensions.txt").write_text("subjectAltName=IP:127.0.0.1\nbasicConstraints=critical,CA:FALSE\n"
                                         "keyUsage=critical,digitalSignature,keyEncipherment\nextendedKeyUsage=serverAuth\n")
    cert("x509", "-req", "-in", "server.csr", "-CA", "ca.pem", "-CAkey", "ca.key", "-CAcreateserial",
         "-out", "server.pem", "-days", "2", "-extfile", "extensions.txt")
    calls = []

    class Handler(BaseHTTPRequestHandler):
        def log_message(self, *_):
            pass

        def do_POST(self):
            wire = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
            content = wire["input"][1]["content"]
            own = {} if content == "こんにちは。" else json.loads(content)
            calls.append((self.path, self.headers.get("Authorization") == "Bearer DUMMY-HTTPS-ONLY", wire["model"]))
            h1 = wire["input"][0]["content"] == H1_SYSTEM
            if h1:
                assert isinstance(own, list) and own
                assert all(isinstance(row, dict) and set(row) == {"id", "text"}
                           and isinstance(row["id"], str) and isinstance(row["text"], str) for row in own)
            purpose = ("Summary" if h1 else "Probe" if not own else "MemoryTraits" if "shortTermMemory" in wire["input"][0]["content"] else "Stamina" if set(own) == {"soul"} else "Summary"
                       if "ownMemorySource" in own else "Utterance" if isinstance(own.get("ownDecision"),dict)
                       else "Decision")
            if purpose_log is not None:
                purpose_log.append((purpose,wire.get("reasoning")))
            if content == "こんにちは。":
                result = "こんにちは。"
            elif purpose == "MemoryTraits":
                level = 0 if usage_mode == "invalid-memory-traits" else 1
                result = {axis: {"level":level,"basis":"supported"} for axis in ("shortTermMemory","longTermMemory")}
                if usage_mode == "distinct-memory-traits" and own["soul"] == "合成・短期4長期2":
                    result["shortTermMemory"]["level"] = 4
                    result["longTermMemory"]["level"] = 2
            elif purpose == "Stamina":
                result = {"staminaLevel": 3, "reason": "合成"}
            elif purpose == "Summary":
                result = ({"items": [{"id": row["id"], "importance": 3} for row in own]}
                          if h1 else "庭を記憶した。")
            elif purpose == "Utterance":
                result = "庭がきれい。" * (180 if purpose_log is not None else 1)
            elif purpose_log is not None:
                result = {"wantsToSpeak":True,"speakingDesire":100,"reason":"共有",
                          "currentActivity":None,"activityKind":None}
            else:
                result = {"wantsToSpeak": False, "speakingDesire": 0, "reason": "静観",
                          "currentActivity": None, "activityKind": None}
            value = {"status": "completed", "service_tier": "default", "output": [
                {"type": "message", "role": "assistant", "status": "completed",
                 "content": [{"type": "output_text", "text": result if isinstance(result,str) else json.dumps(result, ensure_ascii=False)}]}],
                "usage": {"input_tokens": 37, "input_tokens_details": {"cached_tokens": 0, "cache_write_tokens": 0},
                          "output_tokens": 3, "output_tokens_details": {"reasoning_tokens": 0}, "total_tokens": 40}}
            if purpose == "Summary" and usage_mode == "violates-summary-none":
                value["usage"]["output_tokens_details"]["reasoning_tokens"] = 2
            if usage_mode == "missing":
                value.pop("usage")
            elif usage_mode == "output-only":
                value["usage"] = {"output_tokens": 3}
            data = json.dumps(value).encode()
            self.send_response(200)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(data)))
            self.end_headers()
            self.wfile.write(data)

    with ThreadingHTTPServer(("127.0.0.1", 0), Handler) as server:
        tls = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        tls.load_cert_chain(root / "server.pem", root / "server.key")
        server.socket = tls.wrap_socket(server.socket, server_side=True)
        thread = threading.Thread(target=server.serve_forever, daemon=True)
        thread.start()
        try:
            yield f"https://127.0.0.1:{server.server_port}/v1", (root / "ca.pem").read_text(), calls
        finally:
            server.shutdown()
            thread.join(5)
