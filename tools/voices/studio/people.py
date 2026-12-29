"""Writes library/voices/people (those who sing) and library/voices/spanish (what reads Spanish): NAME of the front"""
import sys,struct; sys.path.insert(0,__import__('os').path.dirname(__import__('os').path.abspath(__file__)))
import net; from net import *; from prompt import prompt; import soundfile as sf
torch.set_grad_enabled(False); torch.set_num_threads(8)
import os; L=os.path.join(os.path.dirname(os.path.abspath(__file__)),'../../../library/voices/')
if len(sys.argv)>2 and sys.argv[2]=="0": pass
WHO=[('Alba','f7'),('Vera','f3'),('Bruno','m7'),('Hugo','m11'),('Skye','f5'),('June','f9'),('Cole','m3'),('Reed','m6')]
if 'people' in sys.argv:
    from styles import example; from curve import curve; from full import song
    sd=load('model-mf.pt'); head=[];body=b''; zero=lambda t:[t[0],torch.zeros_like(t[1]),t[2],t[3]]
    for name,s in WHO:
        q=song(12 if s[0]=='m' else 0); T=sum(v[1] for v in q); N=int(T*50); g=tokens(q,N); t=0; notes=[]
        for w,d,k,_ in q:
            if k: notes.append((t,t+d,k))
            t+=d
        F0=np.pad(curve(notes,T,3),(0,2))[:N]
        # soft, as usual and pushed: how loud each one comes out, and how loud it has to be
        for force,how,loud in [(0,'breathy',-24),(1,'vibrato' if name in ('Alba','Vera','Bruno','Hugo') else None,-20),(2,'belt',-17.5)]:
            x,it,f,n=prompt(s) if how is None else example(s,how); f=np.pad(f,(0,4))[:n]
            if how: x=x/x.std()*.1
            t=zero(tokens(it,n)); m=mel(sd,torch.tensor(x)); y=vocode(sd,flow(sd,feats(sd,t,zero(g),f,F0),m)).numpy(); on=np.abs(y)>np.abs(y).max()*.02; gain=10**(loud/20)/np.sqrt((y[on]**2).mean())
            head.append(f'{name} {gain:.4f} {force} {len(t[0])} {n}')
            body+=b''.join(np.asarray(q_,dtype='<i2').tobytes() for q_ in t)+np.round(f*10).astype('<i2').tobytes()+np.clip(np.round(m.numpy()*4096),-32767,32767).astype('<i2').tobytes()
    open(L+'people','wb').write('\n'.join(head).encode()+b'\0'+body); print('\n'.join(head),len(body))
if 'spanish' in sys.argv:
    fr=torch.load(P+f'ck/{sys.argv[-1]}.pt'); lines='';blob=b''
    for k,v in fr.items():
        v=v.detach(); v=v[2830:2830+28] if k=='note_text_encoder.weight' else v
        if k.endswith(('.down','.up')):
            s=(v.abs().max(1).values/127).clamp(min=1e-12); b=torch.round(v/s[:,None]).numpy().astype('i1').tobytes()+s.numpy().astype('<f4').tobytes(); q='b'
        elif v.dim()==2 and v.numel()>1e5:
            s=(v.abs().max(1).values/32767).clamp(min=1e-15); b=torch.round(v/s[:,None]).numpy().astype('<i2').tobytes()+s.numpy().astype('<f4').tobytes(); q='h'
        else: b=v.numpy().astype('<f4').tobytes(); q='f'
        lines+=f'{k} {q} {len(blob)} '+' '.join(map(str,v.shape))+'\n'; blob+=b
    open(L+'spanish','wb').write(b'PRODSNG1'+struct.pack('<Q',len(lines))+lines.encode()+blob); print(len(blob))
