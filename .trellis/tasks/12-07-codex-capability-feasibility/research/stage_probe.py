"""生成单次研究入口；只改临时副本的工具集合验证，不改产品源码。"""
from pathlib import Path
import re
import sys

research = Path(__file__).resolve().parent
repo = next(parent for parent in research.parents if (parent / 'src-tauri/Cargo.toml').is_file())
core = repo / 'src-tauri/crates/codex-relay-core'
examples = core / 'examples'
examples.mkdir(exist_ok=True)
for name in ('capability_probe.rs', 'capability_preflight.rs', 'capability_infrastructure.rs'):
    if (examples / name).exists():
        raise RuntimeError(f'研究入口已存在，拒绝覆盖：{examples / name}')
source = (research / 'capability_probe.rs').read_text(encoding='utf-8')
source = source.replace('#[path = "../src/infrastructure/mod.rs"]', '#[path = "capability_infrastructure.rs"]')
(examples / 'capability_probe.rs').write_text(source, encoding='utf-8')
contract = (core / 'src/infrastructure/codex_preflight.rs').read_text(encoding='utf-8')
old = 'if names != allowed {'
new = '''// 研究适配：允许已知工具集合的子集；未知/重复工具继续拒绝。
    if names.windows(2).any(|pair| pair[0] == pair[1])
        || names.iter().any(|name| !allowed.contains(name))
    {'''
assert contract.count(old) == 1
if '--subset' in sys.argv:
    contract = contract.replace(old, new)
(examples / 'capability_preflight.rs').write_text(contract, encoding='utf-8')
modules = []
for line in (core / 'src/infrastructure/mod.rs').read_text(encoding='utf-8').splitlines():
    match = re.fullmatch(r'(pub(?:\(crate\))? mod) (\w+);', line)
    if match:
        decl, name = match.groups()
        if name not in {'codex_runner','codex_jsonl','codex_preflight','codex_process','codex_gateway','provider_http','rustls_provider','safe_log','file_fingerprint'}:
            continue
        path = 'capability_preflight.rs' if name == 'codex_preflight' else f'../src/infrastructure/{name}.rs'
        modules.append(f'#[path = "{path}"]\n{decl} {name};')
(examples / 'capability_infrastructure.rs').write_text('\n'.join(modules) + '\n', encoding='utf-8')
print('research adapter staged; production source unchanged')
