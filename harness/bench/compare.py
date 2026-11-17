#!/usr/bin/env python3
"""Compare two release binaries on one isolated fixture, without a page cache.

Example: python3 harness/bench/compare.py --before /path/to/old/wprs \
    --after target/release/wprs --config harness/.local/wprs.toml \
    --output harness/.local/bench.json
Run only when this instance's harness is idle: its fixture must stay unchanged.
This is a local before/after measurement, not the SPEC scale/PHP acceptance run.
"""
import argparse
import hashlib
import json
import platform
from pathlib import Path
import re
import shutil
import socket
import subprocess
import tempfile
import time
import urllib.request


def measure(binary, config, requests, runs):
    with socket.socket() as listener:
        listener.bind(('127.0.0.1', 0))
        port = listener.getsockname()[1]
    base = f'http://127.0.0.1:{port}'
    results = []
    with tempfile.TemporaryFile() as log:
        server = subprocess.Popen([str(binary.resolve()), 'serve', '--config',
                                   str(config.resolve()), '--listen', f'127.0.0.1:{port}',
                                   '--workers', '10'], stdout=log, stderr=log)
        try:
            for _ in range(100):
                if server.poll() is not None:
                    raise RuntimeError('Benchmark server exited during startup')
                try:
                    with urllib.request.urlopen(base + '/__wprs/health', timeout=1):
                        break
                except OSError:
                    time.sleep(.05)
            else:
                raise RuntimeError('Benchmark server did not become ready')
            for path in ['/', '/?p=5', '/?rest_route=/wp/v2/posts']:
                # Warm the connection pool and resolved styles before measuring.
                for _ in range(10):
                    request = urllib.request.Request(base + path, headers={'Host': '127.0.0.1:8081'})
                    with urllib.request.urlopen(request, timeout=30) as response:
                        if response.status != 200:
                            raise RuntimeError(f'Unexpected status for {path}')
                        body_digest = hashlib.sha256(response.read()).hexdigest()
                for concurrency in [1, 10]:
                    for run in range(1, runs + 1):
                        output = subprocess.check_output([
                            shutil.which('ab'), '-n', str(requests), '-c', str(concurrency),
                            '-H', 'Host: 127.0.0.1:8081', base + path], text=True,
                            stderr=subprocess.DEVNULL)
                        failed = re.search(r'Failed requests:\s+(\d+)', output)
                        if not failed or int(failed[1]) or 'Non-2xx responses:' in output:
                            raise RuntimeError('Benchmark responses failed: ' + output)
                        rps = float(re.search(r'Requests per second:\s+([\d.]+)', output)[1])
                        results.append(dict(path=path, concurrency=concurrency, run=run,
                                            requests_per_second=rps, body_sha256=body_digest, raw=output))
                        print(f'{binary.name} {path} c={concurrency} run={run}: {rps} req/s', flush=True)
        finally:
            server.terminate()
            try:
                server.wait(timeout=10)
            except subprocess.TimeoutExpired:
                server.kill()
                server.wait()
    return results


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    for option in ['before', 'after', 'config', 'output']:
        parser.add_argument('--' + option, type=Path, required=True)
    parser.add_argument('--requests', type=int, default=100)
    parser.add_argument('--runs', type=int, default=3)
    args = parser.parse_args()
    if not shutil.which('ab') or args.requests < 10 or args.runs < 1:
        parser.error('Requires ApacheBench, at least 10 requests and at least one run')
    report = dict(host=platform.platform(), machine=platform.machine(),
                  requests=args.requests, runs=args.runs, workers=10,
                  host_header='127.0.0.1:8081', fixture='smoke, plain permalinks')
    report['binary_sha256'] = {label: hashlib.sha256(getattr(args, label).read_bytes()).hexdigest()
                               for label in ['before', 'after']}
    for label in ['before', 'after']:
        report[label] = measure(getattr(args, label), args.config, args.requests, args.runs)
    args.output.write_text(json.dumps(report, indent=2) + '\n')
    before = {row['path']: row['body_sha256'] for row in report['before']}
    after = {row['path']: row['body_sha256'] for row in report['after']}
    if before != after:
        raise RuntimeError('Before/after response bodies differ; inspect the benchmark report')
