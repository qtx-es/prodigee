import sys,zipfile,pickle; sys.path.insert(0,__import__('os').path.dirname(__import__('os').path.abspath(__file__)))
from net import *; from prompt import prompt
torch.set_num_threads(12)
class U(pickle.Unpickler):
    def persistent_load(self,p): return p[2]
    def find_class(self,m,n):
        if n=='_rebuild_tensor_v2': return lambda st,off,size,*a:(st,tuple(size))
        if m=='collections': return dict
        return lambda *a:None
z=zipfile.ZipFile(P+'models/model-mf.pt'); n=[x for x in z.namelist() if x.endswith('data.pkl')][0]
d=U(z.open(n)).load(); d=d['state_dict']
open(__import__('os').path.join(__import__('os').path.dirname(__import__('os').path.abspath(__file__)),'../../../crates/prodigee-voice/src/parts.txt'),'w').write(''.join(f'{k} {s} '+' '.join(map(str,q))+'\n' for k,(s,q) in d.items()))
sd=load('model-mf.pt'); R=P+'models/ref/'
def put(n,x): np.asarray(x,dtype=np.float32).tofile(R+n)
x,it,f,N=prompt('f3'); p=tokens(it,N)
song=[('<SP>',.4,0,1),('en_L-IH1-S-AH0-N',.8,64,2),('en_T-UW1',.4,62,2),('en_DH-AH0',.4,60,2),('en_R-EY1-N',1.2,67,2),('<SP>',.4,0,1),('en_F-AO1-L-IH0-NG',.8,65,2),('en_D-AW1-N',1.2,62,2),('<SP>',.4,0,1)]
g=tokens(song,int(sum(s[1] for s in song)*50)); m=mel(sd,torch.tensor(x)); put('wav',x); put('mel',m)
for k,q in [('p',p),('g',g)]:
    for a,b in zip(['sounds','notes','kinds','places'],q): put(k+'_'+a,b)
with torch.no_grad():
    c=mlp(sd,D+'cond_mlp',lin(sd,'cfm_decoder.model.cond_emb',feats(sd,p,g))); put('cond',c)
    n=len(g[3]); put('noise',torch.randn(n,128,generator=torch.Generator().manual_seed(1)))
    o=flow(sd,feats(sd,p,g),m); put('out',o); put('sound',vocode(sd,o))
print(N,n,len(d))
