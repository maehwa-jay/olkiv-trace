# Task 5 — Direct UDP provider and session engine

Date: 2026-12-16 00:25 KST. macOS 26.5.2 (25F84), arm64, Darwin 25.5.0.

Every packet was sent to 127.0.0.1. Nothing here shows reception over a physical adapter.

| Part | Label |
|---|---|
| `crates/trace-capture/tests/udp.rs`, the unit test in `src/udp.rs`, `crates/trace-cli/tests/listen.rs` | LOOPBACK, real sockets |
| UDP sessions in `crates/trace-capture/tests/session.rs` | LOOPBACK, thread count from the kernel |
| Failing and panicking source in the same file | MOCK |
| `trace-cli listen` run below | LOOPBACK |

## Checks
`bash scripts/check.sh` exit 0: 71 Rust tests, 3 UI tests. The `trace-capture` and `trace-cli` tests also
passed 8 times in a row.

| Done when | Test |
|---|---|
| D1 and non-D1 on three ports | `three_ports_receive_d1_and_other_packets_at_once` (29, 10, 0 and 9216 bytes) |
| `BIND_FAILED` on a conflict | `a_port_in_use_is_a_bind_failure_and_is_free_again_after_stop` |
| Truthful drops when the consumer stalls | `a_stalled_consumer_loses_packets_that_are_counted`: 100 sent, queue of 8, 92 drops |
| All threads joined on stop | `every_worker_ends_with_its_session`: 8 workers, process thread count back to the start |
| Unknown destination | `destination_is_unknown_when_the_os_does_not_report_it`: the kernel option is switched off |

13 deliberate code changes, one at a time, were all caught by the `trace-capture` tests. They covered the
interface filter, multicast refusal, destination reporting, address reuse, drop counting, sequence
numbers, joining, failure states and a blocking queue.

## Loopback run with an independent sender
The sender is a Python script that sends hand-written bytes: 180 valid D1 packets for camera 7 at
about 60 pps, one with a wrong checksum, and the text `hi`.

```python
import socket,sys,time
s=socket.socket(socket.AF_INET,socket.SOCK_DGRAM)
p=bytes([0xD1,7])+bytes(26)+b'\x68'
bad=p[:-1]+b'\x00'
t=time.monotonic()
for i in range(180):
    s.sendto(p,('127.0.0.1',int(sys.argv[1])))
    t+=1/60; time.sleep(max(0,t-time.monotonic()))
s.sendto(bad,('127.0.0.1',int(sys.argv[1]))); s.sendto(b'hi',('127.0.0.1',int(sys.argv[1])))
print('sent 180 valid, 1 bad checksum, 1 non-D1')
```

```
$ target/debug/trace-cli listen 0.0.0.0:45127 --seconds 5
{"type":"listening","local":"0.0.0.0:45127","interface":null}
{"type":"packet","seq":1,"atMs":545.4838749999999,"unixMicros":1797348170342920,"flow":{"capturePoint":"direct_udp:lo0","src":"127.0.0.1:52902","dst":{"address":"127.0.0.1","port":45127}},"payloadHex":"D107000000000000000000000000000000000000000000000000000068","d1":{"cameraId":7,"panDeg":0.0,"tiltDeg":0.0,"rollDeg":0.0,"xMm":0.0,"yMm":0.0,"zMm":0.0,"zoomRaw":0,"focusRaw":0,"spare":[0,0],"checksum":104},"d1Error":null}
... 179 more valid packets
{"type":"packet","seq":181,"atMs":3545.638,"unixMicros":1797348173343164,"flow":{"capturePoint":"direct_udp:lo0","src":"127.0.0.1:52902","dst":{"address":"127.0.0.1","port":45127}},"payloadHex":"D107000000000000000000000000000000000000000000000000000000","d1":null,"d1Error":{"code":"CHECKSUM_MISMATCH","expected":104,"actual":0}}
{"type":"packet","seq":182,"atMs":3545.66425,"unixMicros":1797348173343190,"flow":{"capturePoint":"direct_udp:lo0","src":"127.0.0.1:52902","dst":{"address":"127.0.0.1","port":45127}},"payloadHex":"6869","d1":null,"d1Error":{"code":"INVALID_LENGTH","actual":2}}
{"type":"summary","sessionId":1,"state":"STOPPED","receivedPackets":182,"receivedBytes":5251,"queueDrops":0,"kernelDrops":null,"metrics":{"streams":[{"key":{"capturePoint":"direct_udp:lo0","src":"127.0.0.1:52902","dst":{"address":"127.0.0.1","port":45127},"cameraId":7},"activity":"QUIET","movement":"STATIC","validPackets":180,"checksumErrors":1,"recoveries":0,"lastSeenAgeMs":1527.849,"windowMs":2000.0,"pps":14.5,"interarrivalJitterMs":1.9294697116303803,"gapEstimate":null}],"unattributedChecksumErrors":0,"evictedStreams":0,"untrackedPackets":0}}

$ target/debug/trace-cli listen 127.0.0.1:45127      (while the first one runs)
{"code":"BIND_FAILED","reason":"ADDRESS_IN_USE","osError":48}
exit 1
```

182 sent, 182 received, 0 queue drops. The summary `pps` of 14.5 covers the last 2 s, and the sender
had already been silent for 1.5 s of them.

## Limits
- `kernelDrops` is `null` (unknown) for Direct UDP. macOS counts full socket buffers for the whole system,
  not for one socket. `receivedPackets` and `queueDrops` therefore cover only what the app read.
- `IP_BOUND_IF` did not keep loopback packets out of a socket bound to another interface. The provider
  uses the interface the OS reports for each packet instead. Packets from other interfaces are ignored
  and not counted.
- Packet times are when the app read the packet, so jitter includes scheduling delay on this Mac.
- Multicast is refused with `MULTICAST_UNSUPPORTED`. IPv4 broadcast reception was not tested.
- Removing an adapter during a capture was not tested (task 17).
