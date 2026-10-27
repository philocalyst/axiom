from pathlib import Path
import hashlib
import json

root = Path(__file__).resolve().parent / 'evidence'
rows = {}
for variant in ['baseline', 'candidate']:
    records = []
    for line in (root / ('trial-' + variant + '.run.stdout')).read_text().splitlines():
        if 'FRONTIER_TRIAL ' in line:
            records.append(json.loads(line.split('FRONTIER_TRIAL ', 1)[1]))
    assert len(records) == 6
    assert [(row['n'], row['mode']) for row in records] == [
        (n, mode) for n in [128, 512, 2048] for mode in ['cold', 'compatible-closed']]
    rows[variant] = records
for baseline, candidate in zip(rows['baseline'], rows['candidate']):
    for field in ['mode', 'n', 'trials', 'raw', 'canonical']:
        assert baseline[field] == candidate[field], (baseline['n'], baseline['mode'], field)
    assert len(baseline['raw']) == len(baseline['canonical']) == baseline['trials'] == 16
    assert baseline['repeated'][0] >= baseline['n'] * baseline['trials']
    assert candidate['repeated'] == [0, 0, 0]
    assert baseline['rebase'][2] == candidate['rebase'][2] == int(baseline['mode'] == 'compatible-closed')
result = {'cases':6, 'trials_per_variant':96, 'raw_and_canonical_hashes_exact':True,
          'counter_tuple':['linked_samples_visited','candidate_rebuild_rows','compatible_branch_hits'],
          'raw_stdout_sha256':{variant:hashlib.sha256((root / ('trial-' + variant + '.run.stdout')).read_bytes()).hexdigest()
                               for variant in rows}, 'records':rows}
(root / 'trial-comparison.json').write_text(json.dumps(result, indent=2) + '\n')
print('6 cases / 96 trials per variant: raw and canonical financial hashes exactly match')
