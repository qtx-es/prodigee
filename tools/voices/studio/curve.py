"""The pitch as somebody would sing it, given to the short network. WHO THREADS"""
import sys; sys.path.insert(0,__import__('os').path.dirname(__import__('os').path.abspath(__file__)))
from full import *
from scipy.ndimage import gaussian_filter1d as G
def slow(r,n,hz,fps=200): 
    x=G(r.standard_normal(n+400),fps/(2*np.pi*hz))[200:-200]; return x/(x.std()+1e-9)
def curve(notes,total,seed=1,much=1.,unvoiced=(),fps=200):
    """notes: (start, end, key) in seconds -> hertz at 50 a second"""
    r=np.random.default_rng(seed); n=int(total*fps); goal=np.zeros(n); on=np.zeros(n,bool); vib=np.zeros(n)
    phase=0.; wide=np.zeros(n); rate=np.full(n,5.6)
    for i,(a,b,k) in enumerate(notes):
        first=i==0 or a-notes[i-1][1]>.1; last=i+1==len(notes) or notes[i+1][0]-b>.1
        lead=0 if first else min(.05,.3*(a-notes[i-1][0])); s,e=int((a-lead)*fps),int(b*fps); off=r.normal(0,.05)
        goal[s:e]=k+off; on[int(a*fps):e]=True
        if i==0: goal[:s]=k+off
        elif first: goal[int(notes[i-1][1]*fps):s]=k+off
        t=np.arange(e-s)/fps; d=b-a
        if first: goal[s:e]-=r.uniform(.8,2.)*much*np.exp(-t/.045)
        elif r.random()<.35 and d>.3: goal[s:e]-=r.uniform(.2,.7)*much*np.exp(-t/.07)
        if d>.45:
            start=r.uniform(.22,.38)*min(1.3,d**.5+.2); w=r.uniform(.38,.62)*much*(1. if d>.9 else .6)
            wide[s:e]=w*np.clip((t-start)/r.uniform(.3,.5),0,1)**1.3; rate[s:e]=r.uniform(5.3,6.)+.5*np.clip((t-d*.6)/(d*.4),0,1)
            if last: wide[s:e]*=np.clip((d-t)/.12,.3,1)
        if last:
            m=min(int(.13*fps),e-s); goal[e-m:e]-=r.uniform(.3,1.4)*much*np.linspace(0,1,m)**2
        goal[e:]=goal[e-1]
    # the throat arrives late and goes a little over
    y=np.zeros(n); p=goal[0]; v=0.; w,z=34.,.62
    for i in range(n):
        for _ in range(2): v+=(w*w*(goal[i]-p)-2*z*w*v)/(2*fps); p+=v/(2*fps)
        y[i]=p
    wide=G(wide,.04*fps); ph=2*np.pi*np.cumsum(rate*(1+.035*slow(r,n,1.2)))/fps
    y+=wide*(1+.18*slow(r,n,1.5))*(np.sin(ph)+.08*np.sin(2*ph))
    y+=much*(.07*slow(r,n,.5)+.045*slow(r,n,3)+.035*slow(r,n,9)+.03*slow(r,n,20))
    f=440*2**((y-69)/12); f[~on]=0
    for a,b in unvoiced: f[int(a*fps):int(b*fps)]=0
    return f[::fps//50][:int(total*50)].astype(np.float32)
if __name__=='__main__':
    mf=load('model-mf.pt'); quiet=set('S T K P F TH SH CH HH'.split())
    for s in sys.argv[1].split(','):
        x,it,f,n=prompt(s); q=song(12 if s[0]=='m' else 0); T=sum(v[1] for v in q); N=int(T*50); pm=mel(mf,torch.tensor(x)); p,g=tokens(it,n),tokens(q,N)
        t=0; notes=[]; un=[]
        for w,d,k,_ in q:
            if k:
                notes.append((t,t+d,k)); c=t
                for h in w[3:].split('-'):
                    if h[-1].isdigit(): break
                    if h in quiet: un.append((c,c+.07))
                    c+=.07
            t+=d
        zero=lambda t:[t[0],torch.zeros_like(t[1]),t[2],t[3]]
        for name,much,u,score in [('c1',1.,(),0),('c1u',1.,un,0),('c1n',1.,(),1),('c14',1.4,(),0)]:
            F0=np.pad(curve(notes,T,3,much,u),(0,2))[:N]; a,b=(p,g) if score else (zero(p),zero(g))
            y=flow(mf,feats(mf,a,b,f,F0),pm); sf.write(P+f'out/full_{name}_{s}.wav',vocode(mf,y).numpy(),24000)
