"""Independent test issuer for the monitored-shared campaign. No network or GPU access."""
import base64
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import threading
import time
import uuid

from scripts.experiment_harness.core import canonical, digest


def lease_expiry(now, duration, deadline):
    if now >= deadline:
        raise ValueError("absolute deadline reached")
    return min(now + duration, deadline)


def observation(now, deadline):
    return {"status": "current", "observed_ms": now,
            "valid_until_ms": min(now + 180_000, deadline), "competition": True}


class SyntheticIssuer:
    def __init__(self, root, plan):
        self.root, self.plan = root, plan
        self.openssl = Path("C:/Program Files/Git/usr/bin/openssl.exe")
        self.run_crypto("genpkey","-algorithm","Ed25519","-out","key.pem")
        self.key = base64.b64encode(self.run_crypto("pkey","-in","key.pem","-pubout","-outform","DER")[-32:]).decode()
        self.start = time.time_ns()//1_000_000
        self.deadline = self.start + 48*3600000
        leases=[str(uuid.uuid4()),str(uuid.uuid4())]
        plan["resources"]["mode"]="monitored-shared"
        for i,phase in enumerate(plan["phases"]):
            g=phase["options"]["fakeGrant"]
            g.update(issuerPublicKey=self.key,notBeforeMs=self.start,expiresMs=self.deadline,
                     resource={"mode":"monitored-shared","lease":leases[int(i==2)],"allowMonitoringGap":False})
        plan["phases"][2]["change"]["approvalRef"]=plan["phases"][2]["options"]["fakeGrant"]["id"]

    def run_crypto(self,*args):
        return subprocess.run([self.openssl,*args],cwd=self.root,check=True,capture_output=True).stdout

    def packet(self,request,evidence,extra):
        op=request["operationId"]
        terms={k:v for k,v in request.items() if k!="operationId"} | {"issuer":"synthetic allocator"} | extra
        message={"allocationDigest":digest(self.terms),"operationId":op,"terms":terms,"evidence":evidence}
        (self.root/"message").write_bytes(canonical(message))
        signature=self.run_crypto("pkeyutl","-sign","-inkey","key.pem","-rawin","-in","message")
        source=canonical({"signature":base64.b64encode(signature).decode(),"evidence":evidence})
        terms["sourceSha256"]=hashlib.sha256(source).hexdigest()
        return {"operationId":op,"terms":terms,"sourceText":source.decode()}

    def acquire(self,case,trial,journal,worker,index,through):
        phase=self.plan["phases"][index]
        g=phase["options"]["fakeGrant"]
        lease=g["resource"]["lease"]
        self.scope={"experiment":self.plan["experimentId"],"trial":trial,"lease":lease}
        self.args=[journal,"--worker",worker]
        public=self.plan["setup"]["fakeSettings"]
        model=public if index==0 else public["alternateModels"][0]
        route="https://"+model["connectionId"].replace("-","")+".invalid/v1"
        source,path=self.root/"authority",self.root/"terms.json"
        source.write_bytes(b"Independent simulated accelerator issuer, local process fixture")
        self.terms={"issuer":"synthetic allocator","route":route,"nonCooperativeExcluded":False,
            "managed":{"startMs":self.start,"deadlineMs":self.deadline,"issuerPublicKey":self.key,"limit":g["trialLimit"]},
            "lease":{"id":lease,"experiment":self.scope["experiment"],"trial":trial,"keys":["fixture:"+self.scope["experiment"]],
                "allocation":"shared-authorized","allocationProofSha256":hashlib.sha256(source.read_bytes()).hexdigest(),
                "validUntilMs":lease_expiry(time.time_ns()//1_000_000, 3600000, self.deadline),"observation":None}}
        path.write_bytes(canonical(self.terms))
        case.cli("register-allocation",*self.args,"--terms",path,"--source",source,"--approved-digest",digest(self.terms))
        inbox,outbox=self.root/("in"+str(index)),self.root/("out"+str(index))
        inbox.mkdir()
        outbox.mkdir()
        self.quit=threading.Event()
        self.errors=[]
        def serve():
            try:
                while not self.quit.wait(.1):
                    for msg in outbox.glob("*.json"):
                        dest=inbox/msg.name
                        if dest.exists(): continue
                        request=json.loads(msg.read_bytes())
                        assert all(request[k]==v for k,v in self.scope.items())
                        now=time.time_ns()//1_000_000
                        if request["action"]=="observe":
                            extra={"observation":observation(now, self.deadline)}
                        elif request["action"]=="renew":
                            extra={"validUntilMs":lease_expiry(now, 6*3600000, self.deadline)}
                        else:
                            raise ValueError("unexpected action")
                        packet=self.packet(request,{"withinSharedLimits":True,"queue":0,"inFlight":0},extra)
                        staging=dest.with_suffix(".tmp")
                        staging.write_bytes(canonical(packet))
                        os.replace(staging,dest)
            except Exception as exc:
                self.errors.append(exc)
        thread=threading.Thread(target=serve,daemon=True)
        thread.start()
        case.addCleanup(thread.join,3)
        case.addCleanup(self.quit.set)
        self.monitor=subprocess.Popen([sys.executable,"-B","-m","scripts.experiment_harness","monitor-allocation",
            *map(str,self.args),"--lease",lease,"--inbox",str(inbox),"--outbox",str(outbox),"--through-phase",str(through)],
            stdout=subprocess.PIPE,stderr=subprocess.PIPE)
        def close_monitor(process):
            if process.poll() is None: process.terminate()
            process.communicate(timeout=10)
        case.addCleanup(close_monitor,self.monitor)
        for _ in range(60):
            state=case.cli("allocation-status",*self.args,"--lease",lease)
            if state["lease"]["observation"] and (state["revision"] >= 3 or state["lease"]["validUntilMs"] == self.deadline):
                return
            if self.monitor.poll() is not None: raise AssertionError(self.monitor.communicate())
            time.sleep(.1)
        raise AssertionError("issuer never observed and renewed")

    def release(self,case):
        out,err=self.monitor.communicate(timeout=80)
        case.assertEqual(self.monitor.returncode,0,out+err)
        self.quit.set()
        case.assertFalse(self.errors)
        state=case.cli("allocation-status",*self.args,"--lease",self.scope["lease"])
        request=self.scope|{"operationId":str(uuid.uuid4()),"action":"release","expectedRevision":state["revision"]}
        drain={"withinSharedLimits":True,"queue":0,"inFlight":0,"drainedAtMs":time.time_ns()//1_000_000,
               "lastExecutionId":(state.get("lastDispatch") or {}).get("executionId")}
        packet=self.packet(request,drain,{"externalDrained":True})
        path,proof=self.root/"release.json",self.root/"release-proof.json"
        path.write_bytes(canonical(packet["terms"]))
        proof.write_text(packet["sourceText"],encoding="utf8")
        receipt=case.cli("allocation-update",*self.args,"--operation-id",packet["operationId"],"--terms",path,
                         "--source",proof,"--approved-digest",digest(packet["terms"]))
        case.assertEqual(receipt["state"],"Released")
