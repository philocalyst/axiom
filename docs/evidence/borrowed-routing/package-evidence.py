from pathlib import Path
import hashlib, json, shutil, stat, subprocess

out = Path(__file__).parent
repo = Path('/workspace/axiom')
dest = repo/'docs/evidence/borrowed-routing'
dest.mkdir(parents=True, exist_ok=True)
def read(path): return json.loads(Path(path).read_text())
def digest(path): return hashlib.sha256(Path(path).read_bytes()).hexdigest()
commit = subprocess.check_output(['git','rev-parse','HEAD'],cwd=repo,text=True).strip()
pins = read(out/'source-pins.json')
for row in pins['files']:
    assert digest(repo/row['path']) == row['sha256'], row['path']
artifacts = read(out/'complete-release-pins.json')
assert artifacts['source_commit'] == commit
for row in artifacts['artifacts']:
    path=Path(artifacts['root'])/row['path']
    assert path.stat().st_size == row['bytes'] and digest(path) == row['sha256']
    assert oct(stat.S_IMODE(path.stat().st_mode)) == row['mode']
native=read(out/'workspace-tests-totals.json')
serial=read(out/'serial-tests-totals.json')
assert native == dict(commands=147,tests=1337,doctests=9)
assert serial == dict(commands=134,tests=1186,doctests=9)
assert 'fail 0' in (out/'node-tests.log').read_text()
assert 'tests 42' in (out/'node-tests.log').read_text()
thread=(out/'thread-tests.log').read_text()
for marker in ['940 complete query tables','2 workers, 1346 operations, 1144 return values','4 workers, 1346 operations, 1144 return values','Production / passed','Production /ledger/ passed','Standalone serial/threaded embedding passed']:
    assert marker in thread, marker
for name, marker in [('browser-development.log','Browser smoke passed'),('browser-production.log','Browser smoke passed'),('browser-date-production.log','Browser date flow passed'),('browser-lens.log','Production Lens passed'),('browser-git-development.log','Real browser Git passed'),('browser-git-production.log','Real browser Git passed')]:
    assert marker in (out/name).read_text(), name
benchmark=read(out/'cli-benchmark-summary.json')
raw=read(out/'cli-benchmark-raw.json')
assert len(raw['runs']) == 84
for case in benchmark['summary']:
    assert case['complete_stdout_equal']
    rows=[row for row in raw['runs'] if row['fixture']==case['fixture']]
    assert len({row['stdout_sha256'] for row in rows})==1
checks=dict(
    source_commit=commit,
    native=native,serial=serial,
    strict_workspace_all_target_all_feature_clippy='passed',
    rust_formatting='passed',browser_formatting='unchanged browser source from preceding formatted checkpoint',
    evidence_recovery_tests=4,node_tests=42,
    complete_native_wasm_query_tables=940,query_order_workflows=45,
    thread_replay=dict(workers=[2,4],operations=1346,returned_values=1144),
    production_bases=['/','/ledger/'],workers=dict(isolated=5,fallback=1,idle=0),
    browser=['development','production','production dates/lot values','production Lens','development Git','production Git'],
    wasm_exports=dict(serial=37,threaded=48,names_unchanged=True),
    source_admission=dict(reference_clean_inputs=119,complete_tables_and_input_hashes_unchanged=True,original_rust_assertions_replayed=False),
    isolated_router_preservation=dict(full_raw_cases=128,complete_tables=2176,baseline='frozen dd263fc',normalization=False,allocations='three pairs of plain/scoped/global counts and bytes equal',layouts='all measured public layouts equal'),
    root_exact_source_preservation=read(out/'root-preservation.json'),
    production_delta=dict(physical=14,nonblank=14),
    actual_cli_benchmark=dict(processes=84,complete_stdout_bytes_equal=True,method='CPU-pinned; Rayon1; one warmup and six alternating pairs per fixture',global8000_speedup=next(row['ratio_baseline_over_candidate'] for row in benchmark['summary'] if row['fixture']=='global-8000')),
    source_size=read(out/'source-size/summary.json')['shipping_implementation'],
    artifact_files=len(artifacts['artifacts']),artifact_bytes=sum(row['bytes'] for row in artifacts['artifacts']),
    known_unfinished=['full reference parity','half shipping lines','complete contextual checking','complete Spend/Keep and sampled investment interactions'],
)
(out/'checks.json').write_text(json.dumps(checks,indent=2)+'\n')
names='''checks.json source-pins.json complete-release-pins.json workspace-tests-totals.json serial-tests-totals.json clippy.log fmt.log evidence-tests.log native-release-build.log wasm-release-build.log wasm-bindgen.log threaded-release-build.log threaded-bindgen.log production-build.log node-tests.log thread-tests.log browser-development.log browser-production.log browser-date-production.log browser-lens.log browser-git-development.log browser-git-production.log wasm-exports.json cli-benchmark-raw.json cli-benchmark-summary.json cli-benchmark.py freeze-release.py root-preservation.json root-allocations.json root-layouts.txt root-probe-build-command.json root-allocation-build-command.json root-layouts-build-command.json package-evidence.py'''.split()
for name in names: shutil.copy2(out/name,dest/name)
shutil.copy2(out/'source-size/summary.json',dest/'source-size-summary.json')
private=Path('/workspace/axiom-scaling-audit')
for source,name in [
    (private/'IMPLEMENTATION.md','isolated-report.md'),
    (private/'verification-summary.json','isolated-verification-summary.json'),
    (private/'final-source-pin.json','isolated-source-pins.json'),
    (private/'source-cost.json','isolated-source-cost.json'),
    (private/'proof-evidence/preservation.json','isolated-preservation.json'),
    (private/'proof-evidence/allocation.json','isolated-allocations.json'),
    (private/'proof-evidence/layouts.json','isolated-layouts.json'),
    (private/'release-evidence-v2/paired-summary.json','isolated-driver-summary.json'),
    (private/'release-evidence-v2/small-paired-summary.json','isolated-small-driver-summary.json'),
    (Path('/workspace/axiom-luna-routing-assembly/REPORT.md'),'assembly-report.md'),
    (Path('/workspace/axiom-luna-routing-assembly/pins.json'),'assembly-pins.json'),
    (Path('/workspace/axiom-luna-routing-assembly/snippets.txt'),'assembly-snippets.txt'),
]: shutil.copy2(source,dest/name)
# Keep private audit boundaries verbatim; root checks above record the later integration.
manifest=[]
for path in sorted(dest.iterdir()):
    if path.name!='manifest.json': manifest.append(dict(path=path.name,bytes=path.stat().st_size,sha256=digest(path)))
(dest/'manifest.json').write_text(json.dumps(dict(source_commit=commit,files=manifest),indent=2)+'\n')
for row in manifest:
    assert digest(dest/row['path']) == row['sha256']
print(json.dumps(dict(files=len(manifest),bytes=sum(row['bytes'] for row in manifest),checks=checks),indent=2))
