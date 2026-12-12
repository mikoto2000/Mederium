from pathlib import Path
import json,sys,hashlib
import numpy as np

def read(p):
    return json.loads(p.read_bytes())

def compare(a,b):
    x=np.load(a/"vectors.npz", allow_pickle=False)
    y=np.load(b/"vectors.npz", allow_pickle=False)
    assert np.array_equal(x["keys"],y["keys"])
    left,right=x["vectors"],y["vectors"]
    assert left.shape==right.shape
    absolute=float(np.max(np.abs(left-right)))
    # Exact candidate-level links below also capture ranks around the top-k cutoff.
    lr=np.round(left@left.T,6)
    rr=np.round(right@right.T,6)
    n=len(left)
    base_order=np.argsort(-lr,axis=1,kind="stable")
    test_order=np.argsort(-rr,axis=1,kind="stable")
    full_ranks=sum(np.array_equal(base_order[i],test_order[i]) for i in range(n))
    one,two=read(a/"determinism.json"),read(b/"determinism.json")
    same_hash=sum(x["hashes"]==y["hashes"] for x,y in zip(one,two))
    same_links=sum(x["links"]==y["links"] for x,y in zip(one,two))
    same_groups=sum(x["groups"]==y["groups"] for x,y in zip(one,two))
    return {"vectors":n,"bitwise_equal":left.tobytes()==right.tobytes(),"vector_absmax":absolute,
            "full_global_rank_equal_rows":int(full_ranks),"comparable_runs":len(one),
            "selection_hash_equal":same_hash,"link_equal":same_links,"group_equal":same_groups}

def protect(root,manifest):
    hashes=read(manifest)
    failures=[]
    for name,expected in hashes.items():
        with (root/name).open("rb") as f:
            if hashlib.file_digest(f,"sha256").hexdigest()!=expected:
                failures.append(name)
    assert not failures,failures
    return {"protected":len(hashes),"changed":[]}

if __name__=="__main__":
    first,second,source,manifest,result=map(Path,sys.argv[1:])
    result.write_text(json.dumps(compare(first,second)|protect(source,manifest),indent=2),encoding="utf-8")
