import re,json,numpy as np,soundfile as sf,sys
import os; P=os.path.join(os.environ['VOICE_WORK'],'')
def tier(txt,name):
    b=txt.split('name = "%s"'%name)[1].split('item [')[0]
    return [(float(a),float(c),w) for a,c,w in re.findall(r'xmin = ([\d.]+)\s+xmax = ([\d.]+)\s+text = "(.*?)"',b)]
def f0_of(x,sr=24000):
    import pyworld as pw
    x=x.astype(np.float64); f,t=pw.harvest(x,sr,70,1000,20.0); f=pw.stonemask(x,f,t,sr); return f
def prompt(s,most=9.5):
    """The sentence of a singer, as words with their note; cut at the end of a word"""
    x,sr=sf.read(P+f'align/s/{s}/row.wav'); txt=open(P+f'align/out/{s}/row.TextGrid').read()
    words,phones=tier(txt,'words'),tier(txt,'phones'); f=f0_of(x); it=[]; at=0; end=0
    for a,b,w in words:
        if not w: 
            if b-a>0.05: it.append(('<SP>',a,b,0,1))
            continue
        ph='en_'+'-'.join(p for c,d,p in phones if c>=a-1e-4 and d<=b+1e-4 and p)
        if b>most and end>4: break
        g=f[int(a*50):int(b*50)]; g=g[g>0]; g=np.round(69+12*np.log2(g/440)) if len(g) else np.array([60])
        # one note for each stretch at the same height
        v,c=np.unique(g,return_counts=True); it.append((ph,a,b,int(v[c.argmax()]),2)); end=b
    out=[];t=it[0][1]
    for ph,a,b,n,k in it:
        if a-t>0.03: out.append(('<SP>',a-t,0,1))
        out.append((ph,b-max(a,t),n,k)); t=b
    a0=it[0][1]; n=int((t-a0)*50); x=x[int(a0*sr):int(a0*sr)+n*480]; x=np.pad(x,(0,n*480-len(x)))
    return x.astype(np.float32),out,f[int(a0*50):int(a0*50)+n],n
