from pathlib import Path
import hashlib, json, os, statistics, subprocess, time

out = Path(__file__).parent
plan = json.loads(Path('/workspace/axiom-temporal-frontier-spike/timing-evidence/plan.json').read_text())
bins = {'baseline': Path('/tmp/axiom-routing-release-artifacts/native/axiom'), 'candidate': Path('/tmp/axiom-frontier-release-artifacts/native/axiom')}
cpu = min(os.sched_getaffinity(0))
env = dict(os.environ, RAYON_NUM_THREADS='1')
rows, outputs = [], {}
def sha(data): return hashlib.sha256(data).hexdigest()
metadata = dict(scope='Actual Cargo-built shipping CLI: startup, parsing, compilation, evaluation and complete Tax serialization',cpu=cpu,allowed_cpus=sorted(os.sched_getaffinity(0)),rayon_threads=1,repetitions=6,warmups_per_variant=1,load_before=list(os.getloadavg()),artifacts={name:dict(path=str(path),bytes=path.stat().st_size,sha256=sha(path.read_bytes())) for name,path in bins.items()})
def run(case, variant, repeat):
    source = Path(case['source'])
    assert sha(source.read_bytes()) == case['source_sha256']
    command = ['taskset','-c',str(cpu),str(bins[variant]),'-C',str(source),'--today','2026-01-31','--json','tax']
    start = time.perf_counter()
    result = subprocess.run(command,capture_output=True,env=env)
    seconds = time.perf_counter()-start
    assert result.returncode == 0 and result.stderr == b'', (command,result.stderr,result.stdout)
    table = json.loads(result.stdout)
    assert not table['diagnostics'], table
    amounts = [cell['value'] for cell in table['cells'] if cell['type']=='amount']
    expected = [] if case['mode']=='none' else [dict(value=str(case['n']*(case['n']+1)//2 if case['mode']=='peak' else case['n']),unit='USD')]
    assert amounts == expected, (case,amounts,expected)
    if case['case'] in outputs:
        assert outputs[case['case']] == result.stdout, (case['case'],variant,'complete Tax JSON differs')
    else:
        outputs[case['case']] = result.stdout
        (out/('cli-'+case['case']+'.json')).write_bytes(result.stdout)
    row = dict(fixture=case['case'],variant=variant,repeat=repeat,seconds=seconds,command=command,source_sha256=case['source_sha256'],source_bytes=source.stat().st_size,stdout_sha256=sha(result.stdout),stdout_bytes=len(result.stdout))
    rows.append(row)
    (out/'cli-benchmark-raw.json').write_text(json.dumps(dict(metadata=metadata,runs=rows),indent=2)+'\n')
    print(json.dumps(dict(fixture=case['case'],variant=variant,repeat=repeat,seconds=seconds)),flush=True)
for case in plan['cases']:
    for variant in bins: run(case,variant,-1)
for repeat in range(6):
    for case in plan['cases']:
        for variant in (list(bins) if repeat%2==0 else list(reversed(bins))): run(case,variant,repeat)
summary=[]
for case in plan['cases']:
    stats={}
    for variant in bins:
        times=[row['seconds'] for row in rows if row['fixture']==case['case'] and row['variant']==variant and row['repeat']>=0]
        stats[variant]=dict(median=statistics.median(times),minimum=min(times),maximum=max(times),mean=statistics.mean(times),cv=statistics.stdev(times)/statistics.mean(times))
    summary.append(dict(fixture=case['case'],seconds=stats,ratio_baseline_over_candidate=stats['baseline']['median']/stats['candidate']['median'],complete_stdout_equal=True))
metadata['load_after']=list(os.getloadavg())
assert len(rows)==126
(out/'cli-benchmark-summary.json').write_text(json.dumps(dict(metadata=metadata,summary=summary),indent=2)+'\n')
print(json.dumps(summary,indent=2))
