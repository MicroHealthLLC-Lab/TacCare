"""Runs prompts through the same Gemma file the phone uses, on a desktop. Lines of {"id","prompt"}, and "image" for a picture, in, {"id","answer","ms"} out.
python run.py <model.litertlm> <prompts.jsonl> <answers.jsonl>"""
import json, sys, time, litert_lm as lm
lm.set_min_log_severity(lm.LogSeverity.ERROR)
jobs = [json.loads(l) for l in open(sys.argv[2])]
see = {"vision_backend": lm.Backend.CPU()} if any("image" in j for j in jobs) else {}
engine = lm.Engine(sys.argv[1], backend=lm.Backend.CPU(), max_num_tokens=2048, **see)
engine.__enter__()
t, n = 0, 0
with open(sys.argv[3], "w") as out:
    for r in jobs:
        t0 = time.time()
        with engine.create_conversation(sampler_config=lm.SamplerConfig(top_k=1, top_p=1.0, temperature=0.0), max_output_tokens=400) as c:
            a = c.send_message(r["prompt"] if "image" not in r else {"role": "user", "content": [{"type": "image", "path": r["image"]}, {"type": "text", "text": r["prompt"]}]})
        a = "".join(x.get("text", "") for x in a["content"]) if not isinstance(a, str) else a
        ms = (time.time() - t0) * 1000; t += ms; n += 1
        out.write(json.dumps({"id": r["id"], "answer": a, "ms": round(ms)}) + "\n"); out.flush()
print(f"{n} answers, {t / max(n, 1):.0f} ms each")
