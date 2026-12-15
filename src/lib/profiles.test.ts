import { beforeEach, expect, test, vi } from "vitest";
import {
  createProfile,
  deleteProfile,
  listProfiles,
  planRelay,
  startCapture,
  startRelay,
  updateProfile,
} from "./api";
import { initialCapture, useCapture } from "./capture";
import { nicInventory, profileList, relayPlan, storeErrors } from "./contracts.samples";
import type { ProfileList } from "./contracts";
import { profileErrorText } from "./errors";
import { initialNetwork, useNetwork } from "./network";
import { initialRelay, useRelay } from "./relay";
import { emptyDraft, initialProfiles, isDirty, toDraft, toInput, useProfiles } from "./profiles";

vi.mock("./api", () => ({
  createProfile: vi.fn(),
  deleteProfile: vi.fn(),
  listProfiles: vi.fn(),
  planRelay: vi.fn(),
  startCapture: vi.fn(),
  startRelay: vi.fn(),
  updateProfile: vi.fn(),
}));

const list: ProfileList = profileList;
const [full, empty, withRelay] = list.profiles;
const store = () => useProfiles.getState();

beforeEach(async () => {
  vi.resetAllMocks();
  useCapture.setState({ ...initialCapture, nics: nicInventory });
  useNetwork.setState(initialNetwork);
  useRelay.setState(initialRelay);
  useProfiles.setState(initialProfiles);
  vi.mocked(listProfiles).mockResolvedValue(list);
  await store().refresh();
});

test("a stored profile survives the editor unchanged", () => {
  for (const { profile } of list.profiles) expect(toInput(toDraft(profile))).toEqual(profile);
});

test("text that is not a number is refused, not dropped", () => {
  const draft = { ...emptyDraft, name: "a" };
  expect(toInput({ ...draft, ports: " 1,2  3," })).toMatchObject({ ports: [1, 2, 3] });
  for (const text of ["http", "1.5", "1e3", "0x10", "99999999999"]) {
    expect(toInput({ ...draft, ports: `45127 ${text}` })).toEqual({
      code: "PORT_NOT_A_NUMBER",
      text,
    });
  }
  // Rust judges the range.
  expect(toInput({ ...draft, ports: "-1 70000" })).toMatchObject({ ports: [-1, 70000] });
  for (const expectedRate of ["fast", "Infinity", "1e999"]) {
    expect(toInput({ ...draft, expectedRate })).toEqual({
      code: "INVALID_PROFILE",
      reason: { code: "INVALID_EXPECTED_RATE" },
    });
  }
  for (const cameraId of ["x", "1.5"]) {
    expect(toInput({ ...draft, cameraId })).toEqual({
      code: "INVALID_PROFILE",
      reason: { code: "INVALID_CAMERA_ID" },
    });
  }
});

test("a save that was refused keeps the text, and one that went through is not repeated", async () => {
  store().open(null);
  store().edit({ name: "New" });
  const refusal = { code: "STORAGE_FULL" } as const;
  vi.mocked(createProfile).mockRejectedValueOnce(refusal);
  await store().save();
  expect(store()).toMatchObject({ editing: null, draft: { name: "New" }, error: refusal });

  // Saved, but the list could not be read back: the next save must not create a copy.
  vi.mocked(createProfile).mockResolvedValueOnce(9);
  vi.mocked(listProfiles).mockRejectedValueOnce({ code: "IPC_FAILED", detail: "gone" });
  await store().save();
  expect(store()).toMatchObject({ editing: 9, error: { code: "IPC_FAILED" } });
  expect(isDirty(store())).toBe(false);
  store().edit({ name: "Newer" });
  await store().save();
  expect(createProfile).toHaveBeenCalledTimes(2);
  expect(updateProfile).toHaveBeenCalledExactlyOnceWith(9, expect.objectContaining({ name: "Newer" }));
});

test("loading fills in the fields, and not while a capture runs", () => {
  store().open(full!.id);
  useCapture.setState({
    run: {
      request: { source: { provider: "PCAP", interface: "en7", filter: null, promiscuous: true }, expectedRate: null },
      sessionId: 1,
      phase: "RUNNING",
    },
  });
  store().load();
  expect(store().loaded).toBeNull();
  expect(useCapture.getState().draft.port).toBe("");

  useCapture.setState({ run: null });
  store().load();
  expect(store().loaded).toMatchObject({ id: full!.id, adapterMissing: false });
  expect(useCapture.getState().draft).toMatchObject({
    interface: "en7",
    port: "45127",
    expectedRate: "59.94",
  });
  expect(useNetwork.getState()).toMatchObject({
    selected: "ethernet/02:00:00:00:00:01",
    target: "2.0.0.5",
    report: null,
  });

  store().open(empty!.id);
  store().load();
  expect(useCapture.getState().draft).toMatchObject({ interface: "", port: "", expectedRate: "" });
});

test("deleting the loaded profile forgets it", async () => {
  store().open(full!.id);
  store().load();
  await store().remove();
  expect(deleteProfile).toHaveBeenCalledExactlyOnceWith(full!.id);
  expect(store()).toMatchObject({ editing: null, loaded: null, draft: emptyDraft });
});

test("every profile error has a complete sentence", () => {
  for (const error of [...storeErrors, { code: "PORT_NOT_A_NUMBER", text: "x" } as const]) {
    expect(profileErrorText(error)).toMatch(/^[A-Za-z“-][^{}]*\.$/);
  }
});

test("a relay is sent whole or not at all", () => {
  const draft = { ...emptyDraft, name: "a" };
  expect(toInput(draft)).not.toHaveProperty("relay");
  const relay = { ...emptyDraft.relay, sender: "192.168.1.3", destinationPort: " 20000 " };
  // Rust names the address that is missing.
  expect(toInput({ ...draft, relay })).toMatchObject({
    relay: { listen: "", sender: "192.168.1.3", destinationPort: 20000 },
  });
  for (const destinationPort of ["", "x", "1.5", "-1"]) {
    expect(toInput({ ...draft, relay: { ...relay, destinationPort } })).toEqual({
      code: "INVALID_PROFILE",
      reason: { code: "INVALID_RELAY", field: "DESTINATION_PORT" },
    });
  }
});

test("loading a relay fills in its fields and starts nothing", () => {
  useCapture.getState().edit({ provider: "PCAP" });
  // A checked path belongs to the addresses from before.
  useRelay.setState({ pending: { plan: relayPlan, expiresAt: 0 }, example: true });
  store().open(withRelay!.id);
  store().load();
  expect(useCapture.getState().draft).toMatchObject({
    provider: "DIRECT_UDP",
    address: "192.168.1.77",
    port: "20000",
  });
  const draft = {
    sender: "192.168.1.3",
    source: "2.0.0.53",
    destination: "2.0.0.5",
    destinationPort: "20000",
  };
  expect(useRelay.getState()).toMatchObject({ draft, pending: null, example: false });

  // A site without a relay must not keep the addresses of the last one.
  store().open(full!.id);
  store().load();
  expect(useRelay.getState().draft).toEqual(initialRelay.draft);
  expect(useCapture.getState().draft.address).toBe("0.0.0.0");
  for (const command of [startCapture, planRelay, startRelay]) {
    expect(command).not.toHaveBeenCalled();
  }
});
