//! Recording and export through the commands, with real sockets on 127.0.0.1.

use std::fs;
use std::net::UdpSocket;
use std::path::Path;
use std::time::Duration;

use serde_json::{Value, json};

use super::{TempDir, TestApp};

const LIMIT: u64 = 1_000_000;

/// A running capture and a socket that sends to it.
fn capture(app: &TestApp) -> (u64, UdpSocket) {
    let probe = UdpSocket::bind("127.0.0.1:0").unwrap();
    let port = probe.local_addr().unwrap().port();
    drop(probe);
    let source = json!({
        "provider": "DIRECT_UDP", "address": "127.0.0.1", "port": port, "interface": null,
    });
    let id = app.start(source).unwrap();
    let sender = UdpSocket::bind("127.0.0.1:0").unwrap();
    sender.connect(("127.0.0.1", port)).unwrap();
    (id, sender)
}

fn record(app: &TestApp, id: u64, name: &str) -> Result<Value, Value> {
    let args = json!({ "sessionId": id, "name": name, "maxBytes": LIMIT });
    app.call("start_recording", args)
}

/// Acknowledges batches until one meets the condition.
fn wait_for(app: &TestApp, condition: impl Fn(&Value) -> bool) -> Value {
    for _ in 0..100 {
        let batch = app.batch();
        app.ack(&batch);
        if condition(&batch) {
            return batch;
        }
    }
    panic!("no such batch");
}

fn read_json(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

#[test]
fn a_recording_is_reported_listed_and_exported_with_its_session() {
    let dir = TempDir::new();
    let app = TestApp::with_profiles(&dir.0);
    let (id, sender) = capture(&app);
    assert_eq!(app.batch()["recording"], Value::Null);
    let started = record(&app, id, "stage").unwrap();
    assert_eq!(started["state"], "RECORDING");
    assert_eq!(started["file"], "stage.jsonl");
    sender.send(b"hi").unwrap();
    let batch = wait_for(&app, |batch| batch["recording"]["records"] == 1);
    assert_eq!(batch["recording"]["state"], "RECORDING");

    let list = app.call("list_recordings", json!({})).unwrap();
    let recordings = dir.0.join("recordings");
    assert_eq!(list["folder"], recordings.to_str().unwrap());
    assert_eq!(list["files"][0]["file"], "stage.jsonl");
    assert_eq!(list["files"][0]["active"], true);
    let export = json!({ "file": "stage.jsonl", "format": "JSON" });
    let refused = app.call("export_recording", export.clone()).unwrap_err();
    assert_eq!(refused, json!({ "code": "STILL_RECORDING" }));

    let stopped = app
        .call("stop_recording", json!({ "sessionId": id }))
        .unwrap();
    assert_eq!(stopped["state"], "STOPPED");
    assert_eq!(stopped["records"], 1);
    // The capture goes on. Stopping twice is harmless.
    let again = app.call("stop_recording", json!({ "sessionId": id }));
    assert_eq!(again.as_ref(), Ok(&stopped));
    sender.send(b"not recorded").unwrap();
    let batch = wait_for(&app, |batch| batch["stats"]["receivedPackets"] == 2);
    assert_eq!(batch["stats"]["state"], "RUNNING");
    assert_eq!(batch["recording"], stopped);

    let exported = app.call("export_recording", export).unwrap();
    assert_eq!(exported["file"], "stage.json");
    assert_eq!(exported["packets"], 1);
    let json = read_json(&recordings.join("stage.json"));
    assert_eq!(json["packets"][0]["payloadHex"], "6869");
    let session = &json["session"];
    assert_eq!(session["recording"], stopped);
    assert_eq!(session["source"]["provider"], "DIRECT_UDP");
    assert_eq!(session["source"]["address"], "127.0.0.1");
    assert_eq!(session["stats"]["sessionId"], id);
    assert_eq!(session["stats"]["queueDrops"], 0);
    assert_eq!(session["stats"]["kernelDrops"], Value::Null);
    assert_eq!(session["gaps"], json!([]));
}

#[test]
fn the_end_of_a_capture_completes_its_recording() {
    let dir = TempDir::new();
    let app = TestApp::with_profiles(&dir.0);
    let (id, sender) = capture(&app);
    record(&app, id, "a").unwrap();
    sender.send(b"hi").unwrap();
    wait_for(&app, |batch| batch["stats"]["receivedPackets"] == 1);
    app.call("stop_capture", json!({ "sessionId": id }))
        .unwrap();
    let last = std::iter::from_fn(|| app.batches.try_recv().ok())
        .last()
        .unwrap();
    assert_eq!(last["last"], true);
    assert_eq!(last["recording"]["state"], "STOPPED");
    assert_eq!(last["recording"]["records"], 1);
    let info = read_json(&dir.0.join("recordings/a.jsonl.info"));
    assert_eq!(info["stats"], last["stats"]);

    // The same when the page or the app goes away.
    let (id, sender) = capture(&app);
    record(&app, id, "b").unwrap();
    sender.send(b"hi").unwrap();
    wait_for(&app, |batch| {
        batch["stats"]["sessionId"] == id && batch["stats"]["receivedPackets"] == 1
    });
    app.sessions().stop_all();
    let info = read_json(&dir.0.join("recordings/b.jsonl.info"));
    assert_eq!(info["recording"]["state"], "STOPPED");
    assert_eq!(info["recording"]["records"], 1);
}

#[test]
fn a_full_recording_ends_on_its_own_while_the_capture_goes_on() {
    let dir = TempDir::new();
    let app = TestApp::with_profiles(&dir.0);
    let (id, sender) = capture(&app);
    record(&app, id, "small").unwrap();
    for _ in 0..80 {
        // 80 * 16 kB in hex is more than the limit.
        sender.send(&[7; 8_000]).unwrap();
        std::thread::sleep(Duration::from_millis(1));
    }
    let batch = wait_for(&app, |batch| {
        batch["recording"]["state"] == "SIZE_LIMIT_REACHED"
            && batch["stats"]["receivedPackets"] == 80
    });
    assert_eq!(batch["stats"]["state"], "RUNNING");
    let info = dir.0.join("recordings/small.jsonl.info");
    wait_for(&app, |_| info.exists());
    // No stop is needed before the next one.
    record(&app, id, "next").unwrap();
}

#[test]
fn recording_commands_refuse_with_a_reason() {
    let dir = TempDir::new();
    let app = TestApp::with_profiles(&dir.0);
    let gone = json!({ "code": "SESSION_NOT_FOUND", "sessionId": 9_999_999 });
    assert_eq!(record(&app, 9_999_999, "a"), Err(gone.clone()));
    let stop = json!({ "sessionId": 9_999_999 });
    assert_eq!(app.call("stop_recording", stop), Err(gone));

    let (id, _sender) = capture(&app);
    let code = |result: Result<Value, Value>| result.unwrap_err()["code"].clone();
    let stop = || app.call("stop_recording", json!({ "sessionId": id }));
    assert_eq!(code(stop()), "NOT_RECORDING");
    assert_eq!(code(record(&app, id, "../a")), "INVALID_NAME");
    let args = json!({ "sessionId": id, "name": "a", "maxBytes": 1 });
    assert_eq!(
        code(app.call("start_recording", args)),
        "INVALID_SIZE_LIMIT"
    );
    record(&app, id, "a").unwrap();
    assert_eq!(code(record(&app, id, "b")), "ALREADY_RECORDING");
    stop().unwrap();
    assert_eq!(
        record(&app, id, "a"),
        Err(json!({ "code": "NAME_TAKEN", "file": "a.jsonl" }))
    );
    for command in ["export_recording", "reveal_recording"] {
        for (file, reason) in [
            ("../profiles.json", "INVALID_NAME"),
            ("missing.pcap", "RECORDING_NOT_FOUND"),
        ] {
            let args = json!({ "file": file, "format": "CSV" });
            assert_eq!(code(app.call(command, args)), reason, "{command} {file}");
        }
    }

    // A folder that cannot be made, as on a read-only disk.
    let app = TestApp::new();
    let (id, _sender) = capture(&app);
    let error = record(&app, id, "a").unwrap_err();
    assert_eq!(error["code"], "STORAGE_FAILED");
}

#[test]
fn a_diagnosis_is_saved_with_its_observations_and_never_replaces_a_file() {
    let dir = TempDir::new();
    let app = TestApp::with_profiles(&dir.0);
    let observations = json!({
        "adapter": null,
        "target": null,
        "probe": null,
        "capture": {
            "provider": "DIRECT_UDP",
            "state": "RUNNING",
            "listenedMs": 10_000.0,
            "receivedPackets": 5,
            "lastPacket": { "kind": "D1", "ageMs": 8.0 },
            "validPackets": 5,
            "checksumErrors": 0,
            "lastValidAgeMs": 8.0,
            "streamDestinations": ["192.0.2.10"],
            "relay": { "destination": "192.0.2.40:20000", "running": true, "sent": 5 },
        },
        "capturePoint": "RECEIVER_HOST",
        "application": null,
    });
    let save = |name: &str| {
        let args = json!({ "name": name, "observations": observations });
        app.call("save_diagnosis", args)
    };
    assert_eq!(save("d"), Ok(json!("d.json")));
    assert_eq!(save("d"), Ok(json!("d-2.json")));
    assert_eq!(save("../d"), Err(json!({ "code": "INVALID_NAME" })));
    let saved = read_json(&dir.0.join("recordings/d.json"));
    assert_eq!(saved["format"], "olkiv-trace-diagnosis");
    assert_eq!(saved["schemaVersion"], 2);
    assert_eq!(saved["events"], json!({ "entries": [], "dropped": 0 }));
    assert_eq!(saved["observations"], observations);
    assert!(saved["timeUtc"].as_str().unwrap().ends_with('Z'));
    let args = json!({ "observations": observations });
    assert_eq!(saved["diagnosis"], app.call("diagnose", args).unwrap());
    let receiver = &saved["diagnosis"]["stages"][4];
    assert_eq!(receiver["stage"], "RECEIVER_HOST");
    assert_eq!(receiver["status"], "UNKNOWN");
    assert_eq!(receiver["evidence"][0]["code"], "RELAYED_ON");
    let list = app.call("list_recordings", json!({})).unwrap();
    assert_eq!(list["files"].as_array().unwrap().len(), 2);
    assert!(
        list["files"]
            .as_array()
            .unwrap()
            .iter()
            .all(|entry| entry["diagnosis"] == true)
    );

    // Read back as it was saved, without a new judgement.
    let read = app
        .call("read_diagnosis", json!({ "file": "d.json" }))
        .unwrap();
    assert_eq!(read["file"], "d.json");
    assert_eq!(read["schemaVersion"], 2);
    assert_eq!(read["appVersion"], saved["app"]["version"]);
    assert_eq!(read["timeUtc"], saved["timeUtc"]);
    assert_eq!(read["unixMicros"], saved["unixMicros"]);
    assert_eq!(read["observations"], observations);
    assert_eq!(read["diagnosis"], saved["diagnosis"]);
    let mut altered = saved.clone();
    altered["diagnosis"]["stages"][0]["status"] = json!("FAILED");
    altered["diagnosis"]["focus"] = json!("LINK");
    fs::write(dir.0.join("recordings/d-2.json"), altered.to_string()).unwrap();
    let read = app
        .call("read_diagnosis", json!({ "file": "d-2.json" }))
        .unwrap();
    assert_eq!(read["diagnosis"], altered["diagnosis"]);
}

#[test]
fn only_a_diagnosis_saved_by_trace_is_read_and_each_refusal_has_a_reason() {
    let dir = TempDir::new();
    let app = TestApp::with_profiles(&dir.0);
    let observations = json!({
        "adapter": null, "target": null, "probe": null, "capture": null,
        "capturePoint": null, "application": null,
    });
    let args = json!({ "name": "good", "observations": observations });
    assert_eq!(app.call("save_diagnosis", args), Ok(json!("good.json")));
    let folder = dir.0.join("recordings");
    let good: Value = read_json(&folder.join("good.json"));
    let write = |name: &str, content: &[u8]| fs::write(folder.join(name), content).unwrap();
    // With the format name first, as TRACE writes it. A `Value` would sort the keys.
    let as_saved = |value: &Value| {
        let mut rest = value.clone();
        rest.as_object_mut().unwrap().remove("format");
        let rest = serde_json::to_string_pretty(&rest).unwrap();
        let text = format!("{{\n  \"format\": {},{}", value["format"], &rest[1..]);
        text.into_bytes()
    };
    let with = |change: &dyn Fn(&mut Value)| {
        let mut value = good.clone();
        change(&mut value);
        as_saved(&value)
    };

    write(
        "export.json",
        br#"{ "format": "olkiv-trace-export", "schemaVersion": 1 }"#,
    );
    write("plain.json", b"[1, 2, 3]");
    write("stage.csv", b"number,time\n");
    write(
        "newer.json",
        &with(&|value| value["schemaVersion"] = json!(99)),
    );
    write(
        "zero.json",
        &with(&|value| value["schemaVersion"] = json!(0)),
    );
    write("cut.json", &as_saved(&good)[..200]);
    write(
        "no-evidence.json",
        &with(&|value| {
            value["diagnosis"]["stages"][2]["evidence"] = json!([]);
        }),
    );
    write(
        "shuffled.json",
        &with(&|value| {
            value["diagnosis"]["stages"]
                .as_array_mut()
                .unwrap()
                .swap(0, 1);
        }),
    );
    write(
        "unknown-evidence.json",
        &with(&|value| {
            value["diagnosis"]["stages"][0]["evidence"][0] = json!({ "code": "FROM_THE_FUTURE" });
        }),
    );
    let mut large = as_saved(&good);
    large.truncate(large.len() - 2);
    large.extend(b", \"padding\": \"");
    large.resize(5 * 1024 * 1024, b'x');
    large.extend(b"\" }");
    write("large.json", &large);

    let read = |file: &str| app.call("read_diagnosis", json!({ "file": file }));
    let refusal = |file: &str| read(file).unwrap_err();
    assert_eq!(refusal("export.json"), json!({ "code": "NOT_A_DIAGNOSIS" }));
    assert_eq!(refusal("plain.json"), json!({ "code": "NOT_A_DIAGNOSIS" }));
    assert_eq!(refusal("stage.csv"), json!({ "code": "NOT_A_DIAGNOSIS" }));
    assert_eq!(
        refusal("newer.json"),
        json!({ "code": "UNSUPPORTED_DIAGNOSIS", "found": 99 })
    );
    assert_eq!(
        refusal("zero.json"),
        json!({ "code": "UNSUPPORTED_DIAGNOSIS", "found": 0 })
    );
    assert_eq!(refusal("cut.json"), json!({ "code": "DIAGNOSIS_DAMAGED" }));
    assert_eq!(
        refusal("no-evidence.json"),
        json!({ "code": "DIAGNOSIS_DAMAGED" })
    );
    assert_eq!(
        refusal("shuffled.json"),
        json!({ "code": "DIAGNOSIS_DAMAGED" })
    );
    assert_eq!(
        refusal("unknown-evidence.json"),
        json!({ "code": "DIAGNOSIS_DAMAGED" })
    );
    assert_eq!(
        refusal("large.json"),
        json!({ "code": "FILE_TOO_LARGE", "maxBytes": 4 * 1024 * 1024 })
    );
    assert_eq!(refusal("../good.json"), json!({ "code": "INVALID_NAME" }));
    assert_eq!(
        refusal("missing.json"),
        json!({ "code": "RECORDING_NOT_FOUND" })
    );
    assert!(read("good.json").is_ok());

    // Version 1, saved by v0.1 and v0.2, has no event log and still opens.
    write(
        "version-1.json",
        &with(&|value| {
            value["schemaVersion"] = json!(1);
            value.as_object_mut().unwrap().remove("events");
        }),
    );
    let old = read("version-1.json").unwrap();
    assert_eq!(old["schemaVersion"], 1);
    assert_eq!(old["events"], Value::Null);
    write(
        "version-2-without-events.json",
        &with(&|value| {
            value.as_object_mut().unwrap().remove("events");
        }),
    );
    write(
        "version-1-with-events.json",
        &with(&|value| value["schemaVersion"] = json!(1)),
    );
    write(
        "bad-events.json",
        &with(&|value| {
            value["events"]["entries"] =
                json!([{ "unixMillis": 1, "event": { "code": "FROM_THE_FUTURE" } }]);
        }),
    );
    for file in [
        "version-2-without-events.json",
        "version-1-with-events.json",
        "bad-events.json",
    ] {
        assert_eq!(
            refusal(file),
            json!({ "code": "DIAGNOSIS_DAMAGED" }),
            "{file}"
        );
    }

    // The list tells diagnoses from other JSON by the start of the file alone.
    let list = app.call("list_recordings", json!({})).unwrap();
    let diagnosis = |file: &str| {
        let files = list["files"].as_array().unwrap();
        files.iter().find(|entry| entry["file"] == file).unwrap()["diagnosis"].clone()
    };
    for file in [
        "good.json",
        "newer.json",
        "cut.json",
        "no-evidence.json",
        "large.json",
    ] {
        assert_eq!(diagnosis(file), true, "{file}");
    }
    for file in ["export.json", "plain.json", "stage.csv"] {
        assert_eq!(diagnosis(file), false, "{file}");
    }
    // Nothing was changed by reading or listing.
    assert_eq!(read_json(&folder.join("good.json")), good);
    assert_eq!(fs::read(folder.join("large.json")).unwrap(), large);
}

#[test]
fn the_event_log_is_saved_with_the_diagnosis_and_read_back() {
    let dir = TempDir::new();
    let app = TestApp::with_profiles(&dir.0);
    let observations = json!({
        "adapter": null, "target": null, "probe": null, "capture": null,
        "capturePoint": null, "application": null,
    });
    let events = json!({
        "entries": [
            { "unixMillis": 1_798_247_700_000u64, "event": {
                "code": "CAPTURE_STARTED", "provider": "DIRECT_UDP", "interface": "en8" } },
            { "unixMillis": 1_798_247_701_000u64, "event": { "code": "UDP_FIRST" } },
            { "unixMillis": 1_798_247_717_000u64, "event": { "code": "ADAPTER_LOST", "name": "en8" } },
            { "unixMillis": 1_798_247_734_000u64, "event": { "code": "ADAPTER_BACK", "name": "en8" } },
            { "unixMillis": 1_798_247_735_000u64, "event": {
                "code": "TCP_PORT", "address": "192.0.2.5", "port": 2222, "outcome": "REFUSED" } },
        ],
        "dropped": 12,
    });
    let args = json!({ "name": "e", "observations": observations, "events": events });
    assert_eq!(app.call("save_diagnosis", args), Ok(json!("e.json")));
    let saved = read_json(&dir.0.join("recordings/e.json"));
    assert_eq!(saved["events"], events);
    let read = app
        .call("read_diagnosis", json!({ "file": "e.json" }))
        .unwrap();
    assert_eq!(read["events"], events);

    // Only what the UI can make is saved, and a refusal leaves no file.
    let many: Vec<Value> = (0..501)
        .map(|n| json!({ "unixMillis": n, "event": { "code": "UDP_FIRST" } }))
        .collect();
    let refused = [
        json!({ "entries": many, "dropped": 0 }),
        json!({ "entries": [{ "unixMillis": 1, "event": { "code": "ADAPTER_LOST", "name": "" } }], "dropped": 0 }),
        json!({ "entries": [
            { "unixMillis": 2, "event": { "code": "UDP_FIRST" } },
            { "unixMillis": 1, "event": { "code": "UDP_FIRST" } },
        ], "dropped": 0 }),
    ];
    for events in refused {
        let args = json!({ "name": "refused", "observations": observations, "events": events });
        assert_eq!(
            app.call("save_diagnosis", args),
            Err(json!({ "code": "INVALID_EVENTS" }))
        );
    }
    let unknown =
        json!({ "entries": [{ "unixMillis": 1, "event": { "code": "X" } }], "dropped": 0 });
    let args = json!({ "name": "refused", "observations": observations, "events": unknown });
    assert!(app.call("save_diagnosis", args).is_err());
    assert!(!dir.0.join("recordings/refused.json").exists());
}
