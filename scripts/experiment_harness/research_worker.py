"""Product-neutral framing for the install-only Mederium research worker."""
from .core import HarnessError, identifier
from .research_seed import CAPABILITY

SCHEMA = "mederium-research-seed-v1"
FORMAT = "mederium-research-container-v1"
SAFE = frozenset(("hello", "status", "researchPrepare", "researchInitialize", "researchObserve",
                  "pause", "stop", "shutdown"))


def command(binary, experiment, trial, reopen=False):
    return [str(binary), SCHEMA, identifier(experiment), identifier(trial)] + (
        ["--reopen"] if reopen else [])


def call(pipe, trial, operation_id, method, params=None):
    if method not in SAFE:
        raise HarnessError("ResearchExecutionDisabled")
    pipe.send({"protocolVersion": 1, "trialId": identifier(trial),
               "operationId": identifier(operation_id), "expectedRevision": 0,
               "method": method, "params": {} if params is None else params})
    result = pipe.receive()
    if result["operationId"] != operation_id:
        raise HarnessError("UnexpectedReceipt")
    if result["status"] != "completed":
        raise HarnessError(result.get("error", {}).get("code", "UnexpectedReceipt"))
    value = result["result"]
    if method == "hello":
        capabilities = value.get("capabilities")
        version = value.get("protocolVersion")
        if (type(version) is not int or version != 1
                or value.get("schema") != SCHEMA or value.get("format") != FORMAT
                or value.get("researchCapability") != CAPABILITY
                or value.get("canAdvance") is not False or value.get("realApi") is not False
                or not isinstance(capabilities, list)
                or any(not isinstance(item, str) for item in capabilities)
                or sorted(capabilities) != sorted(SAFE)):
            raise HarnessError("UnsupportedResearchSeed")
    return value
