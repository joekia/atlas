"""Take the word half of AudioMuse's CLAP model out of its image, as plain numbers Atlas can use with numpy alone.

vibemodel1-install.sh runs this inside AudioMuse's own image, without a network, with an empty folder at /out. It writes
words.bin (every number, 16 bits each), words.json ({name: [where it begins, its shape]}), vocab.json and merges.txt.
server/atlas_vibe.py (Model) reads them.
"""
import glob
import json
import re
import shutil

import numpy as np
import onnx
from onnx import numpy_helper

NAMES = {"attention/self/query": "q", "attention/self/key": "k", "attention/self/value": "v", "attention/output/dense": "o",
         "intermediate/dense": "up", "output/dense": "down", "attention/output/LayerNorm": "n1", "output/LayerNorm": "n2"}
graph = onnx.load("/app/model/clap_text_model.onnx").graph
tables, out = {t.name: t for t in graph.initializer}, {}


def put(name, table):
    out[name] = numpy_helper.to_array(tables[table])


put("words", "text_branch.embeddings.word_embeddings.weight")
put("places", "text_branch.embeddings.position_embeddings.weight")
for part in ("weight", "bias"):
    put("norm." + part, "text_branch.embeddings.LayerNorm." + part)
put("kind", "text_branch.embeddings.token_type_embeddings.weight")
for node in graph.node:                 # the weights of the layers have lost their names: the step that uses one tells
    mine = [i for i in node.input if i in tables] if node.op_type == "MatMul" else []
    if mine:
        layer, where = re.search(r"layer\.(\d+)/(.+)/MatMul", node.output[0]).groups()
        put("%s.%s" % (layer, NAMES[where]), mine[0])
for name in tables:
    m = re.match(r"text_branch\.encoder\.layer\.(\d+)\.(.+)\.(weight|bias)$", name)
    if m:
        put("%s.%s.%s" % (m.group(1), NAMES[m.group(2).replace(".", "/")], m.group(3)), name)
for part in ("weight", "bias"):
    put("pool." + part, "text_branch.pooler.dense." + part)
    put("p0." + part, "text_projection.0." + part)
    put("p2." + part, "text_projection.2." + part)

at, index = 0, {}
with open("/out/words.bin", "wb") as f:
    for name, table in out.items():
        raw = table.astype("<f2").tobytes()
        index[name] = [at, list(table.shape)]
        f.write(raw)
        at += len(raw)
with open("/out/words.json", "w") as f:
    json.dump(index, f)
lists = glob.glob("/app/.cache/huggingface/hub/models--roberta-base/snapshots/*/")[0]
for name in ("vocab.json", "merges.txt"):
    shutil.copyfile(lists + name, "/out/" + name)
print(len(out), "tables,", at, "bytes")
