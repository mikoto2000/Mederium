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
            print("HTTP_RECEIVED", flush=True)
            stream.sendall(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}")
    except (ssl.SSLError, OSError):
        print("HANDSHAKE_REJECTED", flush=True)
