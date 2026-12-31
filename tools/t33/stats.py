"""Summarize elapsed ns, KiB, CPU percent and requests/s. Trial zero is warm-up."""
import csv
import json
import math
from collections import defaultdict
from pathlib import Path
import sys

d=Path(sys.argv[1])
out=Path(sys.argv[2])
out.mkdir(parents=True,exist_ok=True)
fields=['n','tag','case','size','metric']
def report(name,cases):
    with (out/(name+'.csv')).open('w') as f:
        table=csv.writer(f,lineterminator='\n')
        table.writerow(fields+['samples','p50','p95','p99','max'])
        for key,values in sorted(cases.items()):
            v=sorted(values)
            table.writerow([*key,len(v),*[v[math.ceil(len(v)*p/100)-1] for p in (50,95,99,100)]])

def memory():
    samples=defaultdict(list)
    for line in (d/'memory.csv').open():
        name,*vals=line.strip().split(',')
        if name=='case':
            table,n,trial,size=vals
            key=(int(n),'A' if size=='0' else 'B',table,int(size))
            continue
        if trial=='0':
            continue
        if name=='page':
            samples[key+('lock',)].append(int(vals[1]))
            name='read'
        samples[key+(name,)].append(int(vals[0]))
    assert len([k for k in samples if k[-1]=='scan' and len(samples[k])==5])==48
    report('memory',samples)

def linux():
    samples=defaultdict(list)
    rounds=defaultdict(list)
    for file in ['perf','trace']:
        for line in (d/file).open():
            if not line.startswith('DATA '):
                continue
            r=json.loads(line[5:])
            if not r.get('trial'):
                continue
            name=r['kind']
            key=(r['n'],r['tag'],name,0 if r['tag'][0]=='A' else 256)
            def add(metric,v):
                samples[key+(metric,)].append(v)
                rounds[key+(metric,r['trial'])].append(v)
            for field in ['cpu','rate','peak','rss','pss','first','total','release','commit','visible','kernel','execute']:
                if field in r:
                    add(field,r[field])
            for row in r.get('rows',[]):
                for field,v in zip(['first','total','query','execute','frames'],row):
                    add(field,v)
            for row in r.get('reads',[]):
                for field,v in zip(['lock','read','format_residual'],row):
                    add(field,int(v))
            for size,send in r.get('sends',[]):
                add('wire_bytes',int(size))
                add('send',int(send))
            if name.startswith('P6-'):
                for field in ('commit','visible'):
                    samples[key[:2]+('P6',key[3],field)].append(r[field])
    assert len([k for k in samples if k[2]=='P1' and k[-1]=='rate' and len(samples[k])==5])==8
    report('linux',samples)
    fields.append('trial')
    report('rounds',rounds)

if (d/'memory.csv').exists():
    memory()
if (d/'trace').exists():
    linux()
