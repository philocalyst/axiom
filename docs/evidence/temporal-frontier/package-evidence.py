from pathlib import Path
import hashlib, json, shutil, stat, subprocess

out = Path(__file__).parent
repo = Path('/workspace/axiom')
dest = repo/'docs/evidence/temporal-frontier'
dest.mkdir(parents=True, exist_ok=True)
private = Path('/workspace/axiom-temporal-frontier-spike')
def read(path): return json.loads(Path(path).read_text())
def digest(path): return hashlib.sha256(Path(path).read_bytes()).hexdigest()
commit = subprocess.check_output(['git','rev-parse','HEAD'],cwd=repo,text=True).strip()
for row in read(out/'source-pins.json')['files']:
    assert digest(repo/row['path']) == row['sha256'], row['path']
artifacts=read(out/'complete-release-pins.json')
assert artifacts['source_commit']==commit
for row in artifacts['artifacts']:
    path=Path(artifacts['root'])/row['path']
    assert path.stat().st_size==row['bytes'] and digest(path)==row['sha256']
    assert oct(stat.S_IMODE(path.stat().st_mode))==row['mode']
native=read(out/'workspace-tests-totals.json');serial=read(out/'serial-tests-totals.json')
assert native==dict(commands=147,tests=1343,doctests=9)
assert serial==dict(commands=134,tests=1192,doctests=9)
node=(out/'node-tests.log').read_text()
assert 'tests 42' in node and 'fail 0' in node
thread=(out/'thread-tests.log').read_text()
for marker in ['994 complete query tables','48 query-order workflows','2 workers, 1424 operations, 1210 return values','4 workers, 1424 operations, 1210 return values','Production / passed','Production /ledger/ passed','Standalone serial/threaded embedding passed']:
    assert marker in thread,marker
for name,marker in [('browser-development.log','Browser smoke passed'),('browser-production.log','Browser smoke passed'),('browser-date-production.log','Browser date flow passed'),('browser-lens.log','Production Lens passed'),('browser-git-development.log','Real browser Git passed'),('browser-git-production.log','Real browser Git passed')]:
    assert marker in (out/name).read_text(),name
raw=read(out/'cli-benchmark-raw.json');benchmark=read(out/'cli-benchmark-summary.json')
assert len(raw['runs'])==126
for case in benchmark['summary']:
    assert case['complete_stdout_equal']
    rows=[row for row in raw['runs'] if row['fixture']==case['fixture']]
    assert len(rows)==14 and len({row['stdout_sha256'] for row in rows})==1
assert read(out/'source-corpus-admission.json')['passed']==119
assert read(out/'extrema-fixture-preservation.json')['complete_tax_tables']==3
checks=dict(
    source_commit=commit,native=native,serial=serial,
    strict_workspace_all_target_all_feature_clippy='passed',rust_formatting='passed',
    browser_formatting='changed test file passed Prettier; runtime browser sources unchanged',
    evidence_recovery_tests=4,node_tests=42,
    complete_native_wasm_query_tables=994,query_order_workflows=48,
    thread_replay=dict(workers=[2,4],operations=1424,returned_values=1210),
    production_bases=['/','/ledger/'],workers=dict(isolated=5,fallback=1,idle=0),
    browser=['development','production','production dates/lot values','production Lens','development Git','production Git'],
    wasm_exports=dict(serial=37,threaded=48,names_unchanged=True),
    source_admission=dict(reference_clean_inputs=119,complete_tables_and_input_hashes_unchanged=True,original_rust_assertions_replayed=False),
    extrema_tax_tables_unchanged_from_routing=3,
    isolated_semantic_controls=dict(kernel_tests=214,integration_tests=100,integration_targets=12,direct_scan_fx_comparisons=4896,complete_raw_runs=24,typed_tables=408,complete_forecasts=24,actual_continuation_trials=96),
    allocations=dict(native_execution_headers_added_bytes=40,per_extrema_slot_bytes=48,slots_include_created_parts=True,sample_bytes=56,samples_unchanged=True,metadata='one initialization/clone allocation stream; capacity grows with slots',days='same allocation calls; slightly more temporary template bytes',whole_program_zero_allocation_claim=False),
    production_delta=dict(physical=201,nonblank=201),
    actual_cli_benchmark=dict(processes=126,complete_stdout_bytes_equal=True,method='CPU-pinned; Rayon1; one warmup and six alternating pairs per nine source fixtures',peak16000_speedup=next(row['ratio_baseline_over_candidate'] for row in benchmark['summary'] if row['fixture']=='peak-16000'),ordinary_controls='near baseline at larger sizes; noisy small ordinary case slower'),
    isolated_driver_benchmark=dict(processes=126,peak16000_fold_speedup=107.61,peak16000_whole_speedup=54.24,scope='matched core driver, not CLI',ordinary_fold_control_16000='about6.3% slower; ranges overlap'),
    source_size=read(out/'source-size/summary.json')['shipping_implementation'],
    artifact_files=len(artifacts['artifacts']),artifact_bytes=sum(row['bytes'] for row in artifacts['artifacts']),
    known_unfinished=['full reference parity','half shipping lines','canonical property argument/weight validation','complete contextual checking','complete Spend/Keep and sampled investment interactions'],
)
(out/'checks.json').write_text(json.dumps(checks,indent=2)+'\n')
names='''checks.json source-pins.json complete-release-pins.json workspace-tests-totals.json serial-tests-totals.json clippy.log fmt.log evidence-tests.log native-release-build.log wasm-release-build.log wasm-bindgen.log threaded-release-build.log threaded-bindgen.log production-build.log node-tests.log thread-tests.log browser-development.log browser-production.log browser-date-production.log browser-lens.log browser-git-development.log browser-git-production.log wasm-exports.json cli-benchmark-raw.json cli-benchmark-summary.json cli-benchmark.py freeze-release.py package-evidence.py extrema-fixture-preservation.json'''.split()
for name in names: shutil.copy2(out/name,dest/name)
shutil.copy2(out/'source-corpus-admission.json',dest/'source-corpus-admission.json')
shutil.copy2(out/'source-size/summary.json',dest/'source-size-summary.json')
for source,name in [
    (private/'VALIDATION.md','isolated-report.md'),
    (private/'final-source-pins.sha256','isolated-source-pins.sha256'),
    (private/'SEALED.sha256','isolated-seal.sha256'),
    (private/'evidence/preservation-comparison.json','isolated-preservation.json'),
    (private/'evidence/measurements.json','isolated-measurements.json'),
    (private/'evidence/trial-comparison.json','isolated-trials.json'),
    (private/'timing-evidence/plan.json','isolated-driver-plan.json'),
    (private/'timing-evidence/measurements.json','isolated-driver-measurements.json'),
    (private/'timing-evidence/variance.json','isolated-driver-variance.json'),
    (private/'evidence/debug-archive.json','isolated-debug-archive.json'),
    (private/'evidence/optimized-archives.json','isolated-optimized-archives.json'),
    (private/'trial-probe.rs','isolated-trial-probe.rs'),
    (private/'compare-trials.py','isolated-compare-trials.py'),
    (private/'release-driver.rs','isolated-release-driver.rs'),
    (private/'timings.py','isolated-timings.py'),
    (Path('/workspace/axiom-luna-frontier-assembly/REPORT.md'),'assembly-report.md'),
    (Path('/workspace/axiom-luna-frontier-assembly/pins.json'),'assembly-pins.json'),
    (Path('/workspace/axiom-luna-frontier-assembly/snippets.txt'),'assembly-snippets.txt'),
]: shutil.copy2(source,dest/name)
# Private reports keep their original integration boundary. The root checks
# above establish the later composed release, with fresh actual artifacts.
manifest=[]
for path in sorted(dest.iterdir()):
    if path.name!='manifest.json':manifest.append(dict(path=path.name,bytes=path.stat().st_size,sha256=digest(path)))
(dest/'manifest.json').write_text(json.dumps(dict(source_commit=commit,files=manifest),indent=2)+'\n')
for row in manifest: assert digest(dest/row['path'])==row['sha256']
print(json.dumps(dict(files=len(manifest),bytes=sum(row['bytes'] for row in manifest),checks=checks),indent=2))
