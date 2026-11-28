"""Explicit network inventory audit; never invoked by ordinary offline tests."""
import json
import urllib.request
from pathlib import Path
root=Path(__file__).parent
packages=sorted({(r['name'],r['version']) for r in json.loads((root/'licenses.json').read_text(encoding='utf-8-sig'))})
findings=[]
for offset in range(0,len(packages),100):
    batch=packages[offset:offset+100]
    queries=[{'package':{'name':name,'ecosystem':'crates.io'},'version':version} for name,version in batch]
    request=urllib.request.Request('https://api.osv.dev/v1/querybatch',data=json.dumps({'queries':queries}).encode(),headers={'Content-Type':'application/json'})
    with urllib.request.urlopen(request,timeout=30) as response: result=json.load(response)
    if len(result['results'])!=len(batch): raise ValueError('incomplete audit')
    for package,item in zip(batch,result['results']):
        if item.get('next_page_token'): raise ValueError('pagination requires follow-up; audit incomplete')
        if item.get('vulns'): findings.append({'name':package[0],'version':package[1],'vulns':item['vulns']})
print(json.dumps({'source':'https://api.osv.dev/v1/querybatch','date':'2026-11-28','packages':len(packages),'findings':findings},indent=2))
