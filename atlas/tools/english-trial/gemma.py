import json,time,urllib.request,re,sys
NAME={"ja":"Japanese","zh":"Chinese","ru":"Russian","sv":"Swedish","es":"Spanish","fr":"French"}
def ask(messages,schema=None):
    b={"messages":messages,"temperature":0,"max_tokens":3500,"chat_template_kwargs":{"enable_thinking":False}}
    if schema: b["response_format"]={"type":"json_schema","json_schema":{"name":"t","schema":schema}}
    r=urllib.request.Request("http://127.0.0.1:8080/v1/chat/completions",json.dumps(b).encode(),{"Content-Type":"application/json"})
    return json.load(urllib.request.urlopen(r,timeout=1500))
songs=json.load(open("/w/songs.json")); out=[]
for x in songs:
    u=list(dict.fromkeys(x["lines"])); t0=time.time()
    text="\n".join("%d. %s"%(n+1,l) for n,l in enumerate(u))
    p=("These are all the lines of one song in %s, numbered. Translate each line into plain, natural English that says what the line says, "
       "with the rest of the song in mind: who is speaking, what a word refers to, idioms by their meaning. Do not add anything that is not there and do not make it rhyme. "
       "Keep one English line for each numbered line, never merge or move them. A line that is already in English stays as it is.\n\n%s")%(NAME[x["of"]],text)
    schema={"type":"object","properties":{str(n+1):{"type":"string"} for n in range(len(u))},"required":[str(n+1) for n in range(len(u))],"additionalProperties":False}
    r=ask([{"role":"user","content":p}],schema); took=time.time()-t0
    c=r["choices"][0]["message"]["content"]
    try: d=json.loads(c)
    except ValueError: d={}; print("BAD",c[:200])
    m={l:d.get(str(n+1)) for n,l in enumerate(u)}
    out.append(dict(x,en=[m[l] for l in x["lines"]],took=took)); print(x["title"],len(u),round(took,1),r["usage"]["completion_tokens"],sum(v is None for v in m.values()),flush=True)
json.dump(out,open("/o/"+sys.argv[1]+".json","w"),ensure_ascii=False)
