import json,time,ctranslate2,sentencepiece as sp,resource
s=sp.SentencePieceProcessor(); s.load("/m/spiece.model")
t0=time.time(); t=ctranslate2.Translator("/m",device="cpu",compute_type="int8",inter_threads=1,intra_threads=6); print("load",round(time.time()-t0,1),flush=True)
songs=json.load(open("/w/songs.json")); out=[]
for x in songs:
    u=list(dict.fromkeys(x["lines"])); t0=time.time()
    r=t.translate_batch([s.encode("<2en> "+l,out_type=str)+["</s>"] for l in u],beam_size=4,max_batch_size=8,max_decoding_length=128,no_repeat_ngram_size=5)
    m=dict(zip(u,[s.decode(y.hypotheses[0]) for y in r])); took=time.time()-t0
    out.append(dict(x,en=[m[l] for l in x["lines"]],took=took)); print(x["title"],len(u),round(took,1),flush=True)
json.dump(out,open("/o/madlad.json","w"),ensure_ascii=False); print("rss GB",resource.getrusage(resource.RUSAGE_SELF).ru_maxrss/1e6)
