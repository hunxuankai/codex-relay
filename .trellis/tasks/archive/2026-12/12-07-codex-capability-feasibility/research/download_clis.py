"""下载官方 Codex 发行包并校验 SHA-256；只操作显式安全临时根。"""
from compression import zstd
from concurrent.futures import ThreadPoolExecutor, as_completed
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import time

repo = next(parent for parent in Path(__file__).resolve().parents if (parent / 'src-tauri/Cargo.toml').is_file())
root = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else Path(tempfile.mkdtemp(prefix='codex-relay-capability-')).resolve()
if not root.is_relative_to(Path(tempfile.gettempdir()).resolve()) or not root.name.startswith('codex-relay-capability-'):
    raise RuntimeError('实验路径保护失败')
for forbidden in (Path(os.environ['USERPROFILE']) / '.codex', Path(os.environ['LOCALAPPDATA']) / 'CodexRelay'):
    if root.is_relative_to(forbidden):
        raise RuntimeError('禁止触及真实用户数据')
(repo / 'artifacts').mkdir(exist_ok=True)
(repo / 'artifacts/codex-capability-root.txt').write_text(str(root), encoding='utf-8')
artifacts = json.loads(Path(__file__).with_name('download-manifest.json').read_text(encoding='utf-8'))
chunk_size = 4 * 1024 * 1024
jobs = []
for artifact in artifacts:
    directory = root / artifact['version']
    directory.mkdir(exist_ok=True)
    for start in range(0, artifact['size'], chunk_size):
        jobs.append((artifact, start, min(start + chunk_size, artifact['size']) - 1))

def download_chunk(job):
    artifact, start, end = job
    path = root / artifact['version'] / f'chunk-{start}.bin'
    expected = end - start + 1
    if not path.is_file() or path.stat().st_size != expected:
        subprocess.run(['curl.exe', '--location', '--fail', '--silent', '--show-error',
                        '--connect-timeout', '15', '--max-time', '120', '--retry', '1',
                        '--range', f'{start}-{end}', '--output', str(path), artifact['url']], check=True, timeout=260,
                       creationflags=subprocess.CREATE_NO_WINDOW)
    if path.stat().st_size != expected:
        raise RuntimeError('Range 响应大小不正确')
    return artifact['version'], expected

started = time.monotonic()
completed = 0
with ThreadPoolExecutor(max_workers=8) as pool:
    for future in as_completed([pool.submit(download_chunk, job) for job in jobs]):
        version, size = future.result()
        completed += size
        print(json.dumps({'downloaded_bytes': completed, 'elapsed_seconds': round(time.monotonic() - started, 1), 'version': version}), flush=True)
results = []
for artifact in artifacts:
    directory = root / artifact['version']
    archive = directory / artifact['name']
    with archive.open('wb') as output:
        for start in range(0, artifact['size'], chunk_size):
            with (directory / f'chunk-{start}.bin').open('rb') as part:
                shutil.copyfileobj(part, output)
    with archive.open('rb') as source:
        digest = hashlib.file_digest(source, 'sha256').hexdigest()
    if digest != artifact['sha256']:
        raise RuntimeError('官方资产摘要不匹配')
    executable = directory / 'codex.exe'
    with zstd.open(archive, 'rb') as source, executable.open('wb') as output:
        shutil.copyfileobj(source, output)
    with executable.open('rb') as source:
        binary_digest = hashlib.file_digest(source, 'sha256').hexdigest()
    result = dict(artifact, archive_sha256=digest, binary_sha256=binary_digest, relative_executable=str(executable.relative_to(root)))
    results.append(result)
    print(json.dumps({'verified_artifact': result}, ensure_ascii=False), flush=True)
(root / 'manifest.json').write_text(json.dumps(results, ensure_ascii=False, indent=2) + '\n', encoding='utf-8')
Path(__file__).with_name('artifacts.json').write_text(json.dumps(results, ensure_ascii=False, indent=2) + '\n', encoding='utf-8')
