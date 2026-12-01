"""rel1190: a local endpoint that RECORDS what the program would send to the image model and answers with an error.

A dry look at a request before any paid call: the program is pointed at this address instead of the real one, so
nothing leaves the machine. Per POST it writes <out dir>/request-<n>.txt — the path, the model name, the reply
schema's name, every text part in full, and for every picture only its position and size (the pictures themselves
are saved beside it as request-<n>-image-<k>.jpg so they can be looked at) — and replies HTTP 503, which the
program reports as a failed call. No header is written (a key would be in one).

usage: python -X utf8 stub_endpoint.py <port> <out dir> [judge=[<score>:]accept|revise|reject]
       (writes <out dir>/ready when it listens; stop it by killing it)

With judge=accept or judge=revise the stub ANSWERS today's controls chain instead of refusing it, so a dry run gets
as far as the visual judge's decision: the proposal (reply schema `edit_recipe`) gets a small fixed recipe, the
verifier (a `/chat/completions` request) an accept, and the visual judge (reply schema `judgement`) the scripted
score (default 90 for accept, 60 otherwise) and decision with no instruction (so no guided revision round is
bought). Every other request — the look statement,
the one-look choice — is recorded and refused as before. Each request's record says whether it was answered.
"""
import base64
import json
import os
import sys
from http.server import BaseHTTPRequestHandler, HTTPServer

port, out = int(sys.argv[1]), sys.argv[2]
judge = sys.argv[3].split("=", 1)[1] if len(sys.argv) > 3 and sys.argv[3].startswith("judge=") else None
judge_score = None
if judge is not None and ":" in judge:
    judge_score, judge = judge.split(":", 1)
    judge_score = float(judge_score)
assert judge in (None, "accept", "revise", "reject"), "judge=[<score>:]accept|revise|reject"
if judge is not None and judge_score is None:
    judge_score = 90.0 if judge == "accept" else 60.0
os.makedirs(out, exist_ok=True)
count = [0]


def parts_of(body):
    """(texts, images) of a chat-completions or a responses request body."""
    texts, images = [], []
    items = body.get("messages") or body.get("input") or []
    if isinstance(items, str):
        return [items], images
    for m in items:
        content = m.get("content") if isinstance(m, dict) else None
        if isinstance(content, str):
            texts.append(content)
            continue
        for c in content or []:
            kind = c.get("type", "")
            if "text" in kind:
                texts.append(c.get("text", ""))
            elif "image" in kind:
                url = c.get("image_url")
                url = url.get("url") if isinstance(url, dict) else url
                images.append(url or "")
    return texts, images


def scripted(path, body):
    """The canned reply body for a request of today's controls chain, or None to refuse it."""
    if judge is None or not isinstance(body, dict):
        return None
    fmt = body.get("text") or {}
    name = (fmt.get("format") or {}).get("name") if isinstance(fmt, dict) else None
    def responses(obj):
        return {"output": [{"content": [{"type": "output_text", "text": json.dumps(obj)}]}]}
    if path.endswith("/responses") and name == "edit_recipe":
        return responses({"exposure_ev": 0.2, "rationale": "dry run: a fixed recipe from the stub"})
    if path.endswith("/chat/completions"):
        verdict = {"decision": "accept", "reasons": ["dry run"], "revised_hint": None}
        return {"choices": [{"finish_reason": "stop", "message": {"content": json.dumps(verdict)}}]}
    if path.endswith("/responses") and name == "judgement":
        return responses({"score": judge_score, "decision": judge,
                          "critique": "dry run: the scripted judge", "hint": None})
    return None


class Handler(BaseHTTPRequestHandler):
    def do_POST(self):
        raw = self.rfile.read(int(self.headers.get("Content-Length", "0")))
        count[0] += 1
        n = count[0]
        lines = ["path: %s" % self.path, "bytes: %d" % len(raw)]
        body = None
        try:
            body = json.loads(raw.decode("utf-8"))
            texts, images = parts_of(body)
            fmt = body.get("response_format") or body.get("text") or {}
            lines.append("model: %s" % body.get("model"))
            lines.append("reply format: %s" % json.dumps(fmt)[:160])
            lines.append("pictures: %d" % len(images))
            for k, url in enumerate(images, 1):
                data = url.split(",", 1)[1] if url.startswith("data:") and "," in url else ""
                blob = base64.b64decode(data) if data else b""
                lines.append("  picture %d: %d bytes%s" % (k, len(blob), "" if data else " (not inline: %s)" % url[:60]))
                if blob:
                    open(os.path.join(out, "request-%d-image-%d.jpg" % (n, k)), "wb").write(blob)
            for k, t in enumerate(texts, 1):
                lines.append("--- text part %d (%d chars)" % (k, len(t)))
                lines.append(t)
        except Exception as e:  # recorded, not hidden, because the record is this tool's whole purpose
            lines.append("unreadable body: %r" % e)
        answer = scripted(self.path, body)
        lines.insert(2, "answered: %s" % ("yes (scripted)" if answer is not None else "no (refused, 503)"))
        open(os.path.join(out, "request-%d.txt" % n), "w", encoding="utf-8").write("\n".join(lines) + "\n")
        if answer is not None:
            reply = json.dumps(answer).encode()
            self.send_response(200)
        else:
            reply = json.dumps({"error": {"message": "dry run: the stub endpoint records and refuses", "type": "stub"}}).encode()
            self.send_response(503)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(reply)))
        self.end_headers()
        self.wfile.write(reply)

    def log_message(self, *_):
        pass


server = HTTPServer(("127.0.0.1", port), Handler)
open(os.path.join(out, "ready"), "w").write("listening on %d\n" % port)
server.serve_forever()
