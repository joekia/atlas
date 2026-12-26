# English under foreign lyrics: which translator is good enough (Dec 25, 2026)

Joey said yes to the downloads and to the lyrics of about 20 songs being read by Claude for this. Both models ran on the NAS without a
network, at low priority. 21 songs in six languages were tried; one turned out to be in English only. 322 different lines were
judged, one reader (Claude), one pass. Lines that are only sounds or already English are not counted.

Right: says what the line says, even if stiff. Bent: part of it lost or blurred. Wrong: says something else.

| | lines | MADLAD-400 3B: right / bent / wrong | Gemma 4 E4B: right / bent / wrong |
|---|---|---|---|
| Japanese | 75 | 32 / 31 / 12 | 62 / 13 / 0 |
| Chinese | 92 | 59 / 20 / 13 | 86 / 6 / 0 |
| Russian | 51 | 40 / 6 / 5 | 48 / 2 / 1 |
| Swedish | 44 | 39 / 5 / 0 | 40 / 3 / 1 |
| Spanish | 25 | 21 / 1 / 3 | 24 / 1 / 0 |
| French | 35 | 31 / 3 / 1 | 35 / 0 / 0 |
| All | 322 | 222 / 66 / 34 (69%, 20%, 11%) | 295 / 25 / 2 (92%, 8%, under 1%) |

- **MADLAD** (a translation model, line by line; Apache 2.0) is not good enough. It drops half lines and guesses who is speaking.
  A bedside window became an "eyelet", North China became Hubei, "go out" became "salt".
- **Gemma** (a small language model that gets the whole song at once; Apache 2.0) is good enough, best shown as "made by a machine".
  Its two wrong lines: "vessel" where the poem means a bedpan, and who froze whom in a Swedish song. It softens swear words, and it is
  stiff: "I do not know how", never "I can't".
- Gemma reworded 3 lines that were English already, though it was told not to. The program has to keep such lines itself.
- It never lost or moved a line: the answer is forced into one field for each line (a JSON schema). In two songs it wrote about 1,000
  tokens too many that are not in the answers (most likely empty space between the fields; not looked into), which cost time.
- Speed: Gemma 10 to 40 s a song on 8 threads (two took 100 s), MADLAD 1 to 9 s on 6. About 200 songs would be one to two hours, once.
- Memory: Gemma's container used 7.6 GB, nearly all of it only while it works. MADLAD 6 GB. The NAS had about 9 GB free then.
- What it would need: the model (4.6 GB), llama.cpp's image (886 MB) and a container of its own. That is Joey's to decide.
- Not tried: the songs with Hindi or Arabic in them (two), and larger models.

The scripts are in `tools/english-trial/`. The files used: `ggml-org/gemma-4-E4B-it-GGUF`, `gemma-4-E4B-it-Q4_0.gguf`, sha256
a555b900214b477d8880e7832e0b8925e139b0159640036b09fe472b6f2097f2; `Nextcloud-AI/madlad400-3b-mt-ct2-int8`. All of it was deleted after the trial.
