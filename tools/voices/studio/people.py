"""Writes library/voices/people (those who sing) and library/voices/spanish (what reads Spanish): NAME of the front"""
import sys,struct; sys.path.insert(0,__import__('os').path.dirname(__import__('os').path.abspath(__file__)))
import net; from net import *; from prompt import prompt; import soundfile as sf
torch.set_grad_enabled(False); torch.set_num_threads(8)
import os; L=os.path.join(os.path.dirname(os.path.abspath(__file__)),'../../../library/voices/')
WHO=[('Alba','f7'),('Vera','f3'),('Bruno','m7'),('Hugo','m11'),('Skye','f5'),('June','f9'),('Cole','m3'),('Reed','m6')]
if 'people' in sys.argv:
    sd=load('model-mf.pt'); head=[];body=b''
    for name,s in WHO:
        x,it,f,n=prompt(s); t=tokens(it,n); m=mel(sd,torch.tensor(x)); y,_=sf.read(P+f'out/try_{s}.wav'); g=10**(-20/20)/y.std()
        head.append(f'{name} {g:.4f} {len(t[0])} {n}')
        body+=b''.join(np.asarray(q,dtype='<i2').tobytes() for q in t)+np.clip(np.round(m.numpy()*4096),-32767,32767).astype('<i2').tobytes()
    open(L+'people','wb').write('\n'.join(head).encode()+b'\0'+body); print(head,len(body))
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
