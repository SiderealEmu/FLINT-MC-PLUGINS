"""Finds the biomes' handicaps: how far each is held back so that all get their share.

    python3 tools/emberdeep/shares.py      (needs numpy; copy the line it prints into biomes.py)
"""
import os, sys
import numpy as np
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import plants,biomes
B=biomes.BIOMES; rng=np.random.default_rng(1); n=60000
P=np.stack([rng.normal(0,.33,n),rng.normal(0,.33,n),rng.normal(0,.33,n),1-6*abs(rng.normal(0,.33,n)),rng.uniform(.28,.88,n)],1)
rows=[(b['id'],p) for b in B for p in b['at']]
def d(p):
    t=0
    for i,(k,df) in enumerate([('t',[-2,2]),('g',[-2,2]),('h',[-2,2]),('r',[-2,.72]),('y',[0,1])]):
        v=p.get(k,df); a,b=v if isinstance(v,list) else (v,v)
        x=P[:,i]; t=t+np.maximum(0,np.maximum(a-x,x-b))**2
    return t
D=np.stack([d(p) for _,p in rows],1); ids=[b['id'] for b in B]; own=np.array([ids.index(i) for i,_ in rows])
def share(o2): return np.bincount(own[np.argmin(D+o2[own]**2,1)],minlength=len(ids))/n
target = np.array([.045 if i.startswith('minecraft') else .07 for i in ids]); target/=target.sum()
q=np.zeros(len(ids))

for it in range(400):
    s=share(np.sqrt(q)); q=q+.02*(s-target); q-=q.min()
o=np.sqrt(q); s=share(o)
for i, b in zip(ids, s): print('%-28s %.3f' % (i, b))
print('HANDICAP =', {i.split(':')[1]: round(float(x), 3) for i, x in zip(ids, o)})
