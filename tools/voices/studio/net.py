"""The singer network, as small as it can be written: the reference for the one in Rust."""
import torch, torch.nn.functional as F, math, json, numpy as np
import os; P=os.path.join(os.environ['VOICE_WORK'],'')
PH={p:i for i,p in enumerate(json.load(open(P+'src/soulxsinger/utils/phoneme/phone_set.json')))}
def load(name): return torch.load(P+'models/'+name,weights_only=True,map_location='cpu',mmap=True)['state_dict']
def lin(sd,k,x):
    y=F.linear(x,sd[k+'.weight'],sd.get(k+'.bias'))
    return y if k+'.up' not in sd else y+F.linear(F.linear(x,sd[k+'.down']),sd[k+'.up'])
def mlp(sd,k,x): return lin(sd,k+'.2',F.silu(lin(sd,k+'.0',x)))
def emb(t):
    e=torch.exp(torch.arange(512)*-(math.log(10000)/511)); a=t*e
    return torch.cat([a.sin(),a.cos()])
def ln(sd,k,x): return F.layer_norm(x,x.shape[-1:],sd[k+'.weight'],sd[k+'.bias'],1e-6)
def dw(sd,k,x): return F.conv1d(x.T[None],sd[k+'.weight'],sd[k+'.bias'],padding=3,groups=x.shape[1])[0].T
def preflow(sd,x):
    for i in range(4):
        k=f'preflow.{i}.'; h=ln(sd,k+'norm',dw(sd,k+'dwconv',x)); h=F.gelu(lin(sd,k+'pwconv1',h))
        g=h.norm(dim=0,keepdim=True); n=g/(g.mean()+1e-6); h=sd[k+'grn.gamma'][0]*(h*n)+sd[k+'grn.beta'][0]+h
        x=x+lin(sd,k+'pwconv2',h)
    return x
D='cfm_decoder.model.diff_estimator.'
def rms(sd,k,x,c): return lin(sd,k+'.to_weight',c)*x*torch.rsqrt(x.pow(2).mean(-1,keepdim=True)+1e-6)
def rope(n):
    f=1/(10000**(torch.arange(0,64,2)/64)); a=torch.arange(n)[:,None]*f; a=torch.cat([a,a],-1); return a.cos(),a.sin()
def rot(x,cs):
    a,b=x.chunk(2,-1); return x*cs[0]+torch.cat([-b,a],-1)*cs[1]
def step(sd,x,cond,t,h):
    x=mlp(sd,D+'mel_mlp',x)+cond
    c=mlp(sd,D+'diff_step_mlp',emb(t))
    if h is not None: c=c+lin(sd,D+'interval',emb(h)-emb(torch.tensor(0.)))
    n=x.shape[0]; cs=rope(n)
    for i in range(22):
        k=D+f'layers.{i}.'; y=rms(sd,k+'input_layernorm',x,c)
        q,kk,v=[lin(sd,k+f'self_attn.{w}_proj',y).view(n,16,64).transpose(0,1) for w in 'qkv']
        a=F.scaled_dot_product_attention(rot(q,cs)[None],rot(kk,cs)[None],v[None])[0].transpose(0,1).reshape(n,1024)
        x=x+lin(sd,k+'self_attn.o_proj',a)
        y=rms(sd,k+'post_attention_layernorm',x,c)
        x=x+lin(sd,k+'mlp.down_proj',F.silu(lin(sd,k+'mlp.gate_proj',y))*lin(sd,k+'mlp.up_proj',y))
    return mlp(sd,D+'mel_out_mlp',rms(sd,D+'norm',x,c))
def mel(sd,wav):
    y=F.pad(wav[None,None],(720,720),mode='reflect')[0,0]
    s=torch.stft(y,1920,480,1920,sd['mel.model.hann_window'],center=False,return_complex=True)
    s=torch.sqrt(s.real**2+s.imag**2+1e-9)
    return (torch.log(torch.clamp(sd['mel.model.mel_basis']@s,min=1e-5)).T+4.92)/math.sqrt(8.14)
def vocode(sd,m):
    k='vocoder.model.backbone.'; x=m*math.sqrt(8.14)-4.92 if False else m
    x=F.conv1d(x.T[None],sd[k+'embed.weight'],sd[k+'embed.bias'],padding=3)[0].T; x=ln(sd,k+'norm',x)
    for i in range(30):
        q=k+f'convnext.{i}.'; h=ln(sd,q+'norm',dw(sd,q+'dwconv',x)); x=x+sd[q+'gamma']*lin(sd,q+'pwconv2',F.gelu(lin(sd,q+'pwconv1',h)))
    o=lin(sd,'vocoder.model.head.out',ln(sd,k+'final_layer_norm',x)); a,p=o.chunk(2,-1)
    s=torch.clamp(torch.exp(a),max=100)*torch.exp(1j*p); w=sd['vocoder.model.head.istft.window']
    f=torch.fft.irfft(s,1920)*w; T=len(f); out=torch.zeros((T-1)*480+1920); e=torch.zeros_like(out)
    for i in range(T): out[i*480:i*480+1920]+=f[i]; e[i*480:i*480+1920]+=w*w
    return (out/e.clamp(min=1e-9))[720:-720]
def coarse(f0):
    f=torch.as_tensor(f0,dtype=torch.float32); c=torch.round(1200*torch.log2(torch.clamp(f,min=32.7031956625)/32.7031956625)/20)+1
    return torch.where(f<=0,0,c.clamp(1,360)).long()
def tokens(items,frames):
    """items: (word, seconds, note, type) -> tokens and, for each frame, which one"""
    ph=['<PAD>'];pi=[0];ty=[1];loc=[];t=0.
    for w,d,n,k in items:
        l=min(int(np.round(t*50)),frames-1); p=['en_'+x for x in w[3:].split('-')]+['<SEP>'] if w[:3]=='en_' else [w]
        loc.append((l,len(p))); q=['<BOW>']+p+['<EOW>']; ph+=q; pi+=[n]*len(q); ty+=[k]*len(q); t+=d
    m=np.zeros(frames,int); at=1
    for x,(i,j) in enumerate(loc):
        end=loc[x+1][0] if x+1<len(loc) else frames
        if i>=frames or i+j>frames: break
        while i<frames and m[i]>0: i+=1
        if i>=frames: break
        m[i]=at; k=i+1
        while k+j<end: m[k:k+j]=np.arange(at,at+j)+1; k+=j
        m[end-1]=at+j+1; at+=j+2
    return [torch.tensor(v) for v in ([PH[x] for x in ph],pi,ty,m)]
def feats(sd,p,g,f0p=None,f0g=None):
    """prompt and song together, before the flow"""
    tok,pit,typ=[torch.cat([a,b]) for a,b in zip(p[:3],g[:3])]; m=torch.cat([p[3],g[3]+len(p[0])])
    x=sd['note_text_encoder.weight'][tok]+sd['note_pitch_encoder.weight'][pit]+sd['note_type_encoder.weight'][typ]
    x=preflow(sd,x)[m]
    f=torch.cat([coarse(f0p) if f0p is not None else torch.zeros(len(p[3]),dtype=int), coarse(f0g) if f0g is not None else torch.zeros(len(g[3]),dtype=int)])
    return x+sd['f0_encoder.weight'][f]
def flow(sd,x,pm,steps=4,seed=1):
    cond=mlp(sd,D+'cond_mlp',lin(sd,'cfm_decoder.model.cond_emb',x)); n=len(pm)
    y=torch.randn(len(x)-n,128,generator=torch.Generator().manual_seed(seed)); h=1/steps
    for i in range(steps): y=y+h*step(sd,torch.cat([pm,y]),cond,torch.tensor(i*h),torch.tensor(h))[n:]
    return y
