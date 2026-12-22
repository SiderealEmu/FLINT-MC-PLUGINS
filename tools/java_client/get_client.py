import json,os,sys,hashlib,urllib.request
from concurrent.futures import ThreadPoolExecutor

# Downloads the Java game 26.4.1 (libraries and assets, without sounds) into /tmp/mc and
# writes its class path to /tmp/mc/cp. Run by setup.sh.
R='/tmp/mc'
versions=json.load(urllib.request.urlopen('https://piston-meta.mojang.com/mc/game/version_manifest_v2.json'))['versions']
v=json.load(urllib.request.urlopen(next(x['url'] for x in versions if x['id']=='26.4.1')))
def get(u,p,sha):
    if os.path.exists(p) and hashlib.sha1(open(p,'rb').read()).hexdigest()==sha: return
    os.makedirs(os.path.dirname(p),exist_ok=True)
    for i in range(4):
        try:
            d=urllib.request.urlopen(u,timeout=60).read(); break
        except Exception as e:
            err=e
    else: return f'{u} {err}'
    if hashlib.sha1(d).hexdigest()!=sha: return 'bad sum '+u
    open(p,'wb').write(d)
c=v['downloads']['client']; jobs=[(c['url'],R+'/client.jar',c['sha1'])];cp=[]
for l in v['libraries']:
    ok=True
    for r in l.get('rules',[]):
        os_=r.get('os',{}).get('name'); m=os_ in (None,'linux'); ok = (r['action']=='allow') if m else (ok if r['action']!='allow' else False)
    a=l.get('downloads',{}).get('artifact')
    if not ok or not a or 'aarch' in l['name'] or 'arm64' in l['name']: continue
    p=f"{R}/lib/{a['path']}"; cp.append(p); jobs.append((a['url'],p,a['sha1']))
ai=v['assetIndex']; ip=f"{R}/assets/indexes/{ai['id']}.json"; err=get(ai['url'],ip,ai['sha1'])
if err: sys.exit(err)
n=0
for k,o in json.load(open(ip))['objects'].items():
    if k.startswith('minecraft/sounds/'): continue   # not needed to look at things
    h=o['hash']; n+=o['size']; jobs.append((f"https://resources.download.minecraft.net/{h[:2]}/{h}",f"{R}/assets/objects/{h[:2]}/{h}",h))
print(len(jobs),n)
with ThreadPoolExecutor(16) as ex: bad=[x for x in ex.map(lambda j:get(*j),jobs) if x]
if bad: sys.exit(f'{len(bad)} files failed: {bad[:5]}')
open(R+'/cp','w').write(':'.join(cp+[R+'/client.jar']))
