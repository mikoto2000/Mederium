"""One loopback-only TLS fixture; never installed or called by the product."""
from pathlib import Path
import socket
import ssl
import sys

directory = Path(sys.argv[1])
context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
context.minimum_version = ssl.TLSVersion.TLSv1_2
context.load_cert_chain(directory / "server.pem", directory / "server.key")
with socket.socket() as listener:
    listener.bind(("127.0.0.1", 0))
    listener.listen(1)
    listener.settimeout(5)
    print(listener.getsockname()[1], flush=True)
    connection, _ = listener.accept()
    connection.settimeout(3)
    try:
        with context.wrap_socket(connection, server_side=True) as stream:
            request = b""
            while b"\r\n\r\n" not in request:
                block = stream.recv(4096)
                if not block or len(request) + len(block) > 8192:
                    raise OSError("fixture request incomplete")
                request += block
            mode = sys.argv[2] if len(sys.argv) > 2 else ""
            response = b"{}"
            if mode.startswith("experiment-guarded"):
                import json

                headers, body = request.split(b"\r\n\r\n", 1)
                fields = dict(line.lower().split(b": ", 1) for line in headers.split(b"\r\n")[1:])
                content_length = int(fields[b"content-length"])
                if content_length > 8192:
                    raise OSError("fixture request too large")
                while len(body) < content_length:
                    chunk = stream.recv(8192)
                    if not chunk:
                        raise OSError("fixture request body incomplete")
                    body += chunk
                endpoint = b"/v1/responses/input_tokens" if mode == "experiment-guarded-count" else b"/v1/responses"
                assert headers.startswith(b"POST " + endpoint + b" HTTP/1.1\r\n")
                assert fields.get(b"authorization") == b"bearer fixture-r10-synthetic"
                wire = json.loads(body)
                assert wire["model"] == "fixture"
                assert json.loads(wire["input"][1]["content"]) == {"ownMemorySource": "synthetic"}
            if mode.startswith("crash-"):
                (directory / "http-received").touch()
                if mode == "crash-sent":
                    stream.recv(1)
                    sys.exit(0)
            print("HTTP_RECEIVED", flush=True)
            if mode == "experiment-guarded-count":
                response = b'{"object":"response.input_tokens","input_tokens":11}'
            if mode == "experiment-guarded-cut":
                stream.sendall(b"HTTP/1.1 200 OK\r\nContent-Length: 1024\r\n\r\n{")
            elif mode == "experiment-guarded-timeout":
                stream.sendall(b"HTTP/1.1 200 OK\r\nContent-Length: 3\r\n\r\n{")
                # The client's body idle deadline closes the connection, which synchronizes this fixture.
                stream.recv(1)
            elif mode == "experiment-guarded-malformed":
                stream.sendall(b"HTTP/1.1 200 OK\r\nContent-Length: 1\r\n\r\n{")
            elif mode == "experiment-guarded-redirect":
                stream.sendall(b"HTTP/1.1 308 Permanent Redirect\r\n"
                               b"Location: https://redirect.invalid/v1/responses\r\n"
                               b"Content-Length: 0\r\nConnection: close\r\n\r\n")
            else:
                stream.sendall(b"HTTP/1.1 200 OK\r\nContent-Length: " + str(len(response)).encode("ascii")
                               + b"\r\nConnection: close\r\n\r\n" + response)
    except (ssl.SSLError, OSError):
        print("HANDSHAKE_REJECTED", flush=True)
