from pathlib import Path
import hashlib,shutil,json,subprocess
r=Path('/workspace/axiom');o=Path('/tmp/axiom-final-release');rows=[]
pairs=[(Path('/tmp/axiom-final-target/release/axiom'),'native/axiom'),(Path('/tmp/axiom-final-target/release/examples/preview'),'native/preview'),(Path('/tmp/axiom-final-wasm-target/wasm32-unknown-unknown/release/axiom_web.wasm'),'raw/serial.wasm'),(Path('/tmp/axiom-final-thread-target/wasm32-unknown-unknown/release/axiom_web.wasm'),'raw/threaded.wasm')]
for folder,target in [('web/pkg','pkg'),('web/public/pkg-threads','pkg-threads'),('web/dist','dist')]:
 pairs.extend((p,str(Path(target)/p.relative_to(r/folder))) for p in sorted((r/folder).rglob('*')) if p.is_file())
for p,relative in pairs:
 q=o/relative;q.parent.mkdir(parents=True,exist_ok=True);shutil.copy2(p,q)
 assert q.read_bytes()==p.read_bytes()
 rows.append({'path':relative,'bytes':q.stat().st_size,'mode':oct(q.stat().st_mode & 0o777),'sha256':hashlib.sha256(q.read_bytes()).hexdigest()})
report={'source_commit':subprocess.check_output(['git','rev-parse','HEAD'],cwd=r,text=True).strip(),'files':rows,'bytes':sum(x['bytes'] for x in rows)}
Path('/tmp/axiom-final-validation/complete-release-pins.json').write_text(json.dumps(report,indent=2)+'\n');print(len(rows),'frozen files',report['bytes'],'bytes')
