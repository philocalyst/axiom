from pathlib import Path
import hashlib
import json
import os
import statistics
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parent
EVIDENCE = ROOT / 'timing-evidence'
FIXTURES = Path('/tmp/axiom-frontier-performance')
OUTPUT = Path('/tmp/axiom-frontier-build')
variants = ['baseline', 'candidate']


def sha(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def plan():
    EVIDENCE.mkdir(exist_ok=True)
    FIXTURES.mkdir(exist_ok=True)
    rows = []
    for n in [1000, 4000, 16000]:
        for mode in ['peak', 'none', 'days']:
            text = 'base USD\nentity client\naccount checking\n'
            if mode != 'none':
                expression = ('value(peak(self.balance, ever), USD)' if mode == 'peak'
                              else 'days(true, ever)')
                text += '  law inspect\n    on in\n    count ' + expression + ' as observed\n'
            text += '2026-01-05 checking <- client 1 USD\n' * n
            source = FIXTURES / (mode + '-' + str(n) + '.ax')
            source.write_text(text)
            rows.append({'case':source.stem, 'n':n, 'mode':mode, 'source':str(source),
                         'source_bytes':source.stat().st_size, 'source_sha256':sha(source),
                         'commands':{variant:['taskset','-c','0',str(OUTPUT / ('release-' + variant)),
                                               str(source),mode] for variant in variants}})
    result = {'cpu':0, 'rayon_threads':1, 'warmups_per_variant':1, 'alternating_pairs':6,
              'drivers':{variant:{'path':str(OUTPUT / ('release-' + variant)),
                                 'sha256':sha(OUTPUT / ('release-' + variant))} for variant in variants},
              'driver_source_sha256':sha(ROOT / 'release-driver.rs'),
              'patch_sha256':sha(ROOT / 'candidate.patch'), 'cases':rows}
    (EVIDENCE / 'plan.json').write_text(json.dumps(result,indent=2)+'\n')
    return result


configuration = plan()
if '--run' not in sys.argv:
    print(EVIDENCE / 'plan.json')
    sys.exit(0)
assert 0 in os.sched_getaffinity(0)
environment = {'RAYON_NUM_THREADS':'1'}
summary = []
for case in configuration['cases']:
    expected = None
    samples = {variant:[] for variant in variants}
    rounds = [('warmup', variants)] + [(str(i + 1), variants if i % 2 == 0 else variants[::-1])
                                      for i in range(configuration['alternating_pairs'])]
    for iteration, order in rounds:
        for variant in order:
            command = case['commands'][variant]
            started = time.perf_counter()
            result = subprocess.run(command, env=dict(os.environ,**environment),capture_output=True,text=True)
            seconds = time.perf_counter() - started
            record = {'command':command,'environment':environment,'returncode':result.returncode,
                      'seconds':seconds,'stdout':result.stdout,'stderr':result.stderr,
                      'source_sha256':case['source_sha256'],'driver_sha256':configuration['drivers'][variant]['sha256']}
            file = EVIDENCE / (case['case'] + '-' + iteration + '-' + variant + '.json')
            file.write_text(json.dumps(record,indent=2)+'\n')
            if result.returncode:
                print(result.stderr[-12000:]);sys.exit(result.returncode)
            value = json.loads(result.stdout)
            financial = {key:item for key,item in value.items()
                         if key not in {'compile_seconds','evaluation_seconds'}}
            if expected is None: expected = financial
            assert financial == expected,(case['case'],iteration,variant)
            if iteration != 'warmup':
                samples[variant].append({'whole':seconds,'fold':value['evaluation_seconds'],
                                         'compile':value['compile_seconds']})
            print(case['case'],iteration,variant,'ok',flush=True)
    row = {'case':case['case'],'n':case['n'],'mode':case['mode'],'financial':expected,'samples':samples}
    row['median'] = {variant:{key:statistics.median(sample[key] for sample in samples[variant])
                              for key in ['whole','fold','compile']} for variant in variants}
    row['ratio'] = {key:row['median']['baseline'][key] / row['median']['candidate'][key]
                    for key in ['whole','fold']}
    summary.append(row)
    (EVIDENCE / 'measurements.json').write_text(json.dumps({'plan':configuration,'results':summary},indent=2)+'\n')
    print(case['case'],row['median'],row['ratio'],flush=True)
