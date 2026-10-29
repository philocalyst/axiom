from pathlib import Path
import hashlib,json,subprocess
r=Path('/tmp/axiom-final-validation'); binary=Path('/tmp/axiom-final-target/release/axiom')
old=json.loads(Path('/workspace/axiom-frontier-root-integration/source-corpus-admission.json').read_text())
manifest=json.loads(Path('/workspace/axiom-source-case-bridge/manifest.json').read_text())
cases={c['id']:c for c in manifest['cases']}; rows=[]; differences=[]
for prior in old['cases']:
 c=cases[prior['case']]; p=Path(prior['command'][2])/'axiom.ax'
 assert hashlib.sha256(p.read_bytes()).hexdigest()==c['source_sha256'],p
 cmd=[str(binary),*prior['command'][1:]]
 result=subprocess.run(cmd,capture_output=True,timeout=60)
 digest=hashlib.sha256(result.stdout).hexdigest()
 same=digest==prior['stdout_sha256']
 row={'case':prior['case'],'command':cmd,'exit':result.returncode,'stdout_sha256':digest,'equal':same}; rows.append(row)
 if not same:
  differences.append(row);(r/('source-case-'+prior['case']+'.json')).write_bytes(result.stdout)
report={'binary_sha256':hashlib.sha256(binary.read_bytes()).hexdigest(),'comparison':'same source inputs and complete check stdout versus pinned8a0 artifact; original Rust assertions not replayed','passed':sum(x['equal'] for x in rows),'differences':differences,'cases':rows}
(r/'source-corpus-admission.json').write_text(json.dumps(report,indent=2)+'\n')
print(report['passed'],'/',len(rows),'source cases exact',flush=True)
assert not differences
