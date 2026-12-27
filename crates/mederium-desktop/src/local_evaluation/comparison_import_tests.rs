use super::*;
use std::fs;

pub(crate) const SECRET: &str = "synthetic-key-issue269-never-publish";

pub(crate) fn fixture(root: &Path, plan: &Value) -> Value {
    let selection = &plan["definition"];
    let model = &plan["model"];
    let total = &plan["total"];
    fs::create_dir_all(root.join("定義")).unwrap();
    let reference = |name: &str, definition: &Value| {
        let body = definition["markdown"].as_str().unwrap().as_bytes();
        let path = format!("定義/{name}.md");
        fs::write(root.join(&path), body).unwrap();
        json!({
            "name": definition["name"], "path": path, "formatVersion": 1,
            "sha256": format!("{:x}", Sha256::digest(body)),
        })
    };
    let condition = |index: usize, prefix: &str| {
        let value = &selection["conditions"][index];
        json!({
            "world": reference(&format!("{prefix}-world"), &value["world"]),
            "place": reference(&format!("{prefix}-place"), &value["place"]),
        })
    };
    let residents: Vec<_> = selection["residents"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
        .map(|(index, resident)| {
            json!({
                "residentKey": resident["residentKey"],
                "soul": reference(&format!("soul-{index}"), &resident["soul"]),
            })
        })
        .collect();
    json!({
        "kind": KIND, "formatVersion": 1,
        "conditions": [condition(0, "a"), condition(1, "b")],
        "differences": selection["differences"], "residents": residents,
        "repetitions": selection["repetitions"], "maxTurns": selection["maxTurns"],
        "turnIntervalSeconds": selection["turnIntervalSeconds"],
        "model": {
            "profileId": selection["profileId"], "connectionId": model["connectionId"],
            "modelId": model["name"], "destination": model["destination"], "adapter": model["adapter"],
            "contextLimit": model["contextLimit"], "maxOutput": model["maxOutput"],
            "generationTimeoutSeconds": model["generationTimeoutSeconds"],
        },
        "expectedLimits": {
            "totalRequests": total["requests"], "totalTokens": total["tokens"],
            "deadlineSeconds": total["deadlineSeconds"], "costCeiling": 0,
        },
        "plannedEndAt": "2026-12-28T21:34:56+09:00",
    })
}

pub(crate) fn save(path: &Path, value: &Value) {
    fs::write(path, serde_json::to_vec(value).unwrap()).unwrap();
}

fn input() -> (tempfile::TempDir, Value) {
    let root = tempfile::tempdir().unwrap();
    let selection = super::super::tests::selection("import-model");
    let plan = json!({
        "definition": selection,
        "model": {
            "connectionId": "import-connection", "name": "synthetic", "destination": "http://127.0.0.1:9090/v1",
            "adapter": "OpenAIChatCompletions", "contextLimit": 4096, "maxOutput": 512,
            "generationTimeoutSeconds": 180,
        },
        "total": { "requests": 568, "tokens": 2326528, "deadlineSeconds": 116742 },
    });
    let file = fixture(root.path(), &plan);
    (root, file)
}

fn refusal(path: &Path) -> String {
    read(path).err().expect("import unexpectedly succeeded")
}

#[test]
fn import_versions_schema_and_references_are_strict_and_redacted() {
    let (root, mut valid) = input();
    let path = root.path().join("plan.json");
    valid["conditions"][1]["world"] = valid["conditions"][0]["world"].clone();
    save(&path, &valid);
    let loaded = read(&path)
        .ok()
        .expect("shared WORLD reference should be accepted");
    assert_eq!(
        loaded.selection.conditions[0].world,
        loaded.selection.conditions[1].world
    );

    for reference in [
        "../outside.md",
        "dir/../a.md",
        "./a.md",
        "dir//a.md",
        "dir/a.md/",
        "/a.md",
        "C:/a.md",
        "C:a.md",
        "//server/share/a.md",
        "dir\\a.md",
        "dir/a.md:stream",
        "dir./a.md",
        "dir /a.md",
        "dir/NUL.txt",
        "dir/COM¹.md",
        "dir/CONOUT$",
        "dir/a.md ",
    ] {
        let mut plan = valid.clone();
        plan["conditions"][1]["place"]["path"] = json!(reference);
        save(&path, &plan);
        assert_eq!(refusal(&path), "ComparisonImport:B.place:UnsafeReference");
    }
    for (pointer, value, item, reason) in [
        ("/formatVersion", json!(2), "plan", "UnknownVersion"),
        (
            "/conditions/1/place/formatVersion",
            json!(2),
            "B.place",
            "UnknownVersion",
        ),
        (
            "/conditions/1/place/path",
            json!("absent.md"),
            "B.place",
            "Missing",
        ),
        (
            "/conditions/1/place/sha256",
            json!("wrong"),
            "B.place",
            "InvalidDigest",
        ),
        (
            "/conditions/1/place/sha256",
            json!("0".repeat(64)),
            "B.place",
            "DigestMismatch",
        ),
        (
            "/plannedEndAt",
            json!("2026-12-28T21:34:56"),
            "plannedEndAt",
            "InvalidTimestamp",
        ),
        (
            "/expectedLimits/costCeiling",
            json!(1),
            "expectedLimits.costCeiling",
            "InvalidCost",
        ),
        (
            "/model/destination",
            json!(format!("https://{SECRET}@localhost/v1")),
            "model.destination",
            "InvalidDestination",
        ),
        (
            "/model/destination",
            json!(format!("https://localhost/v1?key={SECRET}")),
            "model.destination",
            "InvalidDestination",
        ),
    ] {
        let mut plan = valid.clone();
        *plan.pointer_mut(pointer).unwrap() = value;
        save(&path, &plan);
        assert_eq!(refusal(&path), format!("ComparisonImport:{item}:{reason}"));
    }
    let mut unknown = valid.clone();
    unknown["model"]["apiKey"] = json!(SECRET);
    save(&path, &unknown);
    assert_eq!(refusal(&path), "ComparisonImport:plan:InvalidFormat");

    let raw = serde_json::to_string(&valid).unwrap();
    for duplicate in [
        raw.replacen("{", "{\"kind\":\"selectedFreshComparisonImport\",", 1),
        raw.replacen(
            "\"model\":{",
            &format!("\"model\":{{\"modelId\":\"{SECRET}\","),
            1,
        ),
    ] {
        fs::write(&path, duplicate).unwrap();
        assert_eq!(refusal(&path), "ComparisonImport:plan:InvalidFormat");
    }
    fs::write(&path, [0xff]).unwrap();
    assert_eq!(refusal(&path), "ComparisonImport:plan:InvalidUtf8");
}

#[test]
fn import_checks_raw_bytes_and_both_file_limits() {
    let (root, mut plan) = input();
    let path = root.path().join("plan.json");
    let body = root.path().join("定義/b-place.md");
    for len in [DEFINITION_LIMIT - 1, DEFINITION_LIMIT, DEFINITION_LIMIT + 1] {
        let prefix = "\u{feff}あ😀e\u{301}\r\n";
        let raw = format!("{prefix}{}\r\n", "x".repeat(len - prefix.len() - 2));
        fs::write(&body, &raw).unwrap();
        plan["conditions"][1]["place"]["sha256"] =
            json!(format!("{:x}", Sha256::digest(raw.as_bytes())));
        save(&path, &plan);
        if len > DEFINITION_LIMIT {
            assert_eq!(refusal(&path), "ComparisonImport:B.place:TooLarge");
        } else {
            let loaded = read(&path).ok().unwrap();
            assert_eq!(
                loaded.selection.conditions[1].place.markdown.as_bytes(),
                raw.as_bytes()
            );
        }
    }
    fs::write(&body, [0xff]).unwrap();
    plan["conditions"][1]["place"]["sha256"] = json!(format!("{:x}", Sha256::digest([0xff])));
    save(&path, &plan);
    assert_eq!(refusal(&path), "ComparisonImport:B.place:InvalidUtf8");

    fs::write(&body, b"synthetic").unwrap();
    plan["conditions"][1]["place"]["sha256"] = json!(format!("{:x}", Sha256::digest(b"synthetic")));
    let mut data = serde_json::to_vec(&plan).unwrap();
    data.resize(PLAN_FILE_LIMIT, b' ');
    fs::write(&path, &data).unwrap();
    assert!(read(&path).is_ok());
    data.push(b' ');
    fs::write(&path, data).unwrap();
    assert_eq!(refusal(&path), "ComparisonImport:plan:TooLarge");
}

#[test]
fn import_uses_one_pinned_file_and_rejects_file_aliases() {
    let (root, mut plan) = input();
    let path = root.path().join("plan.json");
    let body = root.path().join("定義/b-place.md");
    let alias = root.path().join("alias.md");
    TrialStorage::read_published(&body, 1024, |file| {
        assert!(fs::rename(&body, &alias).is_err());
        assert!(fs::write(&body, "replacement").is_err());
        let mut raw = Vec::new();
        file.read_to_end(&mut raw)?;
        assert_eq!(
            format!("{:x}", Sha256::digest(raw)),
            plan["conditions"][1]["place"]["sha256"].as_str().unwrap()
        );
        Ok(())
    })
    .unwrap();
    fs::hard_link(&body, &alias).unwrap();
    plan["conditions"][1]["place"]["path"] = json!("alias.md");
    save(&path, &plan);
    assert_eq!(
        refusal(&path),
        "ComparisonImport:B.place:UnsafeOrUnreadable"
    );
    fs::remove_file(&alias).unwrap();

    // This branch needs Developer Mode or symlink privilege on Windows.
    match std::os::windows::fs::symlink_file(&body, &alias) {
        Ok(()) => assert_eq!(
            refusal(&path),
            "ComparisonImport:B.place:UnsafeOrUnreadable"
        ),
        Err(error) if error.raw_os_error() == Some(1314) => {
            eprintln!("symlink privilege unavailable")
        }
        Err(error) => panic!("creating synthetic symlink failed: {error}"),
    }

    let directory_alias = root.path().join("linked");
    match std::os::windows::fs::symlink_dir(body.parent().unwrap(), &directory_alias) {
        Ok(()) => {
            plan["conditions"][1]["place"]["path"] = json!("linked/b-place.md");
            save(&path, &plan);
            assert_eq!(
                refusal(&path),
                "ComparisonImport:B.place:UnsafeOrUnreadable"
            );
        }
        Err(error) if error.raw_os_error() == Some(1314) => {
            eprintln!("directory symlink privilege unavailable")
        }
        Err(error) => panic!("creating synthetic directory symlink failed: {error}"),
    }
}
