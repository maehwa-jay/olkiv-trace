import { create } from "zustand";
import { adapterId } from "./adapters";
import { createProfile, deleteProfile, listProfiles, updateProfile } from "./api";
import type { ProfileCommandError } from "./api";
import { ANY_ADDRESS, useCapture } from "./capture";
import type { NicRef, Profile, ProfileInput, RelaySettings, StoredProfile } from "./contracts";
import { useNetwork } from "./network";
import { initialRelay, useRelay } from "./relay";
import type { RelayDraft } from "./relay";

/** A profile as typed. Empty text means not set. */
export interface ProfileDraft {
  name: string;
  nic: NicRef | null;
  ipv4: string;
  target: string;
  ports: string;
  expectedRate: string;
  cameraId: string;
  aliases: { address: string; name: string }[];
  relay: RelayFields;
}

/** Either every field has text, or the profile has no relay. */
export interface RelayFields extends RelayDraft {
  listen: string;
}

const noRelay: RelayFields = { listen: "", ...initialRelay.draft };

export type DraftError = ProfileCommandError | { code: "PORT_NOT_A_NUMBER"; text: string };

export const emptyDraft: ProfileDraft = {
  name: "",
  nic: null,
  ipv4: "",
  target: "",
  ports: "",
  expectedRate: "",
  cameraId: "",
  aliases: [],
  relay: noRelay,
};

export const toDraft = (profile: Profile): ProfileDraft => ({
  name: profile.name,
  nic: profile.nic,
  ipv4: profile.ipv4 ?? "",
  target: profile.target ?? "",
  ports: profile.ports.join(", "),
  expectedRate: profile.expectedRate?.toString() ?? "",
  cameraId: profile.cameraId?.toString() ?? "",
  aliases: profile.aliases,
  relay: profile.relay
    ? { ...profile.relay, destinationPort: String(profile.relay.destinationPort) }
    : noRelay,
});

function toRelay({ destinationPort, ...addresses }: RelayFields): RelaySettings | DraftError | null {
  const port = destinationPort.trim();
  if (![port, ...Object.values(addresses)].some((text) => text.trim())) return null;
  if (!/^\d{1,9}$/.test(port)) {
    return {
      code: "INVALID_PROFILE",
      reason: { code: "INVALID_RELAY", field: "DESTINATION_PORT" },
    };
  }
  return { ...addresses, destinationPort: Number(port) };
}

/** Returns an error for what cannot be sent. Everything else is checked by Rust. */
export function toInput(draft: ProfileDraft): ProfileInput | DraftError {
  const integer = /^-?\d{1,9}$/;
  const ports = draft.ports.split(/[\s,]+/).filter(Boolean);
  const wrong = ports.find((port) => !integer.test(port));
  if (wrong !== undefined) return { code: "PORT_NOT_A_NUMBER", text: wrong };

  const rate = draft.expectedRate.trim();
  // JSON has no infinity: it would arrive as "not set".
  if (rate !== "" && !Number.isFinite(Number(rate))) {
    return { code: "INVALID_PROFILE", reason: { code: "INVALID_EXPECTED_RATE" } };
  }
  const camera = draft.cameraId.trim();
  if (camera !== "" && !integer.test(camera)) {
    return { code: "INVALID_PROFILE", reason: { code: "INVALID_CAMERA_ID" } };
  }
  const relay = toRelay(draft.relay);
  if (relay && "code" in relay) return relay;
  return {
    name: draft.name,
    nic: draft.nic,
    ipv4: draft.ipv4.trim() || null,
    target: draft.target.trim() || null,
    ports: ports.map(Number),
    expectedRate: rate === "" ? null : Number(rate),
    cameraId: camera === "" ? null : Number(camera),
    aliases: draft.aliases,
    ...(relay && { relay }),
  };
}

/** What loading a profile did to the workspace. */
export interface Loaded {
  id: number;
  profile: Profile;
  /** The adapter of the profile is not plugged in. */
  adapterMissing: boolean;
}

interface ProfileStore {
  /** `null` until the list has been read. */
  profiles: StoredProfile[] | null;
  damagedFile: string | null;
  /** `null` is a new profile that has not been saved. */
  editing: number | null;
  draft: ProfileDraft;
  /** The draft as it was opened or saved. */
  baseline: ProfileDraft;
  busy: boolean;
  error: DraftError | null;
  loaded: Loaded | null;

  refresh(): Promise<void>;
  open(id: number | null): void;
  edit(change: Partial<ProfileDraft>): void;
  revert(): void;
  save(): Promise<void>;
  remove(): Promise<void>;
  /** Fills in the capture, ping and relay fields. Starts nothing and leaves macOS unchanged. */
  load(): void;
}

export const initialProfiles = {
  profiles: null,
  damagedFile: null,
  editing: null,
  draft: emptyDraft,
  baseline: emptyDraft,
  busy: false,
  error: null,
  loaded: null,
} satisfies Partial<ProfileStore>;

export const isDirty = ({ draft, baseline }: Pick<ProfileStore, "draft" | "baseline">): boolean =>
  JSON.stringify(draft) !== JSON.stringify(baseline);

export const useProfiles = create<ProfileStore>()((set, get) => {
  const read = async () => {
    const { profiles, damagedFile } = await listProfiles();
    set({ profiles, damagedFile });
    return profiles;
  };
  const attempt = async (action: () => Promise<void>) => {
    if (get().busy) return;
    set({ busy: true, error: null });
    try {
      await action();
    } catch (error) {
      set({ error: error as ProfileCommandError });
    } finally {
      set({ busy: false });
    }
  };
  const show = (editing: number | null, draft: ProfileDraft) =>
    set({ editing, draft, baseline: draft, error: null });

  return {
    ...initialProfiles,

    refresh: () => attempt(async () => void (await read())),

    open(id) {
      const stored = get().profiles?.find((profile) => profile.id === id);
      show(stored?.id ?? null, stored ? toDraft(stored.profile) : emptyDraft);
    },

    edit(change) {
      set(({ draft }) => ({ draft: { ...draft, ...change }, error: null }));
    },

    revert() {
      set(({ baseline }) => ({ draft: baseline, error: null }));
    },

    async save() {
      const { editing, draft } = get();
      // Rows that were added but never filled in. Errors count the rows that are left.
      const aliases = draft.aliases.filter(({ address, name }) => address.trim() || name.trim());
      get().edit({ aliases });
      const input = toInput({ ...draft, aliases });
      if ("code" in input) {
        set({ error: input });
        return;
      }
      await attempt(async () => {
        const id = editing ?? (await createProfile(input));
        if (editing !== null) await updateProfile(editing, input);
        // Saved from here on, also when reading the list back fails.
        set(({ draft }) => ({ editing: id, baseline: draft }));
        const saved = (await read()).find((profile) => profile.id === id);
        if (saved) show(id, toDraft(saved.profile));
      });
    },

    remove: () =>
      attempt(async () => {
        const { editing } = get();
        if (editing === null) return;
        await deleteProfile(editing);
        show(null, emptyDraft);
        if (get().loaded?.id === editing) set({ loaded: null });
        await read();
      }),

    load() {
      const { editing, profiles } = get();
      const stored = profiles?.find(({ id }) => id === editing);
      const { run, nics, edit } = useCapture.getState();
      if (!stored || (run && run.phase !== "ENDED")) return;
      const { id, profile } = stored;
      const adapter = nics?.adapters.find(
        ({ fingerprint, present }) => present && fingerprint && fingerprint === profile.nic?.fingerprint,
      );
      edit({
        interface: adapter?.bsdName ?? "",
        // Only Direct UDP on one address can feed a relay.
        ...(profile.relay && { provider: "DIRECT_UDP" as const }),
        address: profile.relay?.listen ?? ANY_ADDRESS,
        port: profile.ports[0]?.toString() ?? "",
        expectedRate: profile.expectedRate?.toString() ?? "",
      });
      const network = useNetwork.getState();
      if (adapter) network.select(adapterId(adapter));
      network.edit({ target: profile.target ?? "" });
      const { listen: _, ...relay } = toDraft(profile).relay;
      useRelay.getState().fill(relay);
      set({ loaded: { id, profile, adapterMissing: profile.nic !== null && !adapter } });
    },
  };
});
