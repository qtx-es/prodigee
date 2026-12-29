import sys,time; sys.path.insert(0,__import__('os').path.dirname(__import__('os').path.abspath(__file__)))
import train_es as T, net
from net import *; from prompt import prompt; import soundfile as sf
torch.set_grad_enabled(False); torch.set_num_threads(int(sys.argv[4]) if len(sys.argv)>4 else 10)
"""NAME singers old|new : with the front NAME; the example is read by the old one or by the new one"""
base=load('model-mf.pt'); sd=dict(base); sd.update(torch.load(P+f'ck/{sys.argv[1]}.pt')); how=sys.argv[3]
B=60/82/4
S={'stay':([(0,70,5.6),(6,74,5.6),(12,72,1.9),(14,70,1.9),(16,72,3.8),(20,69,3.8),(24,65,7),(32,70,3.8),(36,69,3.8),(40,67,7),(48,70,3.8),(52,69,3.8),(56,65,6.5)],'b-e-n b-e-n k-e l-a n-o C-e b-a d-a-m-e l-u-T d-a m-e b-o-T'.split()),
 'run':([(i*2+(i//10)*4,n,1.9) for i,n in enumerate([67,69,70,70,69,67,65,67,69,67, 70,72,74,74,72,70,69,70,72,70])],'l-a k-a Y-e d-o-r m-i D-a r-e-s p-i r-a s-o n-a D-j-e m-e s-p-e r-a e-n l-a p-w-e-r t-a'.split())}
def items(notes,words,down):
    o=[('<SP>',.3,0,1)];t=0
    for (a,n,l),w in zip(notes,words):
        if a*B-t>.02: o.append(('<SP>',a*B-t,0,1)) if a*B-t>.12 else o.__setitem__(-1,(o[-1][0],o[-1][1]+a*B-t,*o[-1][2:]))
        o.append(('es_'+w,l*B,n-down,2)); t=(a+l)*B
    return o+[('<SP>',.4,0,1)]
DUR=dict(C=.13,x=.13,T=.13,f=.13,s=.13,R=.115,J=.115,m=.09,b=.055,d=.055,B=.055,r=.055,D=.055)
def when(q):
    o=[];t=0
    for w,d,n,k in q:
        if w[:3]!='es_': o.append(None); t+=d; continue
        p=w[3:].split('-'); h=next((i for i,x in enumerate(p) if x in 'aeiou'),0); r=sum(DUR.get(x,.075) for i,x in enumerate(p) if i!=h); z=min(1,.65*d/max(r,1e-9)); a=[];c=t
        for i,x in enumerate(p): a.append(c); c+=(d-r*z) if i==h else DUR.get(x,.075)*z
        o.append(a); t+=d
    return o
def lead(q):
    # the vowel on the beat: what is before it comes sooner
    q=[list(x) for x in q]
    for i in range(1,len(q)):
        if q[i][0][:3]!='es_': continue
        l=0
        for x in q[i][0][3:].split('-'):
            if x in 'aeiou': break
            l+=DUR.get(x,.075)
        l=min(l,.24,q[i-1][1]*.4); q[i-1][1]-=l; q[i][1]+=l
    return [tuple(x) for x in q]
def front(sd,x): return lin(sd,'cfm_decoder.model.cond_emb',x)
for s in sys.argv[2].split(','):
    x,it,f,n=prompt(s); pm=mel(sd,torch.tensor(x)); low=12 if s[0]=='m' else 0
    for name,(nt,w) in S.items():
        q=lead(items(nt,w,low)); N=int(sum(v[1] for v in q)*50); p,g=net.tokens(it,n),net.tokens(q,N,when(q))
        if how=='new': y=flow(sd,feats(sd,p,g),pm)
        else:
            c=torch.cat([front(base,feats(base,p,g))[:n],front(sd,feats(sd,p,g))[n:]])
            cond=mlp(sd,D+'cond_mlp',c); y=torch.randn(N,128,generator=torch.Generator().manual_seed(1))
            for i in range(4): y=y+.25*step(sd,torch.cat([pm,y]),cond,torch.tensor(i*.25),torch.tensor(.25))[n:]
        sf.write(P+f'out/sg_{sys.argv[1]}_{how}_{s}_{name}.wav',vocode(sd,y).numpy(),24000)
