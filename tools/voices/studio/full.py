"""The full network against the short one, with the same phrases. WHO THREADS"""
import sys,time,os; sys.path.insert(0,__import__('os').path.dirname(__import__('os').path.abspath(__file__)))
from net import *; from prompt import prompt; import soundfile as sf
torch.set_grad_enabled(False); torch.set_num_threads(int(sys.argv[2]))
B=60/82/4
AT=[(0,70,5.6),(6,74,5.6),(12,72,1.9),(14,70,1.9),(16,72,3.8),(20,69,3.8),(24,65,7)]
W='S-T-EY1 S-T-EY1 T-IH1-L DH-AH0 S-T-AO1-R-M G-OW1-Z B-AY1'.split()
def song(low):
    q=[('<SP>',.3,0,1)]
    for (a,k,l),w in zip(AT,W): q.append(('en_'+w,(l if l==7 else round(l+.3))*B,k-low,2))
    return q+[('<SP>',.4,0,1)]
def guided(sd,x,pm,steps,cfg,seed=1):
    f=lambda x:mlp(sd,D+'cond_mlp',x); c=f(lin(sd,'cfm_decoder.model.cond_emb',x)); n=len(pm); z=f(torch.zeros(len(x)-n,1024))
    y=torch.randn(len(x)-n,128,generator=torch.Generator().manual_seed(seed)); h=1/steps
    for i in range(steps):
        t=torch.tensor((i+.5)*h); v=step(sd,torch.cat([pm,y]),c,t,None)[n:]
        if cfg:
            u=step(sd,y,z,t,None); g=v+cfg*(v-u); v=.75*g*v.std()/g.std()+.25*g
        y=y+h*v
    return y
if __name__=='__main__':
    mf,big=load('model-mf.pt'),load('model.pt')
    for s in sys.argv[1].split(','):
        x,it,f,n=prompt(s); q=song(12 if s[0]=='m' else 0); N=int(sum(v[1] for v in q)*50); p,g=tokens(it,n),tokens(q,N)
        for name,sd,how in [('mf4',mf,lambda:flow(mf,feats(mf,p,g),pm)),('mf16',mf,lambda:flow(mf,feats(mf,p,g),pm,16)),('big16_1',big,lambda:guided(big,feats(big,p,g),pm,16,1.)),('big32_3',big,lambda:guided(big,feats(big,p,g),pm,32,3.))]:
            pm=mel(sd,torch.tensor(x)); t=time.time(); y=how(); print(s,name,round(time.time()-t,1),'s for',N/50,flush=True)
            sf.write(P+f'out/full_{name}_{s}.wav',vocode(sd,y).numpy(),24000)
