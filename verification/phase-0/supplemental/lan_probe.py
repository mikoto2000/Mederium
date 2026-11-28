"""Explicitly authorized, isolated, no-key LAN campaign. Never imported by product.

No retry/redirect/proxy. A durable campaign file is created exclusively before
network use; an existing campaign is never resumed or silently reset.
"""
import argparse
import http.client
import ipaddress
import json
import os
from pathlib import Path
import socket
import time

ENDPOINT = "http://gx10-707e.local:8888/v1"
HOST = "gx10-707e.local"
PORT = 8888
MODEL = "DeepSeek-V4.1-Flash-1017"
MAX_REQUESTS = 10
MAX_OUTPUT = 1024
CAMPAIGN_SECONDS = 1800
BODY_LIMIT = 2 * 1024 * 1024


def allowed(address):
    ip = ipaddress.ip_address(address)
    if isinstance(ip, ipaddress.IPv6Address) and ip.ipv4_mapped:
        ip = ip.ipv4_mapped
    if isinstance(ip, ipaddress.IPv4Address):
        return any(ip in ipaddress.ip_network(n) for n in ("10.0.0.0/8", "172.16.0.0/12", "192.168.0.0/16"))
    return ip in ipaddress.ip_network("fc00::/7")


class Campaign:
    def __init__(self, journal, monotonic=time.monotonic, utc=time.time):
        self.clock = monotonic
        self.started = monotonic()
        self.deadline = self.started + CAMPAIGN_SECONDS
        self.attempts = 0
        self.file = Path(journal).open("x", encoding="utf-8")
        self.append({"event": "campaign_started", "utc": utc(), "endpoint": ENDPOINT,
                     "model": MODEL, "maxRequests": MAX_REQUESTS, "maxOutput": MAX_OUTPUT,
                     "seconds": CAMPAIGN_SECONDS, "auth": "none", "billing": "user-confirmed-no-charge"})

    def append(self, event):
        self.file.write(json.dumps(event, ensure_ascii=False) + "\n")
        self.file.flush()
        os.fsync(self.file.fileno())

    def intent(self, purpose):
        if self.attempts >= MAX_REQUESTS or self.clock() >= self.deadline:
            raise RuntimeError("CampaignLimitReached")
        number = self.attempts + 1
        self.append({"event": "send_intent", "attempt": number, "purpose": purpose, "max_tokens": MAX_OUTPUT})
        self.attempts = number
        return number

    def close(self):
        self.file.close()


class PinnedHttp:
    def __init__(self, campaign):
        self.campaign = campaign
        addresses = sorted({item[4][0] for item in socket.getaddrinfo(HOST, PORT, type=socket.SOCK_STREAM)})
        if not addresses or not all(allowed(a) for a in addresses):
            raise RuntimeError("UnapprovedAddressSet")
        self.addresses = addresses
        campaign.append({"event": "resolved_and_pinned", "addresses": addresses})

    def exchange(self, method, path, body=None):
        start = time.monotonic()
        deadline = min(self.campaign.deadline, start + 600)
        remaining = lambda: max(0.001, deadline - time.monotonic())
        if time.monotonic() >= deadline:
            raise RuntimeError("CampaignLimitReached")
        # An IP literal bypasses a second DNS lookup; direct http.client ignores
        # all HTTP_PROXY/HTTPS_PROXY environment settings.
        connection = http.client.HTTPConnection(self.addresses[0], PORT, timeout=min(10, remaining()))
        try:
            connection.connect()
            connection.auto_open = 0
            peer = connection.sock.getpeername()[0]
            if peer not in self.addresses:
                raise RuntimeError("PeerMismatch")
            network_socket = connection.sock
            network_socket.settimeout(remaining())
            headers = {"Host": f"{HOST}:{PORT}", "Content-Type": "application/json"}
            connection.request(method, path, body=body, headers=headers)
            response = connection.getresponse()
            if response.status != 200:
                raise RuntimeError(f"HttpStatus{response.status}")
            output = bytearray()
            while True:
                if time.monotonic() >= deadline:
                    raise RuntimeError("CampaignLimitReached")
                network_socket.settimeout(min(120, remaining()))
                chunk = response.read1(min(65536, BODY_LIMIT + 1 - len(output)))
                if not chunk:
                    break
                output.extend(chunk)
                if len(output) > BODY_LIMIT:
                    raise RuntimeError("BodyLimitExceeded")
            return json.loads(output), round(time.monotonic() - start, 3)
        finally:
            connection.close()


def unique_object(pairs):
    result = {}
    for key, value in pairs:
        if key in result:
            raise ValueError("DuplicateJsonKey")
        result[key] = value
    return result


def decision(text):
    value = json.loads(text, object_pairs_hook=unique_object)
    if not isinstance(value, dict) or set(value) != {"wantsToSpeak", "speakingDesire", "reason"}:
        raise ValueError("DecisionKeys")
    if type(value["wantsToSpeak"]) is not bool or type(value["speakingDesire"]) is not int or not 0 <= value["speakingDesire"] <= 100:
        raise ValueError("DecisionTypes")
    reason = value["reason"]
    if not isinstance(reason, str) or not 1 <= len(reason.strip()) <= 500 or len(reason.encode()) > 2048:
        raise ValueError("DecisionReason")
    return value


def run(journal):
    campaign = Campaign(journal)
    try:
        transport = PinnedHttp(campaign)
        models, elapsed = transport.exchange("GET", "/v1/models")
        found = any(m.get("id") == MODEL for m in models.get("data", []))
        campaign.append({"event": "models", "expectedModelPresent": found, "seconds": elapsed})
        if not found:
            raise RuntimeError("ModelNotListed")
        prompts = [
            ("decision", "あなたは架空の住人ルナ。今、庭の花について話したいか自由に判断してください。沈黙してよい。JSONオブジェクトだけを出力し、キーはwantsToSpeak（bool）、speakingDesire（整数0から100）、reason（短い日本語）の3つだけ。"),
            ("utterance", "あなたは架空の住人ルナ。控えめで思慮深い。友人が『庭の花が咲いたね』と言ったのを聞きました。あなた自身として、日本語で短い一発話だけを書いてください。他の人の台詞や司会は書かない。"),
            ("summary", "あなたは架空の住人ルナ。あなたが経験したことだけを一人称の短い記憶にしてください。経験：アリスが庭の花を見つけた。私は花の色を尋ねた。シオンは青い花だと教えてくれた。他人の内面や新しい出来事を加えない。"),
        ]
        for purpose, prompt in prompts:
            number = campaign.intent(purpose)
            request = {"model": MODEL, "messages": [{"role": "user", "content": prompt}], "max_tokens": MAX_OUTPUT, "stream": False}
            result, elapsed = transport.exchange("POST", "/v1/chat/completions", json.dumps(request, ensure_ascii=False).encode())
            choice = result["choices"][0]
            content = choice["message"].get("content")
            if choice.get("finish_reason") != "stop" or choice["message"].get("tool_calls") or not isinstance(content, str) or not content.strip() or len(content.encode()) > 32768:
                raise ValueError("IncompleteOrInvalidOutput")
            if purpose == "decision":
                decision(content)
            campaign.append({"event": "response", "attempt": number, "purpose": purpose, "seconds": elapsed,
                             "content": content, "usage": result.get("usage"), "responseModel": result.get("model"), "finishReason": choice.get("finish_reason")})
        campaign.append({"event": "campaign_completed", "inferenceAttempts": campaign.attempts})
        print(json.dumps({"status": "PASS", "inferenceAttempts": campaign.attempts}))
    except Exception as error:
        campaign.append({"event": "campaign_stopped", "errorClass": type(error).__name__, "inferenceAttempts": campaign.attempts})
        print(json.dumps({"status": "STOPPED", "errorClass": type(error).__name__, "inferenceAttempts": campaign.attempts}))
        raise SystemExit(1) from None
    finally:
        campaign.close()


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--authorized-run", action="store_true")
    parser.add_argument("--journal", type=Path, required=True)
    args = parser.parse_args()
    if not args.authorized_run:
        parser.error("An explicit authorized-run flag is required")
    run(args.journal)
