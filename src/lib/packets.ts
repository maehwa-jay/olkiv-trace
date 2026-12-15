import type { ObservedPacket, StreamKey } from "./contracts";
import { t } from "./i18n";

/** `INVALID_D1` claims to be Free-D but fails its length or checksum. */
export type PacketKind = "D1" | "INVALID_D1" | "OTHER";

export function packetKind(packet: ObservedPacket): PacketKind {
  if (packet.d1) return "D1";
  return packet.payloadHex.startsWith("D1") ? "INVALID_D1" : "OTHER";
}

export function kindLabel(kind: PacketKind): string {
  return t(`kind.${kind}`);
}

export const payloadLength = (packet: ObservedPacket) => packet.payloadHex.length / 2;

/** Splits `address:port`. */
export function endpoint(text: string): { address: string; port: number } {
  const colon = text.lastIndexOf(":");
  return { address: text.slice(0, colon), port: Number(text.slice(colon + 1)) };
}

export type PacketTab = "ALL" | "FREED" | "OTHER";

/**
 * Returns a test for one packet. Every word has to match: a whole number is a port or a
 * camera ID, a word with a dot or colon is part of an endpoint, and anything else is
 * part of the type.
 */
export function packetFilter(tab: PacketTab, text: string): (packet: ObservedPacket) => boolean {
  const words = text.toLowerCase().split(/\s+/).filter(Boolean);
  return (packet) => {
    const kind = packetKind(packet);
    if (tab !== "ALL" && (tab === "OTHER") !== (kind === "OTHER")) return false;
    if (words.length === 0) return true;
    const { src, dst } = packet.flow;
    return words.every((word) => {
      if (/^\d+$/.test(word)) {
        const value = Number(word);
        return [endpoint(src).port, dst.port, packet.d1?.cameraId].includes(value);
      }
      if (/[.:]/.test(word)) {
        return src.includes(word) || `${dst.address ?? ""}:${dst.port}`.includes(word);
      }
      return kindLabel(kind).toLowerCase().includes(word);
    });
  };
}

export const MAX_HISTORY_PACKETS = 10_000;
/** Two characters per payload byte. */
export const MAX_HISTORY_HEX = 32 * 1024 * 1024;

/** Packets the UI can still show, oldest first. Never changed in place. */
export interface History {
  packets: readonly ObservedPacket[];
  hexLength: number;
  /** Removed to make room. They were received and measured, so they are not drops. */
  evicted: number;
}

export const emptyHistory: History = { packets: [], hexLength: 0, evicted: 0 };

export function addPackets(history: History, added: readonly ObservedPacket[]): History {
  if (added.length === 0) return history;
  const packets = [...history.packets, ...added];
  let hexLength = added.reduce((sum, packet) => sum + packet.payloadHex.length, history.hexLength);
  let removed = 0;
  while (packets.length - removed > MAX_HISTORY_PACKETS || hexLength > MAX_HISTORY_HEX) {
    hexLength -= packets[removed]!.payloadHex.length;
    removed += 1;
  }
  return {
    packets: removed > 0 ? packets.slice(removed) : packets,
    hexLength,
    evicted: history.evicted + removed,
  };
}

export const streamId = (key: StreamKey) =>
  `${key.capturePoint} ${key.src} ${key.dst.address}:${key.dst.port} ${key.cameraId}`;

export const cameraLabel = (id: number) => `CAM ${String(id).padStart(2, "0")}`;

const pad = (value: number, length = 2) => String(value).padStart(length, "0");

/** Local wall clock time. */
export function clockTime(unixMicros: number): string {
  const date = new Date(unixMicros / 1000);
  return `${pad(date.getHours())}:${pad(date.getMinutes())}:${pad(date.getSeconds())}.${pad(date.getMilliseconds(), 3)}`;
}

export function duration(ms: number): string {
  const seconds = Math.floor(ms / 1000);
  return `${pad(Math.floor(seconds / 3600))}:${pad(Math.floor(seconds / 60) % 60)}:${pad(seconds % 60)}`;
}

export const count = (value: number) => value.toLocaleString("en-US");
