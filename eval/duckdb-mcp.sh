#!/bin/sh
# Start mcp-server-motherduck for the eval: its defaults, on a read-only file with the 13 views.
# Set up (once), from the repo root:
#   python3 -m venv results/duckdb/venv
#   results/duckdb/venv/bin/pip install mcp-server-motherduck==1.1.1
#   results/duckdb/venv/bin/python eval/gen_duckdb.py data results/duckdb/eval.duckdb
#
# The two settings protect this machine, they are not there to help or hinder the server:
# temporary files may otherwise take 90% of the free disk, and community extensions can run
# shell commands.
root=$(cd "$(dirname "$0")/.." && pwd)
exec env -u motherduck_token -u MOTHERDUCK_TOKEN \
  "$root/results/duckdb/venv/bin/mcp-server-motherduck" \
  --db-path "$root/results/duckdb/eval.duckdb" \
  --init-sql "SET max_temp_directory_size='15GB'; SET allow_community_extensions=false;"
