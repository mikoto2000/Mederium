"""Bounded JSON Lines over pipes inherited by one child process."""

import queue
import re
import subprocess
import threading

from .core import HarnessError, canonical, read_json

MAX_LINE = 1024 * 1024
ERROR_CODE = re.compile(r"[A-Z][A-Za-z0-9]{0,63}\Z")


class Pipe:
    def __init__(self, command, timeout=15, *, scoped=False):
        self.command = command
        self.timeout = timeout
        self.requests = {}
        self.output = queue.Queue(16)
        self.input = queue.Queue(1)
        self.closing = threading.Event()
        self.startup_code = None
        self.scoped = scoped

    def __enter__(self):
        try:
            self.child = subprocess.Popen(self.command, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                          stderr=subprocess.PIPE, bufsize=-1, close_fds=True)
        except OSError:
            raise HarnessError("WorkerLaunchFailed") from None
        self.threads = [
            threading.Thread(target=target, daemon=True)
            for target in (self._read, self._write, self._drain)
        ]
        for thread in self.threads:
            thread.start()
        return self

    def __exit__(self, *_):
        self.closing.set()
        try:
            self.input.put_nowait(None)
        except queue.Full:
            pass
        try:
            self.child.wait(timeout=5)
        except subprocess.TimeoutExpired:
            self.child.kill()
            self.child.wait(timeout=5)
        for thread in self.threads:
            thread.join(timeout=1)
        for pipe in (self.child.stdin, self.child.stdout, self.child.stderr):
            pipe.close()

    def _publish(self, item):
        while not self.closing.is_set():
            try:
                self.output.put(item, timeout=0.1)
                return
            except queue.Full:
                continue

    def _read(self):
        try:
            while not self.closing.is_set():
                frame = self.child.stdout.readline(MAX_LINE + 1)
                if not frame:
                    self._publish(HarnessError("TransportClosed"))
                    return
                if len(frame) > MAX_LINE or not frame.endswith(b"\n"):
                    self._publish(HarnessError("InvalidFrame"))
                    return
                try:
                    response = read_json(frame)
                except (ValueError, RecursionError):
                    self._publish(HarnessError("InvalidFrame"))
                    return
                self._publish(response)
        except OSError:
            self._publish(HarnessError("TransportClosed"))

    def _write(self):
        try:
            with self.child.stdin as pipe:
                while not self.closing.is_set():
                    request = self.input.get()
                    if request is None or self.closing.is_set():
                        return
                    frame, result = request
                    try:
                        pipe.write(frame)
                        pipe.flush()
                    except OSError:
                        result.put(False)
                        return
                    result.put(True)
        except OSError:
            pass

    def _drain(self):
        try:
            first = self.child.stderr.readline(64)
            if first in (b"IdConflict\n", b"IdConflict\r\n"):
                self.startup_code = "IdConflict"
            elif self.scoped and first.rstrip(b"\r\n") in (
                    b"StorageRootMismatch", b"StorageRootUnavailable", b"StorageTrialUnavailable"):
                self.startup_code = first.rstrip(b"\r\n").decode("ascii")
            while self.child.stderr.read(8192):
                pass
        except OSError:
            pass

    def send(self, request):
        frame = canonical(request) + b"\n"
        if len(frame) > MAX_LINE:
            raise HarnessError("RequestTooLarge")
        operation = request["operationId"]
        if operation in self.requests or len(self.requests) >= 2:
            raise HarnessError("RequestAlreadyInFlight")
        self.requests[operation] = "sent"
        result = queue.Queue(1)
        try:
            self.input.put((frame, result), timeout=self.timeout)
            sent = result.get(timeout=self.timeout)
        except (queue.Full, queue.Empty):
            raise HarnessError("WriteTimeout") from None
        if not sent:
            raise HarnessError("TransportClosed")

    def defer_accepted(self, operation):
        if self.requests.get(operation) != "accepted":
            raise HarnessError("UnexpectedReceipt")
        del self.requests[operation]

    def receive(self, timeout=None):
        try:
            response = self.output.get(timeout=self.timeout if timeout is None else timeout)
        except queue.Empty:
            raise HarnessError("ResponseTimeout") from None
        if isinstance(response, HarnessError):
            raise response
        if not isinstance(response, dict):
            raise HarnessError("InvalidFrame")
        operation, status = response.get("operationId"), response.get("status")
        revision = response.get("stateRevision")
        if not isinstance(operation, str) or operation not in self.requests:
            raise HarnessError("UnexpectedReceipt")
        if type(revision) is not int or revision < 0:
            raise HarnessError("InvalidFrame")
        if status in ("accepted", "completed") and isinstance(response.get("result"), dict):
            if status == "accepted":
                if self.requests[operation] != "sent":
                    raise HarnessError("UnexpectedReceipt")
                self.requests[operation] = "accepted"
            else:
                del self.requests[operation]
        elif status == "rejected" and isinstance(response.get("error"), dict):
            code = response["error"].get("code")
            if not isinstance(code, str) or not ERROR_CODE.fullmatch(code):
                raise HarnessError("InvalidFrame")
            del self.requests[operation]
        else:
            raise HarnessError("InvalidFrame")
        return response
