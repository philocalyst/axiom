from pathlib import Path
import re,json
r=Path(__file__).parent
for mode in ('workspace','serial'):
 p=r/(mode+'-tests')
 if not (p/'manifest.json').exists():continue
 m=json.loads((p/'manifest.json').read_text());totals={'commands':len(m),'tests':0,'doctests':0,'all_passed':all(x['status']==0 for x in m)}
 for row in m:
  n=sum(map(int,re.findall(r'test result: ok\. (\d+) passed',(p/(row['label']+'.log')).read_text())))
  totals['doctests' if row['label']=='documentation' else 'tests']+=n
 (r/(mode+'-totals.json')).write_text(json.dumps(totals,indent=2)+'\n');print(mode,totals)
