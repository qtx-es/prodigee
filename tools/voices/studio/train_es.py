"""Teaches the part that reads (sounds, and four small layers) to say Spanish. The rest stays as it was."""
import sys,time,pickle,random,os; sys.path.insert(0,__import__('os').path.dirname(__import__('os').path.abspath(__file__)))
from net import *
import net
torch.set_num_threads(int(os.environ.get('T','23'))); torch.manual_seed(0); random.seed(0)
SOUNDS='aeioujwptkbdgBDGCfsTxmnJlYrR'
INIT=dict(zip(SOUNDS,'AA1 EH1 IY1 OW1 UW1 Y W P T K B D G V DH G CH F S TH HH M N N L Y D R'.split()))
for i,s in enumerate(SOUNDS): PH['es_'+s]=2830+i
def tokens_es(items,frames): return tokens(items,frames)
_split=net.tokens
def tokens(items,frames,when=None):
    """when: for each item, the seconds where its sounds start; without it, they go round as in English"""
    ph=['<PAD>'];pi=[0];ty=[1];m=np.zeros(frames,int);t=0.;at=1; rnd=lambda s:min(int(np.round(s*50)),frames)
    for x,(w,d,n,k) in enumerate(items):
        L=w[:3]; p=[L+q for q in w[3:].split('-')]+['<SEP>'] if L in('en_','es_') else [w]; j=len(p)
        i,end=rnd(t),(rnd(t+d) if x+1<len(items) else frames)
        if L=='es_':
            s=[t]+[float(v) for v in when[x][1:]]+[t+d]
            for q in range(j-1): m[rnd(s[q]):rnd(s[q+1])]=at+1+q
        elif i<end:
            m[i]=at; q=i+1
            while q+j<end: m[q:q+j]=np.arange(at,at+j)+1; q+=j
            m[end-1]=at+j+1
        q=['<BOW>']+p+['<EOW>']; ph+=q; pi+=[n]*len(q); ty+=[k]*len(q); at+=j+2; t+=d
    for q in range(1,frames):
        if m[q]==0 : m[q]=m[q-1]
    return [torch.tensor(v) for v in ([PH[x] for x in ph],pi,ty,m)]
net.tokens=tokens
FRONT=['note_text_encoder.weight','cfm_decoder.model.cond_emb.weight','cfm_decoder.model.cond_emb.bias']+[f'preflow.{i}.{n}' for i in range(4) for n in ['dwconv.weight','dwconv.bias','norm.weight','norm.bias','pwconv1.weight','pwconv1.bias','grn.gamma','grn.beta','pwconv2.weight','pwconv2.bias']]
MORE=[D+f'layers.{i}.{n}' for i in range(22) for n in ['self_attn.q_proj','self_attn.k_proj','self_attn.v_proj','self_attn.o_proj','mlp.gate_proj','mlp.down_proj']]
R=16
def more(sd):
    """a little that is added inside of the network"""
    for k in MORE:
        o,i=sd[k+'.weight'].shape; sd[k+'.down']=torch.randn(R,i)/math.sqrt(i); sd[k+'.up']=torch.zeros(o,R)
def start(sd):
    e=sd['note_text_encoder.weight'].clone()
    for s in SOUNDS: e[PH['es_'+s]]=e[PH['en_'+INIT[s]]]
    sd['note_text_encoder.weight']=e
def longer(q,most=380):
    """the same sentence with some of its vowels held, as when it is sung"""
    N=q['N']; grow=np.ones(N); left=most-N; items=list(q['items'])
    share=random.choice([.25,.5,.9])
    for v in q['phones']:
        for a,b,vowel in v or []:
            if not vowel or random.random()>share or left<12: continue
            a,b=int(a*50),int(np.ceil(b*50)); n=b-a
            if n<3 or b>N: continue
            c,d=a+max(1,int(n*.35)),b-max(1,int(n*.3)); d=max(d,c+1); extra=min(left,random.randint(6,45) if random.random()<.8 else random.randint(45,90))
            grow[c:d]+=extra/(d-c); left-=extra
    ends=np.concatenate([[0],np.cumsum(grow)]); M=int(round(ends[-1])); src=np.interp(np.arange(M)+.5,ends,np.arange(N+1))-.5
    src=np.clip(src,0,N-1); i=np.floor(src).astype(int); j=np.minimum(i+1,N-1); t=(src-i).astype(np.float32); m=q['mel']; w=torch.tensor(t)[:,None]
    f0,f1=q['f0'][i],q['f0'][j]; f=np.where((f0>0)&(f1>0),f0+(f1-f0)*t,np.where(t<.5,f0,f1))
    when=lambda s: float(np.interp(s*50,np.arange(N+1),ends)/50)
    st=[when(s) for s in q['starts']]; en=[when(s+it[1]) for s,it in zip(q['starts'],items)]
    return dict(id=q['id'],N=M,mel=m[i]*(1-w)+m[j]*w,f0=f.astype(np.float32),items=[(w_,e-s,n,k) for (w_,_,n,k),s,e in zip(items,st,en)],phones=[v and [(when(a),when(b),c) for a,b,c in v] for v in q['phones']])
def pair(a,b,score):
    """a sentence as the prompt, and the other to be sung"""
    o=[tokens([(w,d,(n if score else 0),k) for w,d,n,k in q['items']],q['N'],[[p[0] for p in v] if v else None for v in q['phones']]) for q in (a,b)]
    return o[0],o[1],(None,None) if score else (a['f0'],b['f0'])
def loss_of(sd,a,b,score,t,gen=None):
    ta,tb,(fa,fb)=pair(a,b,score); x=feats(sd,ta,tb,fa,fb); cond=mlp(sd,D+'cond_mlp',lin(sd,'cfm_decoder.model.cond_emb',x)); n=a['N']
    y=b['mel']; z=torch.randn(y.shape,generator=gen); xt=(1-(1-1e-5)*t)*z+t*y
    v=step(sd,torch.cat([a['mel'],xt]),cond,torch.tensor(t),None)[n:]
    return F.l1_loss(v,y-(1-1e-5)*z)
if __name__=='__main__':
    sd=dict(load('model.pt')); start(sd); more(sd); ADDED=[k+e for k in MORE for e in ('.down','.up')]; FROM=os.environ.get('FROM'); sd.update(torch.load(P+f'ck/{FROM}.pt') if FROM else {}); data=pickle.load(open(P+'out/data_es3.pkl','rb')); random.seed(0)
    with torch.no_grad():
        for q in data: q['mel']=mel(sd,torch.tensor(q['wav']))
    random.shuffle(data); val,tr=data[:24],data[24:]; by={}
    for q in tr: by.setdefault(q['id'][:4],[]).append(q)
    pars=[]
    for k in FRONT+ADDED: sd[k]=torch.nn.Parameter(sd[k].clone()); pars.append(sd[k])
    opt=torch.optim.AdamW([{'params':pars[:1],'lr':1.5e-3,'weight_decay':0},{'params':pars[1:len(FRONT)],'lr':1e-4,'weight_decay':1e-2},{'params':pars[len(FRONT):],'lr':6e-4,'weight_decay':1e-3}],betas=(.9,.98)); base=[g['lr'] for g in opt.param_groups]
    lo,hi=2830,2830+len(SOUNDS); keep=sd['note_text_encoder.weight'].detach().clone()
    STEPS=int(os.environ.get('STEPS','2400')); BATCH=int(os.environ.get('BATCH','3')); t0=time.time(); run=[]
    from prompt import prompt as somebody; sung=[]
    B=60/82/4; W='S-T-EY1 S-T-EY1 T-IH1-L DH-AH0 S-T-AO1-R-M G-OW1-Z B-AY1'.split(); AT=[(0,70,5.6),(6,74,5.6),(12,72,1.9),(14,70,1.9),(16,72,3.8),(20,69,3.8),(24,65,7)]
    import soundfile as sf
    for who in ['f1','f2','f3','f4','f5','f6','f7','f8','f9','m1','m2','m3','m4','m5','m6','m7','m8','m9','m10','m11']:
        x,it,f,n=somebody(who); y,_=sf.read(P+f'out/try_{who}.wav'); q=[('<SP>',.3,0,1)]; low=12 if who[0]=='m' else 0
        for (a,k,l),w in zip(AT,W): q.append(('en_'+w,(l if l==7 else round(l+.3))*B,k-low,2))
        M=int(sum(v[1] for v in q)*50); my=mel(sd,torch.tensor(y.astype(np.float32)))[:M]
        while it and sum(v[1] for v in it)*50>n+1: it=it[:-1]
        sung.append((tokens(it,n),mel(sd,torch.tensor(x)),tokens(q,M),my))
    def loss_sung(t):
        ta,ma,tb,y=random.choice(sung); cond=mlp(sd,D+'cond_mlp',lin(sd,'cfm_decoder.model.cond_emb',feats(sd,ta,tb))); z=torch.randn(y.shape); xt=(1-(1-1e-5)*t)*z+t*y
        return F.l1_loss(step(sd,torch.cat([ma,xt]),cond,torch.tensor(t),None)[len(ma):],y-(1-1e-5)*z)
    def check(i):
        with torch.no_grad():
            g=torch.Generator().manual_seed(9); v=[]
            for j in range(0,24,2):
                a,b=val[j],next(q for q in val if q is not val[j] and q['id'][:4]==val[j]['id'][:4]); keep_=random.getstate(); random.seed(j); b=longer(b) if j%4==0 else b; random.setstate(keep_); v.append(float(loss_of(sd,a,b,j%6==0,[.1,.3,.5,.7][j//2%4],g)))
        print(i,'val',round(float(np.mean(v)),4),'train',round(float(np.mean(run[-90:])),4) if run else '',round(time.time()-t0),'s',flush=True)
        torch.save({k:sd[k].detach().clone() for k in FRONT+ADDED},P+f'ck/{os.environ.get("NAME","es")}.pt')
    check(0); random.seed(7)
    for i in range(1,STEPS+1):
        w=min(1,i/60)*(0.5*(1+math.cos(math.pi*i/STEPS))*.95+.05)
        for g,b in zip(opt.param_groups,base): g['lr']=b*w
        for _ in range(BATCH):
            s=random.choice(list(by)); a,b=random.sample(by[s],2); b=longer(b) if random.random()<.75 else b; t=1-math.cos(random.uniform(1e-5,1)*math.pi/2)
            l=loss_sung(t) if random.random()<.12 else loss_of(sd,a,b,random.random()<.5,t); (l/BATCH).backward(); run.append(float(l))
        torch.nn.utils.clip_grad_norm_(pars,1.); 
        sd['note_text_encoder.weight'].grad[:lo]=0; sd['note_text_encoder.weight'].grad[hi:]=0
        opt.step(); opt.zero_grad()
        if i%int(os.environ.get('SEE','100'))==0: check(i)
