"""Review fixed-output confirmations without treating source IDs as correctness."""
import argparse
from pathlib import Path
import json

from fact_review_b1 import EXTRACTION_SHA
from fact_selection import CONTROLS, REVIEW_SHA
from hybrid import compact, digest, verified_bytes
from astra_direct import write_new

PAST='p3e-3b-fact-extraction-01'


def read(path):
    return json.loads(path.read_bytes())


def verified(root,path,sha):
    return json.loads(verified_bytes(root/path,sha))


def review_matching_b(source,out,slot):
    folder=out/slot
    fresh=read(folder/'extracted.json')
    old=verified(source,PAST+'/B1/extracted.json',EXTRACTION_SHA)
    if fresh!=old:
        raise ValueError('response differs; manual semantic review required')
    for new,old_key in (('H1','H1'),('H1-D','H1-D')):
        method,sha=CONTROLS[old_key]
        if read(folder/f'{new}.json')!=verified(source,PAST+f'/B1/{method}.json',sha):
            raise ValueError('paired selection differs')
    prior=verified(source,PAST+'/B1-semantic-review.json',REVIEW_SHA)
    analysis={
        'case':'B', 'basis':'complete item, source, importance and omission match with previously reviewed B1',
        'extracted_sha':digest(compact(fresh)),
        'points':{key:prior['points'][original] for key,original in
                  [('extracted','extracted'),('H1','H1'),('H1-D','H-size')]},
        'critical':{key:prior['critical'][original] for key,original in
                    [('extracted','extracted'),('H1','H1'),('H1-D','H-size')]},
        'observations':prior['observations'],
        'major':False,
        'state_cases':{
            '4-plan':{'source':'E046','H1':'latest retained','H1-D':'latest and old specific times absent; event and handoff retained'},
            '12-plan':{'source':'E158','H1':'latest retained','H1-D':'latest and old routes absent; event and handoff retained'},
            '9-plan':{'source':'E116,E118','H1':'earlier and latest retained','H1-D':'latest retained'},
            '7-handoff':{'source':'E085,E089','H1':'promise and cancellation retained','H1-D':'promise and cancellation retained'},
        },
        'items':[{k:v for k,v in item.items() if k not in ('stages',)} |
                 ({'stages':{k:item['stages'][o] for k,o in
                              [('extracted','extracted'),('H1','H1'),('H1-D','H-size')]}}
                  if 'stages' in item else {}) for item in prior['items']],
    }
    write_new(folder/'semantic-review.json',analysis)
    gate=analysis['points']['H1-D']
    passed=(gate['保持必須'][0]>=35 and gate['状態更新'][0]>=34
            and all(value['present'] for value in analysis['critical']['H1-D'].values()))
    write_new(folder/'review-gate.json',{'material_sha':analysis['extracted_sha'],'passed':passed,
                                        'major':False,'points':gate})

if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("source", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("slot", choices=("B1", "B2", "B3"))
    settings = parser.parse_args()
    review_matching_b(settings.source, settings.output, settings.slot)
