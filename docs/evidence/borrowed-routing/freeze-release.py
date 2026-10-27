from pathlib import Path
import hashlib, json, os, shutil, stat, subprocess

repo = Path('/workspace/axiom')
out = Path(__file__).parent
dest = Path('/tmp/axiom-routing-release-artifacts')
assert not dest.exists()
dest.mkdir()
old = Path('/tmp/axiom-goal-axis-release-artifacts')
sources = {
    'native/axiom': Path('/tmp/axiom-main-target/release/axiom'),
    'native/preview': Path('/tmp/axiom-main-target/release/examples/preview'),
    'raw/serial.wasm': Path('/tmp/axiom-combined-wasm-target/wasm32-unknown-unknown/release/axiom_web.wasm'),
    'raw/threaded.wasm': Path('/tmp/axiom-against-thread-target/wasm32-unknown-unknown/release/axiom_web.wasm'),
}
for prefix, source in [('serial', repo/'web/pkg'), ('threaded', repo/'web/public/pkg-threads'), ('dist', repo/'web/dist')]:
    for path in sorted(source.rglob('*')):
        if path.is_file() and path.name != 'package.json' and path.name != '.gitignore':
            sources[f'{prefix}/{path.relative_to(source)}'] = path
def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()
rows = []
for relative, source in sources.items():
    target = dest/relative
    target.parent.mkdir(parents=True, exist_ok=True)
    identical = old/relative
    # Only link two immutable artifact copies; never link a mutable build output.
    if identical.is_file() and digest(identical) == digest(source) and stat.S_IMODE(identical.stat().st_mode) == stat.S_IMODE(source.stat().st_mode):
        os.link(identical, target)
    else:
        shutil.copy2(source, target)
    assert digest(target) == digest(source)
    assert stat.S_IMODE(target.stat().st_mode) == stat.S_IMODE(source.stat().st_mode)
    rows.append(dict(path=relative, bytes=target.stat().st_size, sha256=digest(target), mode=oct(stat.S_IMODE(target.stat().st_mode))))
pins = dict(source_commit=subprocess.check_output(['git','rev-parse','HEAD'], cwd=repo, text=True).strip(), root=str(dest), artifacts=rows)
(out/'complete-release-pins.json').write_text(json.dumps(pins, indent=2)+'\n')
assert len(rows) == 23, len(rows)
print(json.dumps(dict(files=len(rows), bytes=sum(row['bytes'] for row in rows), native=rows[:2]), indent=2))
