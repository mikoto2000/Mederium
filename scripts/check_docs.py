"""Validate design documents without application dependencies or network calls."""

from pathlib import Path
import re
import sys
from urllib.parse import unquote
from backlog_contract import validate_backlog


ROOT = Path(__file__).resolve().parents[1]
ERRORS = []
ERRORS.extend(validate_backlog((ROOT / "docs/product/IMPROVEMENT_BACKLOG.md").read_text(encoding="utf-8")))


def check(condition, message):
    if not condition:
        ERRORS.append(message)


def read(name):
    return (ROOT / name).read_text(encoding="utf-8")


files = [ROOT / "AGENTS.md", ROOT / "README.md", *sorted((ROOT / "docs").rglob("*.md")),
         *sorted((ROOT / "examples").rglob("*.md")), ROOT / "verification/phase-0/README.md"]
for path in files:
    text = path.read_text(encoding="utf-8")
    label = path.relative_to(ROOT).as_posix()
    check(text.count("```") % 2 == 0, f"{label}: unmatched code fence")
    for target in re.findall(r"\]\(([^)]+)\)", text):
        target = target.strip("<>")
        if re.match(r"[a-zA-Z][\w+.-]*:|#", target):
            continue
        target = unquote(target.split("#", 1)[0])
        check((path.parent / target).exists(), f"{label}: missing link {target}")
    # Check Markdown table shape, ignoring pipes inside inline-code spans.
    widths = None
    fenced = False
    for number, line in enumerate(text.splitlines(), 1):
        if line.startswith("```"):
            fenced = not fenced
        if not fenced and line.startswith("|"):
            cleaned = re.sub(r"`[^`]*`", "CODE", line)
            width = len(re.findall(r"(?<!\\)\|", cleaned)) - 1
            if widths is None:
                widths = width
            check(width == widths, f"{label}:{number}: table columns {width} != {widths}")
        else:
            widths = None

requirements = read("docs/product/REQUIREMENTS.md")
acceptance = read("docs/quality/ACCEPTANCE_CRITERIA.md")
trace = read("docs/quality/REQUIREMENTS_TRACEABILITY.md")
for number in range(1, 14):
    requirement, criterion = f"R{number:02}", f"AC{number:02}"
    check(f"| {requirement} |" in requirements, f"missing requirement {requirement}")
    check(f"| {criterion} | {requirement} |" in acceptance, f"missing acceptance {criterion}")
    check(f"| {requirement} | {criterion} |" in trace, f"missing trace {requirement}")
for number, criterion in [(1, "AC14"), (2, "AC15")]:
    requirement = f"NFR{number:02}"
    check(f"| {requirement} |" in requirements, f"missing {requirement}")
    check(f"| {criterion} | {requirement} |" in acceptance, f"missing {criterion}")
    check(f"| {requirement} | {criterion} |" in trace, f"missing trace {requirement}")
for criterion, requirement in [("AC32", "R11"), ("AC33", "R08"), ("AC34", "R06")]:
    check(f"| {criterion} | {requirement} |" in acceptance, f"missing {criterion}")
    check(f"| {requirement} | {criterion} |" in trace, f"missing trace {criterion}")

supplemental = {
    16: "R08", 17: "R08", 18: "R05", 19: "R05", 20: "R06", 21: "R06",
    22: "R07", 23: "R10", 24: "R01", 25: "R11", 26: "R05",
    27: "R02", 28: "R09", 29: "R05", 30: "R05", 31: "NFR02",
}
for number, requirement in supplemental.items():
    criterion = f"AC{number:02}"
    check(f"| {criterion} | {requirement} |" in acceptance, f"missing {criterion}")
    check(f"| {requirement} | {criterion} |" in trace, f"missing trace {criterion}")
review = read("docs/quality/reviews/2026-11-28-basic-design-review.md")
test_plan = read("docs/quality/TEST_PLAN.md")
for prefix in ["H", "M"]:
    for number in range(1, 8):
        issue = f"{prefix}-{number:02}"
        check(re.search(rf"^\| {issue} \| (Accepted|Partially Accepted|Rejected|Already Resolved|Decision Required|Deferred):", review, re.MULTILINE), f"missing review decision {issue}")
for number in range(16, 39):
    check(f"| C{number:02} |" in test_plan, f"missing review test C{number:02}")
re_review = read("docs/quality/reviews/2026-11-28-basic-design-re-review.md")
for issue in ["H-08", "H-09", "M-08", "M-09", "M-10"]:
    check(f"| {issue} | Accepted:" in re_review, f"missing second review decision {issue}")
results = ROOT / "docs/verification/phase-0"
check((results / "RUN_RESULTS.md").is_file(), "missing Phase 0 execution evidence")
for number in range(1, 13):
    matches = list(results.glob(f"V{number:02}-*.md"))
    check(len(matches) == 1, f"expected one result file V{number:02}")
    if matches:
        content = matches[0].read_text(encoding="utf-8")
        check(not content.endswith("\n\n"), f"{matches[0].name}: extra blank line at EOF")
        for field in ["判定:", "対象コミット", "未検証", "Phase 1", "期待結果と実測"]:
            check(field in content, f"{matches[0].name}: missing {field}")
check("CONDITIONAL GO" in read("docs/verification/phase-0/SUMMARY.md"), "missing Phase 1 decision")
check((ROOT / "docs/adr/0012-phase-zero-evidence-and-gates.md").is_file(), "missing Phase 0 ADR")

html = read("docs/ui/wireframes/index.html")
screens = re.findall(r'<main id="([OMID]\d{2})"', html)
screen_list = read("docs/ui/SCREEN_LIST.md")
ui = read("docs/ui/UI_SPECIFICATION.md")
check(not re.search(r"^\| 金銭 / token / 回数予算 \|.*0は活動不可", ui, re.MULTILINE),
      "UI must distinguish zero activity budget from verified-free zero money cap")
restore_row = next((line for line in ui.splitlines() if line.startswith("| D07 |")), "")
check("full" in restore_row and "guard" in restore_row, "D07 must permit guarded full viewing restore")
catalog = read("docs/simulation/EVENT_CATALOG.md")
for stale in ["所属変更と同commit", "pending適用と経験追加を同commit"]:
    check(stale not in catalog, "public event commit must be separate from management application")
# Current normal mock and separate DEV demo; preserve all historical PNGs.
check(len(screens) == len(set(screens)) == 25, "expected 25 normal wireframe IDs including M00")
check(not {"O03", "O04"}.intersection(screens), "private screens must not be in normal mock")
dev_html = read("docs/ui/wireframes/developer.html")
dev_screens = re.findall(r'<main id="([OMID]\d{2})"', dev_html)
check(set(dev_screens) == {"O03", "O04"}, "DEV demo must preserve historical private IDs")
legacy = {p.stem for p in (ROOT / "docs/ui/wireframes/screenshots").glob("*.png")}
check(legacy == (set(screens) - {"M00"}) | {"O03", "O04"}, "historical PNGs changed")
for screen in screens + dev_screens:
    check(f"| {screen} |" in screen_list, f"missing screen-list entry {screen}")
    check(f"| {screen} |" in ui, f"missing UI detail row {screen}")
for target in re.findall(r'data-go="([OMID]\d{2})"', html):
    check(target in screens, f"unknown normal navigation target {target}")
for n in range(14, 21):
    check(f"| R{n:02} |" in requirements, f"missing revision requirement R{n:02}")
for n in range(39, 47):
    check(f"| C{n:02} |" in test_plan, f"missing revision test C{n:02}")
for n in range(39, 45):
    check(f"| AC{n:02} |" in acceptance, f"missing revision acceptance AC{n:02}")
check('aria-label="話題の種を届ける"' in html, "missing accessible envelope control")
check('<dialog' in html and 'data-theme-input' in html, "missing theme dialog")
check('developer.html' not in html, "normal mock must not link to DEV demo")

issues = read("docs/product/OPEN_ISSUES.md")
for number in range(1, 53):
    check(f"| Q{number:02} |" in issues, f"missing Q{number:02}")
verification = read("docs/verification/PHASE_0_PLAN.md")
for prefix, count in [("V", 12), ("F", 6)]:
    for number in range(1, count + 1):
        check(f"| {prefix}{number:02} |" in verification, f"missing {prefix}{number:02}")

expected = [
    "design/ARCHITECTURE.md", "design/DATA_MODEL.md", "design/LLM_INTEGRATION.md",
    "design/PROMPT_SPECIFICATION.md", "design/ERROR_HANDLING.md", "design/EXPORT_FORMAT.md",
    "design/SECURITY.md", "simulation/STATE_TRANSITIONS.md", "simulation/EVENT_CATALOG.md",
    "simulation/BUDGET_ACCOUNTING.md", "simulation/MEMORY_MANAGEMENT.md",
    "ui/UI_SPECIFICATION.md", "quality/TEST_PLAN.md", "quality/REQUIREMENTS_TRACEABILITY.md",
    "development/IMPLEMENTATION_PLAN.md", "development/DEPENDENCY_POLICY.md",
    "development/RELEASE_PLAN.md", "verification/PHASE_0_PLAN.md",
    "adr/0009-platform-independence.md",
    "adr/0010-budget-settlement-and-recovery.md", "adr/0011-portable-markdown-archive.md",
    "quality/reviews/2026-11-28-basic-design-review.md",
]
for name in expected:
    check((ROOT / "docs" / name).is_file(), f"missing deliverable {name}")
for name in ["README.md", "docs/product/PROPOSAL.md", "docs/ui/UI_SPECIFICATION.md",
             "docs/ui/wireframes/index.html"]:
    content = read(name)
    check("壁になって推しを愛でる。" in content, f"{name}: missing current copy")
    check("壁になって推しを眺める。" not in content, f"{name}: stale copy")
# Phase 1–4 explicitly authorized on 2026-11-28. Preserve native boundaries
# rather than the previous design-only scaffold prohibition.
import tomllib
workspace = tomllib.loads(read("Cargo.toml"))
check(len(workspace["workspace"]["members"]) == 3, "expected three product crates")
domain_manifest = tomllib.loads(read("crates/mederium-domain/Cargo.toml"))
engine_manifest = tomllib.loads(read("crates/mederium-engine/Cargo.toml"))
check(not domain_manifest.get("dependencies"), "domain must have no external dependencies")
check(set(engine_manifest.get("dependencies", {})) == {"mederium-domain"},
      "engine must depend only on domain")
for issue in ["M-11", "M-12", "M-13", "M-14"]:
    check(f"| {issue} | Accepted:" in read("docs/quality/reviews/2026-11-28-third-review.md"),
          f"missing third review issue {issue}")

# Latest player UI decisions are explicit amendments to the retained source package.
for key in ["R21", "AC45", "AC46", "AC47"]:
    target = "docs/product/REQUIREMENTS.md" if key == "R21" else "docs/quality/ACCEPTANCE_CRITERIA.md"
    check(f"| {key} |" in read(target), f"missing player UI contract {key}")
check("IMP-027" in read("docs/product/IMPROVEMENT_BACKLOG.md"), "missing player UI backlog")
check("## R22 " in requirements, "missing separated budget requirement")
for n in range(48, 55):
    check(f"## AC{n} " in acceptance, f"missing separated budget AC{n}")
check("## IMP-028 " in read("docs/product/IMPROVEMENT_BACKLOG.md"), "missing separated budget backlog")
check("Q55 活動と金銭" in issues, "missing separated budget decision")
check((ROOT / "docs/adr/0015-activity-and-money-separation.md").is_file(), "missing budget separation ADR")
review = read("docs/ui/PLAYER_UI_REVIEW.md")
check("5つの判断" in review and "DEV-memory" in review and "未実装" in review, "missing player UI review scope")

check("## R23 " in requirements, "missing advisory memory requirement")
check("## AC55 " in acceptance, "missing advisory memory acceptance")
check((ROOT / "docs/adr/0016-summary-targets-and-generation-limits.md").is_file(), "missing summary limits ADR")
if ERRORS:
    print("FAIL\n" + "\n".join(ERRORS))
    sys.exit(1)
print(f"PASS: {len(files)} Markdown files; existing + revised requirement/acceptance contracts; "
      "25 normal + 2 DEV states/26 historical PNGs; Q01-Q52; 12 probe plans/results; 6 future investigations; "
      "23 review findings; C16-C47; R14-R23/AC39-AC55; player UI review; links/tables/fences/copy/product boundaries.")
