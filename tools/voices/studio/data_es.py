import sys,glob,os,pickle; sys.path.insert(0,__import__('os').path.dirname(__import__('os').path.abspath(__file__)))
from prompt import *; import librosa
from concurrent.futures import ProcessPoolExecutor
V=os.path.join(os.environ['VOICE_READ'],'')
ES={"a":"a","ã":"a","e":"e","ẽ":"e","i":"i","ĩ":"i","o":"o","õ":"o","u":"u","ũ":"u","j":"j","w":"w","p":"p","t̪":"t","t":"t","k":"k","c":"k","b":"b","d̪":"d","d":"d","ɡ":"g","ɟ":"g","β":"B","v":"B","ð":"D","ɣ":"G","tʃ":"C","f":"f","s":"s","z":"s","ʃ":"s","θ":"T","x":"x","h":"x","ç":"x","m":"m","ɱ":"m","n":"n","ŋ":"n","ɲ":"J","l":"l","ʎ":"Y","ʝ":"Y","ɟʝ":"Y","ɾ":"r","r":"R"}
def syll(ps):
    """[(a,b,sound)] of a word -> its syllables"""
    n=[i for i,p in enumerate(ps) if p[2] in 'aeiou']
    if not n: return [ps]
    cut=[0]
    for x,y in zip(n,n[1:]):
        c=y-x-1; m=[p[2] for p in ps[x+1:y]]
        if c==0: k=y
        else:
            k=y-1
            if m[-1] in 'jw' and c>1: k=y-2
            if k-1>x and ps[k][2] in 'lr' and ps[k-1][2] in 'pbBtdDkgGf': k-=1
        cut.append(k)
    return [ps[a:b] for a,b in zip(cut,cut[1:]+[len(ps)])]
def one(j):
    src,s=j; p=glob.glob(V+f'align/{src}/s/{s}.wav')+glob.glob(V+f'align/{src}/s/{s}.flac'); x,sr=sf.read(p[0]); x=x if x.ndim==1 else x[:,0]
    x=librosa.resample(x,orig_sr=sr,target_sr=24000); x=x/abs(x).max()*.6; txt=open(V+f'out/{src}/s/{s}.TextGrid').read()
    if 'spn' in txt: return None
    import unicodedata; N_=lambda p: unicodedata.normalize('NFC',p); E_={N_(k):v for k,v in ES.items()}
    ph=[(a,b,E_.get(N_(p),'')) for a,b,p in tier(txt,'phones')]; N=len(x)//480; f=f0_of(x); f=np.pad(f,(0,9))[:N]; it=[]
    for a,b,w in tier(txt,'words'):
        q=[p for p in ph if p[0]>=a-1e-4 and p[1]<=b+1e-4]
        if not w or not all(p[2] for p in q): it.append(('<SP>',a,b,0,1,None)); continue
        for y in syll(q):
            g=f[int(y[0][0]*50):int(y[-1][1]*50)]; g=g[g>0]; n=int(round(69+12*np.log2(np.median(g)/440))) if len(g) else 0
            it.append(('es_'+'-'.join(p[2] for p in y),y[0][0],y[-1][1],n,2,[(p[0],p[1],p[2] in 'aeiou') for p in y]))
    return dict(id=src+'/'+s,wav=x[:N*480].astype(np.float32),f0=f.astype(np.float32),items=[(w,b-a,n,k) for w,a,b,n,k,_ in it],phones=[v for *_,v in it],starts=[q[1] for q in it],N=N)
if __name__=='__main__':
    js=[(s,os.path.basename(f)[:-9]) for s in ['es_F','es_M'] for f in sorted(glob.glob(V+f'out/{s}/s/*.TextGrid'))]
    with ProcessPoolExecutor(40) as e: r=[q for q in e.map(one,js,chunksize=8) if q]
    pickle.dump(r,open(P+'out/data_es3.pkl','wb')); print(len(r),sum(q['N'] for q in r)/50/60,'min'); print(r[0]['items'])
    n=[sum(k!='<SP>' for k,*_ in q['items']) for q in r]; print('syllables',sum(n))
