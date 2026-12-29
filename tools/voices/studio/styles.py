"""The same person in other ways of singing: soft and pushed, by their own examples"""
import sys; sys.path.insert(0,__import__('os').path.dirname(__import__('os').path.abspath(__file__)))
from curve import *; from prompt import f0_of; import librosa
import os; V=os.path.join(os.environ['VOCALSET'],'FULL',''); AR=dict(a='AA1',e='EH1',i='IY1',o='OW1',u='UW1')
def example(s,how,vowels='aeiou',each=2.6):
    who=('fe' if s[0]=='f' else '')+'male'+s[1:]; xs=[];it=[]
    for v in vowels:
        for kind in ('arpeggios','scales'):
            try: x,sr=sf.read(V+f'{who}/{kind}/{how}/{s}_{kind}_{how}_{v}.wav'); break
            except Exception: x=None
        if x is None: continue
        x=x if x.ndim==1 else x.mean(1); x=librosa.resample(x,orig_sr=sr,target_sr=24000); e=librosa.feature.rms(y=x,hop_length=240)[0]; a=int(np.argmax(e>e.max()*.12))*240; a+=int(.6*24000) if len(x)-a>24000*(each+1.5) else 0; x=x[a:a+int(each*50)*480]; m=int(.02*24000); w=np.linspace(0,1,m); x[:m]*=w; x[-m:]*=w[::-1]
        xs.append(x); it.append(('en_'+AR[v],len(x)/24000,60,2))
    x=np.concatenate(xs).astype(np.float32); n=len(x)//480; return x[:n*480],it,f0_of(x)[:n],n
if __name__=='__main__':
    mf=load('model-mf.pt'); quiet=set('S T K P F TH SH CH HH'.split())
    for s in sys.argv[1].split(','):
        q=song(12 if s[0]=='m' else 0); T=sum(v[1] for v in q); N=int(T*50); g=tokens(q,N); t=0; notes=[]; un=[]
        for w,d,k,_ in q:
            if k:
                notes.append((t,t+d,k)); c=t
                for h in w[3:].split('-'):
                    if h[-1].isdigit(): break
                    if h in quiet: un.append((c,c+.07))
                    c+=.07
            t+=d
        zero=lambda t:[t[0],torch.zeros_like(t[1]),t[2],t[3]]; F0=np.pad(curve(notes,T,3,1.,un),(0,2))[:N]
        for how in ['breathy','belt','vibrato']:
            x,it,f,n=example(s,how); f=np.pad(f,(0,4))[:n]; x=x/x.std()*.1; pm=mel(mf,torch.tensor(x)); y=flow(mf,feats(mf,zero(tokens(it,n)),zero(g),f,F0),pm); sf.write(P+f'out/full_{how}_{s}.wav',vocode(mf,y).numpy(),24000)
