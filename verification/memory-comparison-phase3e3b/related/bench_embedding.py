"""Warm CPU latency probe. The same model and options as the main experiment."""
from pathlib import Path
import json
from statistics import median
import sys
from embedding import Gemma, PREFIX

def main(model, cache):
    g=Gemma(model,cache)
    try:
        inputs=[PREFIX+"朝の小屋で鍵を預けた。本人の受取はまだ聞いていない。"+str(i) for i in range(16)]
        g.compute(inputs[:1],False)
        for text in inputs[1:6]:
            g.compute([text],False)
        singles=[x["seconds"] for x in g.inferences[-5:]]
        for _ in range(3):
            g.compute(inputs)
        batch=[x["seconds"] for x in g.inferences[-3:]]
        print(json.dumps({"single_ms_median":median(singles)*1000,"batch16_ms_median":median(batch)*1000,
                          "single":singles,"batch":batch}))
    finally:
        g.close()

if __name__=="__main__":
    main(*(Path(s) for s in sys.argv[1:]))
