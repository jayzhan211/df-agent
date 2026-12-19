"""Run SQL through an MCP server's `query` tool over stdio and print the raw result.

Usage: python eval/mcp_query.py [--data-dir data] "SQL" ["SQL" ...]
"""
import json, os, subprocess, sys, time


class Server:
    def __init__(self, data_dir="data", binary=None):
        binary = binary or os.environ.get("BASELINE_MCP", "target/release/baseline-mcp")
        self.p = subprocess.Popen([binary, "--data-dir", data_dir], stdin=subprocess.PIPE, stdout=subprocess.PIPE)
        self.next_id = 0
        self.init = self.call("initialize", {"protocolVersion": "2025-06-18", "capabilities": {},
                                             "clientInfo": {"name": "mcp_query", "version": "0"}})
        self.send({"jsonrpc": "2.0", "method": "notifications/initialized"})

    def send(self, message):
        self.p.stdin.write(json.dumps(message).encode() + b"\n")
        self.p.stdin.flush()

    def call(self, method, params):
        self.next_id += 1
        self.send({"jsonrpc": "2.0", "id": self.next_id, "method": method, "params": params})
        while True:
            line = self.p.stdout.readline()
            if not line:
                raise RuntimeError(f"server exited with {self.p.wait()}")
            message = json.loads(line)
            if message.get("id") == self.next_id:
                return message

    def query(self, sql):
        """Return (is_error, text)."""
        result = self.call("tools/call", {"name": "query", "arguments": {"sql": sql}})["result"]
        return bool(result.get("isError")), "".join(c.get("text", "") for c in result["content"])


if __name__ == "__main__":
    args = sys.argv[1:]
    data_dir = "data"
    if args[:1] == ["--data-dir"]:
        data_dir, args = args[1], args[2:]
    server = Server(data_dir)
    for sql in args:
        start = time.time()
        is_error, text = server.query(sql)
        print(f"--- {sql}\n[{'ERROR' if is_error else 'ok'}, {time.time() - start:.1f}s, {len(text)} chars]\n{text[:3000]}")
