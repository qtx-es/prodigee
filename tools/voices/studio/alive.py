"""How alive a sung sound is, in numbers, against people who sing."""
import sys,glob; import numpy as np, librosa, soundfile as sf, pyworld as pw
def look(x,sr):
    x=librosa.resample(x,orig_sr=sr,target_sr=24000).astype(np.float64) if sr!=24000 else x.astype(np.float64)
    f,t=pw.harvest(x,24000,70,1000,5.); f=pw.stonemask(x,f,t,24000); ap=pw.d4c(x,f,t,24000)
    S=np.abs(librosa.stft(x,n_fft=1024,hop_length=120))**2; n=min(len(f),S.shape[1]); f=f[:n]; v=f>0
    # held: at least .3 s without going far
    c=1200*np.log2(np.where(v,f,1)/440); held=np.zeros(n,bool); w=30
    for i in range(w,n-w):
        if v[i-w:i+w].all() and np.ptp(c[i-w:i+w])<350: held[i]=True
    if held.sum()<40: return None
    from scipy.ndimage import uniform_filter1d as U
    slow=U(c,9); fast=(c-slow)[held]; mid=(U(c,9)-U(c,60))[held]
    b=[(100,1000),(1000,3000),(3000,6000),(6000,9000),(9000,12000)]; o=[]
    for a,z in b:
        e=10*np.log10(S[int(a/23.4):int(z/23.4),:n].sum(0)+1e-9); o.append(e)
    e=np.array(o); fl=[np.std((q-U(q,9))[held]) for q in e]
    lev=e-e[0]; A=[20*np.log10(ap[:n][held][:,int(k/24000*(2*(ap.shape[1]-1)))].mean()) for k in(2000,4000,8000)]
    return [fast.std(),mid.std(),*fl,*[lev[i][held].mean() for i in range(1,5)],*A]
names='jit vib fl1 fl2 fl3 fl4 fl5 lv2 lv3 lv4 lv5 ap2k ap4k ap8k'.split()
if __name__=='__main__':
    print(' '*18,*[f'{n:>6}' for n in names])
    for g in sys.argv[1:]:
        r=[]
        for q in glob.glob(g):
            x,sr=sf.read(q); x=x if x.ndim==1 else x.mean(1); v=look(x/ (np.abs(x).max()+1e-9),sr)
            if v: r.append(v)
        if r: print(f'{g.split("/")[-1][:18]:18}',*[f'{q:6.1f}' for q in np.mean(r,0)],len(r))
