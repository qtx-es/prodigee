"""Adds to library/voices/people who shouts and screams, from the Extreme Metal Vocals Dataset:
VOICE_WORK=folder EMVD=folder python torn.py
EMVD has metadata_files.csv and the recordings, anywhere inside. It needs torch, transformers, pyworld,
librosa and soundfile. Those who say the words of a known song are left out: what goes in the
library has to be free, and not only its recording."""
import csv,glob,math,os,re,sys; sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
import numpy as np,torch,soundfile as sf,librosa,pyworld
import net; from net import *; from curve import curve; from full import song
torch.set_grad_enabled(False); torch.set_num_threads(8)
L=os.path.join(os.path.dirname(os.path.abspath(__file__)),'../../../library/voices/'); E=os.environ['EMVD']
# soft, as usual, pushed, and screamed
WHO=[('Knox',27,['ClearVoice_Low','ClearVoice_Mid','ClearVoice_High','HardcoreScream_Low']),('Dax',15,['ClearVoice_Low','ClearVoice_Mid','ClearVoice_High','HardcoreScream_Low']),('Ivor',19,['ClearVoice_Low','ClearVoice_Mid','ClearVoice_High','HardcoreScream_Low']),('Raven',20,['ClearVoice_Low','ClearVoice_Mid','ClearVoice_High','HardcoreScream_Mid'])]
LOUD=[-24,-20,-17.5,-17.5]
ARPA=dict(A='AY1',Q='AW1',e='EY1',o='OW1',a='AA1',I='IH1',i='IY1',U='UH1',u='UW1',E='EH1',p='P',b='B',d='D',k='K',g='G',C='CH',J='JH',T='TH',D='DH',S='SH',Z='ZH',N='NG',h='HH',j='Y',f='F',v='V',s='S',z='Z',m='M',n='N',l='L',r='R',w='W',t='T'); ARPA.update({'@':'AE1','^':'AH1','x':'AH0','3':'ER1','*':'T'})
WORDS=dict(l.rstrip('\n').split('\t',1) for l in open(L+'en.words') if '\t' in l)
def phones(word):
    s=WORDS.get(word.lower())
    if s is None: return None
    return [('OY1' if s[i+1:i+2] in (';',':') else 'AO1') if c=='O' else ARPA[c] for i,c in enumerate(s) if c=='O' or c in ARPA]
_ear=None
def align(x,text):
    """When each word starts and ends, by a network that writes what it hears: also with screams"""
    global _ear
    from transformers import Wav2Vec2ForCTC,Wav2Vec2Processor
    if _ear is None: n='facebook/wav2vec2-large-960h-lv60-self'; _ear=Wav2Vec2Processor.from_pretrained(n),Wav2Vec2ForCTC.from_pretrained(n,use_safetensors=True).eval()
    pr,m=_ear; words=re.sub(r"[^A-Za-z' ]",' ',text.replace('’',"'")).split()
    lp=torch.log_softmax(m(pr(librosa.resample(x,orig_sr=24000,target_sr=16000),sampling_rate=16000,return_tensors='pt').input_values).logits[0],-1).numpy()
    voc=pr.tokenizer.get_vocab(); tok=[voc[c] for c in '|'.join(w.upper() for w in words)]; T,N=len(lp),len(tok); lab=[voc['<pad>'] if j%2==0 else tok[j//2] for j in range(2*N+1)]
    S=np.full((T+1,2*N+1),-1e9); B=np.zeros((T+1,2*N+1),int); S[0,0]=0
    for i in range(T):
        for j in range(min(2*N+1,2*i+2)):
            c=[(S[i,j],j)]+([(S[i,j-1],j-1)] if j else [])+([(S[i,j-2],j-2)] if j>1 and j%2 and lab[j]!=lab[j-2] else []); b=max(c); S[i+1,j]=b[0]+lp[i,lab[j]]; B[i+1,j]=b[1]
    j=2*N if S[T,2*N]>S[T,2*N-1] else 2*N-1; when={}
    for i in range(T,0,-1):
        if j%2: a=when.setdefault(j//2,[i-1,i-1]); a[0]=i-1
        j=B[i,j]
    out=[]; k=0
    for w in words: out.append((w,when[k][0]*.02,when[k+len(w)-1][1]*.02+.02)); k+=len(w)+1
    return out
def example(who,kind,most=9.5):
    """Some seconds of somebody: the sound, its words, its pitch and how many moments"""
    row=min((r for r in csv.DictReader(open(E+'/metadata_files.csv')) if r['file_name'].startswith(f'Singer{who}_{kind}_lyrics')),key=lambda r:r['file_name'])
    x,sr=sf.read(glob.glob(f"{E}/**/{row['file_name']}",recursive=True)[0]); x=librosa.resample(x if x.ndim==1 else x.mean(1),orig_sr=sr,target_sr=24000).astype(np.float32)
    al=align(x,row['transcript1']); y=x.astype(float); f,t=pyworld.harvest(y,24000,70,800,20.); f=pyworld.stonemask(y,f,t,24000)
    start=end=max(0,al[0][1]-.06); it=[]
    for i,(w,a,b) in enumerate(al):
        then=al[i+1][1] if i+1<len(al) else b+.25; b=then if then-b<.25 else b+.12
        if b-start>most: break
        if a-end>.03: it.append(('<SP>',a-end,0,1))
        else: a=end
        p=phones(w); it.append(('en_'+'-'.join(p) if p else '<UNK>',b-a,60,2)); end=b
    n=int((end-start)*50); x=np.pad(x[int(start*24000):][:n*480],(0,480))[:n*480]; f=np.pad(f[int(start*50):][:n],(0,4))[:n]
    return np.clip(x/np.sqrt((x[np.abs(x)>np.abs(x).max()*.03]**2).mean())*.12,-.99,.99).astype(np.float32),it,f,n
if __name__=='__main__':
    sd=load('model-mf.pt'); zero=lambda t:[t[0],torch.zeros_like(t[1]),t[2],t[3]]
    head,body=open(L+'people','rb').read().split(b'\0',1); new=[n for n,*_ in WHO]
    head=head.decode().split('\n'); assert not any(l.split()[0] in new for l in head),'they are there'
    for name,who,kinds in WHO:
        q=song(0 if name=='Raven' else 12); T=sum(v[1] for v in q); N=int(T*50); g=tokens(q,N); t=0; notes=[]
        for w,d,k,_ in q:
            if k: notes.append((t,t+d,k))
            t+=d
        F0=np.pad(curve(notes,T,3),(0,2))[:N]
        for force,(kind,loud) in enumerate(zip(kinds,LOUD)):
            x,it,f,n=example(who,kind); a=zero(tokens(it,n)); m=mel(sd,torch.tensor(x))[:n]; y=vocode(sd,flow(sd,feats(sd,a,zero(g),f,F0),m)).numpy(); on=np.abs(y)>np.abs(y).max()*.02; gain=10**(loud/20)/np.sqrt((y[on]**2).mean())
            head.append(f'{name} {gain:.4f} {force} {len(a[0])} {n}'); print(head[-1],flush=True)
            body+=b''.join(np.asarray(v,dtype='<i2').tobytes() for v in a)+np.round(f*10).astype('<i2').tobytes()+np.clip(np.round(m.numpy()*4096),-32767,32767).astype('<i2').tobytes()
    open(L+'people','wb').write('\n'.join(head).encode()+b'\0'+body); print(len(body))
