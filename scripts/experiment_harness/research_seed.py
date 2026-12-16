"""Offline checks for the common ResearchSeed envelope. Native still validates product state."""
from .core import HarnessError, canonical, digest, identifier, integer, read_json, strict

CAPABILITY = "mederium-research-install-only-v1"
LIMIT = 512 * 1024


def validate(envelope, data):
    import hashlib
    import re

    strict(envelope, ("kind", "adapter", "schema", "version", "capability", "artifact", "provenance"))
    if (envelope["kind"], envelope["adapter"], envelope["schema"], envelope["capability"]) != (
        "researchSeed", "mederium", "mederium-research-seed-v1", CAPABILITY
    ):
        raise HarnessError("UnsupportedResearchSeed")
    integer(envelope["version"], 1, 1)
    artifact = envelope["artifact"]
    strict(artifact, ("id", "size", "sha256", "mediaType"))
    identifier(artifact["id"])
    if (integer(artifact["size"], 1, LIMIT) != len(data)
            or artifact["mediaType"] != "application/json"
            or artifact["sha256"] != hashlib.sha256(data).hexdigest()):
        raise HarnessError("ResearchArtifactMismatch")
    provenance = envelope["provenance"]
    strict(provenance, ("id", "sourceKind", "createdBy", "method", "methodVersion",
                        "sourceIds", "transforms", "scope"))
    if identifier(provenance["id"]) == artifact["id"]:
        raise HarnessError("ResearchProvenanceMismatch")
    if (provenance["sourceKind"], provenance["createdBy"], provenance["scope"]) != (
        "synthetic", "fixture", "isolatedOffline"
    ):
        raise HarnessError("ResearchProvenanceMismatch")
    integer(provenance["methodVersion"], 1, 1)
    ids = provenance["sourceIds"]
    transforms = provenance["transforms"]
    if (not isinstance(ids, list) or len(ids) > 1024
            or not isinstance(transforms, list) or len(transforms) > 8):
        raise HarnessError("ResearchProvenanceMismatch")
    if len({identifier(v) for v in ids}) != len(ids):
        raise HarnessError("ResearchProvenanceMismatch")
    for value in [provenance["method"], *transforms]:
        if (not isinstance(value, str) or not value.strip()
                or any(ord(c) < 32 and c not in "\t\n\r"
                       or 127 <= ord(c) <= 159 or 0xD800 <= ord(c) <= 0xDFFF for c in value)
                or len(value.encode("utf-8")) > 128
                or re.search(r"(?:sk-|api_key|apikey|access_token|authorization:|bearer )",
                             value, re.IGNORECASE)):
            raise HarnessError("ResearchProvenanceMismatch")
    try:
        state = read_json(data)
        if not isinstance(state, dict) or canonical(state) != data.removesuffix(b"\n"):
            raise ValueError
    except (ValueError, UnicodeError, RecursionError):
        raise HarnessError("InvalidResearchArtifact") from None
    sources = state.get("sources")
    if (not isinstance(sources, list) or len(sources) != len(ids)
            or any(not isinstance(source, dict) or source.get("id") != source_id
                   for source, source_id in zip(sources, ids))):
        raise HarnessError("ResearchProvenanceMismatch")
    return {"artifactSha256": artifact["sha256"], "envelopeSha256": digest(envelope)}
