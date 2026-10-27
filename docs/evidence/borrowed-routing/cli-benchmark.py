from pathlib import Path
import hashlib, json, os, statistics, subprocess, time

out = Path(__file__).parent
fixtures = Path('/tmp/axiom-scaling-audit')
bins = {'baseline': Path('/tmp/axiom-goal-axis-release-artifacts/native/axiom'), 'candidate': Path('/tmp/axiom-routing-release-artifacts/native/axiom')}
cpu = min(os.sched_getaffinity(0))
env = dict(os.environ, RAYON_NUM_THREADS='1')
cases = [f'{kind}-{count}' for count in [1000,4000,8000] for kind in ['global','scoped']]
rows, outputs = [], {}
def sha(data): return hashlib.sha256(data).hexdigest()
meta = dict(cpu=cpu, allowed_cpus=sorted(os.sched_getaffinity(0)), rayon_threads=1, repetitions=6, warmups=1, load_before=list(os.getloadavg()), artifacts={name:dict(path=str(path),sha256=sha(path.read_bytes())) for name,path in bins.items()})
def run(case, variant, repeat):
    source = fixtures/(case+'.ax')
    command = ['taskset','-c',str(cpu),str(bins[variant]),'-C',str(source),'--today','2026-01-31','--json','tax']
    start=time.perf_counter()
    result=subprocess.run(command, capture_output=True, env=env)
    seconds=time.perf_counter()-start
    assert result.returncode == 0, (command,result.stderr)
    assert result.stderr == b'', result.stderr
    table=json.loads(result.stdout)
    assert not table['diagnostics'], table
    if case in outputs:
        assert outputs[case] == result.stdout, (case,variant,'complete Tax JSON differs')
    else:
        outputs[case]=result.stdout
        (out/(case+'.json')).write_bytes(result.stdout)
    rows.append(dict(fixture=case,variant=variant,repeat=repeat,seconds=seconds,command=command,source_sha256=sha(source.read_bytes()),stdout_sha256=sha(result.stdout),stdout_bytes=len(result.stdout)))
    (out/'cli-benchmark-raw.json').write_text(json.dumps(dict(metadata=meta,runs=rows),indent=2)+'\n')
    print(json.dumps(dict(fixture=case,variant=variant,repeat=repeat,seconds=seconds)),flush=True)
for case in cases:
    for variant in bins: run(case,variant,-1)
for repeat in range(6):
    for case in cases:
        for variant in (list(bins) if repeat%2 == 0 else list(reversed(bins))):
            run(case,variant,repeat)
summary=[]
for case in cases:
    medians={variant:statistics.median(row['seconds'] for row in rows if row['fixture']==case and row['variant']==variant and row['repeat']>=0) for variant in bins}
    summary.append(dict(fixture=case,median_seconds=medians,ratio_baseline_over_candidate=medians['baseline']/medians['candidate'],complete_stdout_equal=True))
meta['load_after']=list(os.getloadavg())
(out/'cli-benchmark-summary.json').write_text(json.dumps(dict(metadata=meta,summary=summary),indent=2)+'\n')
print(json.dumps(summary,indent=2))
